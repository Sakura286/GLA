use std::{
    path::PathBuf,
    sync::{Arc, Barrier},
};

use gla_application::{
    BackupRunOutcome, BackupService, BackupServiceError, BackupTrigger, RETAINED_BACKUP_COUNT,
};
use gla_domain::Timestamp;
use gla_storage_sqlite::{backup_file_name, open_connection, run_migrations};

fn timestamp(value: &str) -> Timestamp {
    Timestamp::from_datetime(
        chrono::DateTime::parse_from_rfc3339(value)
            .unwrap()
            .to_utc(),
    )
}

fn service() -> (tempfile::TempDir, BackupService, PathBuf) {
    let directory = tempfile::tempdir().unwrap();
    let database_path = directory.path().join("gla.db");
    let mut connection = open_connection(&database_path).unwrap();
    run_migrations(&mut connection).unwrap();
    drop(connection);
    let backup_dir = directory.path().join("backups");
    let service = BackupService::new(database_path, backup_dir.clone());
    (directory, service, backup_dir)
}

fn backup_file_names(backup_dir: &std::path::Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(backup_dir)
        .map(|entries| {
            entries
                .filter_map(|entry| entry.ok())
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .filter(|name| name.starts_with("gla-backup-") && name.ends_with(".sqlite3"))
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

fn run_outcomes(database_path: &std::path::Path) -> Vec<String> {
    let connection = open_connection(database_path).unwrap();
    let mut outcomes: Vec<String> = connection
        .prepare("SELECT outcome FROM backup_runs")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    outcomes.sort();
    outcomes
}

#[test]
fn daily_backup_runs_once_per_utc_day_and_records_metadata() {
    let (_directory, service, backup_dir) = service();

    let first = service
        .run(timestamp("2026-07-17T01:00:00.000Z"), BackupTrigger::Daily)
        .unwrap();
    let BackupRunOutcome::Completed(first_backup) = first else {
        panic!("first daily run must complete, got {first:?}")
    };
    assert_eq!(
        first_backup.file_name,
        "gla-backup-20260717T010000.000Z.sqlite3"
    );

    // Same UTC day, later hour: still up to date.
    assert_eq!(
        service
            .run(timestamp("2026-07-17T23:30:00.000Z"), BackupTrigger::Daily)
            .unwrap(),
        BackupRunOutcome::SkippedUpToDate
    );

    let second = service
        .run(timestamp("2026-07-18T00:30:00.000Z"), BackupTrigger::Daily)
        .unwrap();
    assert!(matches!(second, BackupRunOutcome::Completed(_)));

    assert_eq!(backup_file_names(&backup_dir).len(), 2);
    assert_eq!(
        run_outcomes(service.database_path()),
        ["succeeded", "succeeded"]
    );
}

#[test]
fn manual_backup_always_runs_even_when_a_daily_backup_exists() {
    let (_directory, service, backup_dir) = service();

    service
        .run(timestamp("2026-07-17T01:00:00.000Z"), BackupTrigger::Daily)
        .unwrap();
    let manual = service
        .run(timestamp("2026-07-17T02:00:00.000Z"), BackupTrigger::Manual)
        .unwrap();

    assert!(matches!(manual, BackupRunOutcome::Completed(_)));
    assert_eq!(backup_file_names(&backup_dir).len(), 2);
}

#[test]
fn failed_backup_records_failure_and_preserves_existing_backups() {
    let (_directory, service, backup_dir) = service();
    let collision = timestamp("2026-07-17T01:00:00.000Z");
    let file_name = backup_file_name(collision);

    // A good backup lands first...
    service.run(collision, BackupTrigger::Manual).unwrap();
    let bytes_before = std::fs::read(backup_dir.join(&file_name)).unwrap();

    // ...then the next attempt at the same instant collides and fails.
    let result = service.run(collision, BackupTrigger::Manual);
    assert!(
        matches!(result, Err(BackupServiceError::Backup(_))),
        "collision must surface as a backup failure, got {result:?}"
    );

    assert_eq!(
        std::fs::read(backup_dir.join(&file_name)).unwrap(),
        bytes_before,
        "the failed attempt must not touch the existing backup"
    );
    assert_eq!(backup_file_names(&backup_dir).len(), 1);
    assert_eq!(
        run_outcomes(service.database_path()),
        ["failed", "succeeded"]
    );
}

#[test]
fn concurrent_backup_requests_are_serialized_to_a_single_run() {
    let (_directory, service, backup_dir) = service();
    let service = Arc::new(service);
    let barrier = Arc::new(Barrier::new(4));

    let handles: Vec<_> = (0..4)
        .map(|_| {
            let service = Arc::clone(&service);
            let barrier = Arc::clone(&barrier);
            std::thread::spawn(move || {
                barrier.wait();
                service.run(timestamp("2026-07-17T01:00:00.000Z"), BackupTrigger::Daily)
            })
        })
        .collect();
    let outcomes: Vec<_> = handles
        .into_iter()
        .map(|handle| handle.join().unwrap().unwrap())
        .collect();

    let completed = outcomes
        .iter()
        .filter(|outcome| matches!(outcome, BackupRunOutcome::Completed(_)))
        .count();
    assert_eq!(completed, 1, "exactly one run may win: {outcomes:?}");
    assert!(
        outcomes.iter().all(|outcome| matches!(
            outcome,
            BackupRunOutcome::Completed(_)
                | BackupRunOutcome::SkippedBusy
                | BackupRunOutcome::SkippedUpToDate
        )),
        "contenders skip instead of failing: {outcomes:?}"
    );
    assert_eq!(backup_file_names(&backup_dir).len(), 1);
    assert_eq!(run_outcomes(service.database_path()), ["succeeded"]);
}

#[test]
fn service_rotates_to_the_retention_limit() {
    let (_directory, service, backup_dir) = service();

    for day in 1..=(RETAINED_BACKUP_COUNT + 2) {
        let now = timestamp(&format!("2026-07-{day:02}T01:00:00.000Z"));
        let outcome = service.run(now, BackupTrigger::Daily).unwrap();
        assert!(matches!(outcome, BackupRunOutcome::Completed(_)));
    }

    let names = backup_file_names(&backup_dir);
    assert_eq!(names.len(), RETAINED_BACKUP_COUNT);
    assert_eq!(
        names.first().unwrap(),
        "gla-backup-20260703T010000.000Z.sqlite3",
        "the two oldest backups rotated away"
    );
    assert_eq!(
        names.last().unwrap(),
        "gla-backup-20260709T010000.000Z.sqlite3"
    );
}

#[test]
fn service_cleanup_removes_stale_temporary_files() {
    let (_directory, service, backup_dir) = service();
    std::fs::create_dir_all(&backup_dir).unwrap();
    std::fs::write(
        backup_dir.join(".gla-backup-20260701T000000.000Z.sqlite3.tmp"),
        b"partial",
    )
    .unwrap();

    assert_eq!(service.cleanup_stale_temp_files().unwrap(), 1);
}
