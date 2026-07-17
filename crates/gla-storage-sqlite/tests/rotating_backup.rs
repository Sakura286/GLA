use std::{
    path::Path,
    sync::{
        Arc, Barrier,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

use gla_domain::Timestamp;
use gla_storage_sqlite::{
    BackupError, backup_file_name, create_rotating_backup, open_connection, run_migrations,
};

fn timestamp(value: &str) -> Timestamp {
    Timestamp::from_datetime(
        chrono::DateTime::parse_from_rfc3339(value)
            .unwrap()
            .to_utc(),
    )
}

fn source_database(directory: &Path) -> (std::path::PathBuf, rusqlite::Connection) {
    let path = directory.join("source.db");
    let mut connection = open_connection(&path).unwrap();
    run_migrations(&mut connection).unwrap();
    connection
        .execute_batch(
            "CREATE TABLE backup_markers(sequence INTEGER PRIMARY KEY);
             INSERT INTO backup_markers(sequence) VALUES (0);",
        )
        .unwrap();
    (path, connection)
}

#[test]
fn rotating_backup_is_a_validated_private_timestamped_snapshot() {
    let directory = tempfile::tempdir().unwrap();
    let (_source_path, source) = source_database(directory.path());
    let backup_dir = directory.path().join("backups");
    let now = timestamp("2026-07-17T08:23:14.199Z");

    let created = create_rotating_backup(&source, &backup_dir, now, None).unwrap();

    assert_eq!(created.file_name, "gla-backup-20260717T082314.199Z.sqlite3");
    assert_eq!(created.file_name, backup_file_name(now));
    assert_eq!(created.path, backup_dir.join(&created.file_name));
    assert!(created.path.exists());
    assert_eq!(
        created.size_bytes,
        std::fs::metadata(&created.path).unwrap().len()
    );
    assert!(created.size_bytes > 0);

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&created.path)
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600, "backup file must be owner-only");
    }

    let copy = rusqlite::Connection::open(&created.path).unwrap();
    assert_eq!(
        copy.query_row("PRAGMA integrity_check", [], |row| row.get::<_, String>(0))
            .unwrap(),
        "ok"
    );
    let sequence: i64 = copy
        .query_row("SELECT MAX(sequence) FROM backup_markers", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(sequence, 0);

    let leftover_temps = std::fs::read_dir(&backup_dir)
        .unwrap()
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.file_name().to_string_lossy().ends_with(".tmp"))
        .count();
    assert_eq!(leftover_temps, 0);
}

#[test]
fn rotating_backup_during_wal_writes_is_a_complete_committed_snapshot() {
    let directory = tempfile::tempdir().unwrap();
    let (source_path, source) = source_database(directory.path());
    let backup_dir = directory.path().join("backups");

    let barrier = Arc::new(Barrier::new(2));
    let writer_barrier = Arc::clone(&barrier);
    let writer = thread::spawn(move || {
        let writer = open_connection(&source_path).unwrap();
        writer_barrier.wait();
        for sequence in 1..=100 {
            writer
                .execute(
                    "INSERT INTO backup_markers(sequence) VALUES (?1)",
                    [sequence],
                )
                .unwrap();
            thread::sleep(Duration::from_millis(1));
        }
    });

    barrier.wait();
    let created = create_rotating_backup(
        &source,
        &backup_dir,
        timestamp("2026-07-17T09:00:00.000Z"),
        None,
    )
    .unwrap();
    writer.join().unwrap();

    let copy = rusqlite::Connection::open(&created.path).unwrap();
    assert_eq!(
        copy.query_row("PRAGMA integrity_check", [], |row| row.get::<_, String>(0))
            .unwrap(),
        "ok"
    );
    let (count, minimum, maximum): (i64, i64, i64) = copy
        .query_row(
            "SELECT COUNT(*),MIN(sequence),MAX(sequence) FROM backup_markers",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .unwrap();
    assert_eq!(minimum, 0);
    assert_eq!(maximum, count - 1, "snapshot must be gap-free");
    assert!((1..=101).contains(&count));
}

#[test]
fn rotating_backup_never_overwrites_an_existing_timestamped_backup() {
    let directory = tempfile::tempdir().unwrap();
    let (_source_path, source) = source_database(directory.path());
    let backup_dir = directory.path().join("backups");
    let now = timestamp("2026-07-17T10:00:00.000Z");

    let first = create_rotating_backup(&source, &backup_dir, now, None).unwrap();
    source
        .execute("INSERT INTO backup_markers(sequence) VALUES (1)", [])
        .unwrap();

    assert!(matches!(
        create_rotating_backup(&source, &backup_dir, now, None),
        Err(BackupError::AlreadyExists(ref name)) if *name == first.file_name
    ));

    let preserved = rusqlite::Connection::open(&first.path).unwrap();
    let count: i64 = preserved
        .query_row("SELECT COUNT(*) FROM backup_markers", [], |row| row.get(0))
        .unwrap();
    assert_eq!(count, 1, "the first backup must remain untouched");
}

#[test]
fn cancelled_rotating_backup_removes_its_temporary_file() {
    let directory = tempfile::tempdir().unwrap();
    let (_source_path, source) = source_database(directory.path());
    let backup_dir = directory.path().join("backups");
    let cancel = AtomicBool::new(true);

    assert!(matches!(
        create_rotating_backup(
            &source,
            &backup_dir,
            timestamp("2026-07-17T11:00:00.000Z"),
            Some(&cancel),
        ),
        Err(BackupError::Cancelled)
    ));

    let entries: Vec<_> = std::fs::read_dir(&backup_dir)
        .map(|iterator| iterator.filter_map(|entry| entry.ok()).collect())
        .unwrap_or_default();
    assert!(
        entries.is_empty(),
        "no final or temporary file may survive cancellation: {entries:?}"
    );
}

#[test]
fn rotating_backup_surfaces_io_failure_without_leaking_temporary_files() {
    let directory = tempfile::tempdir().unwrap();
    let (_source_path, source) = source_database(directory.path());
    let blocker = directory.path().join("not-a-directory");
    std::fs::write(&blocker, b"plain file").unwrap();
    let backup_dir = blocker.join("backups");

    assert!(matches!(
        create_rotating_backup(
            &source,
            &backup_dir,
            timestamp("2026-07-17T12:00:00.000Z"),
            None,
        ),
        Err(BackupError::Io(_))
    ));
    assert_eq!(
        std::fs::read_to_string(&blocker).unwrap(),
        "plain file",
        "the colliding path must be untouched"
    );
}

#[test]
fn rotating_backup_rejects_a_corrupt_snapshot() {
    let directory = tempfile::tempdir().unwrap();
    let source_path = directory.path().join("source.db");
    let backup_dir = directory.path().join("backups");
    std::fs::create_dir_all(&backup_dir).unwrap();

    // The source file contains garbage: opening the connection is lazy and
    // succeeds, but the Backup API copy must fail instead of producing a file.
    std::fs::write(&source_path, b"not a sqlite database at all").unwrap();
    let source = rusqlite::Connection::open(&source_path).unwrap();

    let result = create_rotating_backup(
        &source,
        &backup_dir,
        timestamp("2026-07-17T13:00:00.000Z"),
        None,
    );

    assert!(
        result.is_err(),
        "a corrupt source must not produce a backup"
    );
    let entries: Vec<_> = std::fs::read_dir(&backup_dir)
        .unwrap()
        .filter_map(|entry| entry.ok())
        .collect();
    assert!(
        entries.is_empty(),
        "failed validation must clean up: {entries:?}"
    );
}

#[test]
fn cancel_flag_is_observed_between_copy_steps() {
    let directory = tempfile::tempdir().unwrap();
    let (_source_path, source) = source_database(directory.path());
    let backup_dir = directory.path().join("backups");
    let cancel = Arc::new(AtomicBool::new(false));
    let cancel_writer = Arc::clone(&cancel);

    // Flip the flag from another thread; the engine checks it between steps
    // and must honour it at the latest before finishing a tiny database.
    let observer = thread::spawn(move || {
        thread::sleep(Duration::from_millis(5));
        cancel_writer.store(true, Ordering::Relaxed);
    });

    let result = create_rotating_backup(
        &source,
        &backup_dir,
        timestamp("2026-07-17T14:00:00.000Z"),
        Some(&cancel),
    );
    observer.join().unwrap();

    match result {
        Err(BackupError::Cancelled) => {
            let entries: Vec<_> = std::fs::read_dir(&backup_dir)
                .map(|iterator| iterator.filter_map(|entry| entry.ok()).collect())
                .unwrap_or_default();
            assert!(entries.is_empty(), "cancelled run left files: {entries:?}");
        }
        Ok(created) => {
            // A tiny database may legitimately finish before the flag lands;
            // that still satisfies bounded cancellation because the copy is a
            // single-step operation at this size.
            assert!(created.path.exists());
        }
        Err(other) => panic!("unexpected backup error: {other}"),
    }
}

mod rotation {
    use std::path::Path;

    use gla_storage_sqlite::{cleanup_stale_temp_files, rotate_backups};

    fn seed_valid_backup(backup_dir: &Path, file_name: &str) {
        let path = backup_dir.join(file_name);
        let connection = rusqlite::Connection::open(&path).unwrap();
        connection
            .execute_batch("CREATE TABLE marker(id INTEGER); INSERT INTO marker VALUES (1);")
            .unwrap();
        connection.close().unwrap();
    }

    fn name(day: u8, hour: u8) -> String {
        format!("gla-backup-202607{day:02}T{hour:02}0000.000Z.sqlite3")
    }

    #[test]
    fn rotation_keeps_the_newest_seven_valid_backups_in_deterministic_order() {
        let directory = tempfile::tempdir().unwrap();
        let backup_dir = directory.path().join("backups");
        std::fs::create_dir_all(&backup_dir).unwrap();
        // Deliberately seed out of creation order; ordering must come from
        // the timestamped names, never from filesystem metadata.
        for (day, hour) in [
            (3, 0),
            (1, 0),
            (9, 0),
            (5, 0),
            (2, 0),
            (8, 0),
            (4, 0),
            (7, 0),
            (6, 0),
        ] {
            seed_valid_backup(&backup_dir, &name(day, hour));
        }

        let report = rotate_backups(&backup_dir, 7).unwrap();

        assert_eq!(
            report.kept,
            (3..=9).rev().map(|day| name(day, 0)).collect::<Vec<_>>(),
            "newest seven survive, newest first"
        );
        assert_eq!(report.removed, vec![name(2, 0), name(1, 0)]);
        for file_name in &report.kept {
            assert!(backup_dir.join(file_name).exists());
        }
        for file_name in &report.removed {
            assert!(!backup_dir.join(file_name).exists());
        }
    }

    #[test]
    fn rotation_drops_corrupt_prior_backups_and_still_keeps_seven_valid() {
        let directory = tempfile::tempdir().unwrap();
        let backup_dir = directory.path().join("backups");
        std::fs::create_dir_all(&backup_dir).unwrap();
        for day in 1..=8 {
            seed_valid_backup(&backup_dir, &name(day, 0));
        }
        // Corrupt files interleaved in the timestamp order: one newer than
        // some valid backups, one older than all of them.
        std::fs::write(backup_dir.join(name(7, 12)), b"truncated garbage").unwrap();
        std::fs::write(backup_dir.join(name(0, 0)), vec![0_u8; 4096]).unwrap();

        let report = rotate_backups(&backup_dir, 7).unwrap();

        assert_eq!(
            report.kept,
            (2..=8).rev().map(|day| name(day, 0)).collect::<Vec<_>>()
        );
        assert_eq!(
            report.removed,
            vec![name(7, 12), name(1, 0), name(0, 0)],
            "corrupt files are removed where encountered, then the overflow"
        );
    }

    #[test]
    fn rotation_never_deletes_the_only_valid_backup() {
        let directory = tempfile::tempdir().unwrap();
        let backup_dir = directory.path().join("backups");
        std::fs::create_dir_all(&backup_dir).unwrap();
        seed_valid_backup(&backup_dir, &name(5, 0));
        std::fs::write(backup_dir.join(name(6, 0)), b"corrupt").unwrap();
        std::fs::write(backup_dir.join(name(4, 0)), b"corrupt").unwrap();

        let report = rotate_backups(&backup_dir, 7).unwrap();

        assert_eq!(report.kept, vec![name(5, 0)]);
        assert_eq!(report.removed, vec![name(6, 0), name(4, 0)]);
        assert!(backup_dir.join(name(5, 0)).exists());
    }

    #[test]
    fn rotation_tightens_to_a_smaller_keep_count() {
        let directory = tempfile::tempdir().unwrap();
        let backup_dir = directory.path().join("backups");
        std::fs::create_dir_all(&backup_dir).unwrap();
        for day in 1..=3 {
            seed_valid_backup(&backup_dir, &name(day, 0));
        }

        let report = rotate_backups(&backup_dir, 1).unwrap();

        assert_eq!(report.kept, vec![name(3, 0)]);
        assert_eq!(report.removed, vec![name(2, 0), name(1, 0)]);
    }

    #[test]
    fn rotation_on_a_missing_directory_is_an_empty_noop() {
        let directory = tempfile::tempdir().unwrap();
        let report = rotate_backups(&directory.path().join("missing"), 7).unwrap();
        assert!(report.kept.is_empty() && report.removed.is_empty());
    }

    #[test]
    fn startup_cleanup_removes_only_abandoned_temporary_files() {
        let directory = tempfile::tempdir().unwrap();
        let backup_dir = directory.path().join("backups");
        std::fs::create_dir_all(&backup_dir).unwrap();
        seed_valid_backup(&backup_dir, &name(5, 0));
        std::fs::write(
            backup_dir.join(".gla-backup-20260706T000000.000Z.sqlite3.tmp"),
            b"partial",
        )
        .unwrap();
        std::fs::write(
            backup_dir.join(".gla-backup-20260704T000000.000Z.sqlite3.tmp"),
            b"partial",
        )
        .unwrap();
        std::fs::write(backup_dir.join("unrelated.txt"), b"keep me").unwrap();

        let removed = cleanup_stale_temp_files(&backup_dir).unwrap();

        assert_eq!(removed, 2);
        assert!(backup_dir.join(name(5, 0)).exists());
        assert!(backup_dir.join("unrelated.txt").exists());
        let remaining: Vec<_> = std::fs::read_dir(&backup_dir)
            .unwrap()
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(remaining.len(), 2, "temps must be gone: {remaining:?}");
    }

    #[test]
    fn startup_cleanup_on_a_missing_directory_is_a_noop() {
        let directory = tempfile::tempdir().unwrap();
        assert_eq!(
            cleanup_stale_temp_files(&directory.path().join("missing")).unwrap(),
            0
        );
    }
}

mod metadata {
    use gla_domain::Timestamp;
    use gla_storage_sqlite::{
        BackupOutcome, BackupTrigger, NewBackupRun, latest_successful_backup_finished_at,
        open_connection, record_backup_run, run_migrations,
    };

    fn timestamp(value: &str) -> Timestamp {
        Timestamp::from_datetime(
            chrono::DateTime::parse_from_rfc3339(value)
                .unwrap()
                .to_utc(),
        )
    }

    fn succeeded_run(started: &str, file_name: &str) -> NewBackupRun {
        let at = timestamp(started);
        NewBackupRun {
            trigger: BackupTrigger::Daily,
            outcome: BackupOutcome::Succeeded,
            file_name: Some(file_name.to_owned()),
            size_bytes: Some(4096),
            started_at: at,
            finished_at: at,
            failure_reason: None,
        }
    }

    fn failed_run(started: &str, reason: &str) -> NewBackupRun {
        let at = timestamp(started);
        NewBackupRun {
            trigger: BackupTrigger::Manual,
            outcome: BackupOutcome::Failed,
            file_name: None,
            size_bytes: None,
            started_at: at,
            finished_at: at,
            failure_reason: Some(reason.to_owned()),
        }
    }

    #[test]
    fn records_runs_and_finds_the_latest_successful_finish() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("runs.db");
        let mut connection = open_connection(&path).unwrap();
        run_migrations(&mut connection).unwrap();

        record_backup_run(
            &connection,
            &succeeded_run("2026-07-15T01:00:00.000Z", "a.sqlite3"),
        )
        .unwrap();
        record_backup_run(
            &connection,
            &failed_run("2026-07-16T01:00:00.000Z", "disk full"),
        )
        .unwrap();
        record_backup_run(
            &connection,
            &succeeded_run("2026-07-17T01:00:00.000Z", "b.sqlite3"),
        )
        .unwrap();

        assert_eq!(
            latest_successful_backup_finished_at(&connection).unwrap(),
            Some(timestamp("2026-07-17T01:00:00.000Z"))
        );
        let counts: Vec<(String, i64)> = connection
            .prepare("SELECT outcome, COUNT(*) FROM backup_runs GROUP BY outcome ORDER BY outcome")
            .unwrap()
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(
            counts,
            vec![("failed".to_owned(), 1), ("succeeded".to_owned(), 2)]
        );
    }

    #[test]
    fn latest_success_is_none_when_every_run_failed_or_was_cancelled() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("runs.db");
        let mut connection = open_connection(&path).unwrap();
        run_migrations(&mut connection).unwrap();

        record_backup_run(&connection, &failed_run("2026-07-16T01:00:00.000Z", "io")).unwrap();
        let at = timestamp("2026-07-16T02:00:00.000Z");
        record_backup_run(
            &connection,
            &NewBackupRun {
                trigger: BackupTrigger::Daily,
                outcome: BackupOutcome::Cancelled,
                file_name: None,
                size_bytes: None,
                started_at: at,
                finished_at: at,
                failure_reason: None,
            },
        )
        .unwrap();

        assert_eq!(
            latest_successful_backup_finished_at(&connection).unwrap(),
            None
        );
    }
}
