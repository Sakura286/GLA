//! Restore behavior tests for archive v1 (Phase 6 Gate 10).

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use gla_application::{
    ARCHIVE_LIMITS, AppPaths, ExportReport, RestoreError, RestoreRecovery, export_archive,
    recover_interrupted_restore, restore_archive,
};
use gla_domain::{MediaAsset, MediaAssetId, Timestamp};
use gla_storage_sqlite::{
    SqliteMediaRepository, begin_write_transaction, open_connection, run_migrations,
};
use sha2::{Digest, Sha256};

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

struct Env {
    _directory: tempfile::TempDir,
    paths: AppPaths,
}

fn env(label: &str) -> Env {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join(label);
    let paths = AppPaths {
        config: root.join("config"),
        data: root.join("data"),
        state: root.join("state"),
        cache: root.join("cache"),
        runtime: Some(root.join("runtime")),
    };
    for dir in [&paths.config, &paths.data, &paths.state, &paths.cache] {
        std::fs::create_dir_all(dir).unwrap();
    }
    let mut connection = open_connection(&paths.data.join("gla.sqlite3")).unwrap();
    run_migrations(&mut connection).unwrap();
    Env {
        _directory: directory,
        paths,
    }
}

fn add_game(paths: &AppPaths, id: &str, title: &str) {
    let connection = open_connection(&paths.data.join("gla.sqlite3")).unwrap();
    connection
        .execute(
            "INSERT INTO games VALUES (?1,?2,NULL,?3)",
            [id, title, Timestamp::now().to_storage_string().as_str()],
        )
        .unwrap();
}

fn game_titles(paths: &AppPaths) -> Vec<String> {
    let connection = open_connection(&paths.data.join("gla.sqlite3")).unwrap();
    connection
        .prepare("SELECT title FROM games ORDER BY title")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<Vec<String>, _>>()
        .unwrap()
}

fn add_media(paths: &AppPaths, content: &[u8]) -> String {
    let hash = sha256_hex(content);
    let mut connection = open_connection(&paths.data.join("gla.sqlite3")).unwrap();
    let asset = MediaAsset::new(
        MediaAssetId::new(),
        hash.clone(),
        format!("media/sha256/{hash}.png"),
        "image/png".to_owned(),
        Timestamp::now(),
    )
    .unwrap();
    let transaction = begin_write_transaction(&mut connection).unwrap();
    SqliteMediaRepository::create(&transaction, &asset).unwrap();
    transaction.commit().unwrap();
    let path = paths.data.join("media/sha256").join(format!("{hash}.png"));
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, content).unwrap();
    hash
}

fn export_from(source: &AppPaths, destination: &Path) -> ExportReport {
    std::fs::create_dir_all(destination.parent().unwrap()).unwrap();
    export_archive(
        source,
        destination,
        Timestamp::now(),
        None,
        &ARCHIVE_LIMITS,
        None,
    )
    .unwrap()
}

fn restore_into(target: &AppPaths, archive: &Path) -> gla_application::RestoreReport {
    restore_archive(target, archive, Timestamp::now(), &ARCHIVE_LIMITS, None).unwrap()
}

fn read_journal(state: &Path) -> Option<serde_json::Value> {
    let bytes = std::fs::read(state.join("restore.journal")).ok()?;
    serde_json::from_slice(&bytes).unwrap()
}

fn staging_files(root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(directory) = stack.pop() {
        if let Ok(entries) = std::fs::read_dir(&directory) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                } else {
                    found.push(path);
                }
            }
        }
    }
    found
}

#[test]
fn restore_round_trips_database_media_config_and_personal_dictionaries() {
    let source = env("source");
    add_game(
        &source.paths,
        "11111111-1111-4111-8111-111111111111",
        "alpha",
    );
    add_game(
        &source.paths,
        "22222222-2222-4222-8222-222222222222",
        "beta",
    );
    let media_hash = add_media(&source.paths, b"crop-content");
    std::fs::write(
        source.paths.config.join("active-game-profile-v1.json"),
        b"{\"schema_version\":1,\"from\":\"source\"}",
    )
    .unwrap();
    let personal_id = "123e4567-e89b-42d3-a456-426614174000";
    {
        let connection = open_connection(&source.paths.data.join("gla.sqlite3")).unwrap();
        connection
            .execute(
                "INSERT INTO resource_packages(
                     id,kind,version,source_url,license_id,checksum,installed,created_at,state,origin
                 ) VALUES (?1,'personal-dict','1','https://example.invalid','MIT','sum',1,?2,'active','user_imported_personal')",
                [personal_id, Timestamp::now().to_storage_string().as_str()],
            )
            .unwrap();
    }
    let personal_dir = source
        .paths
        .data
        .join("personal-dictionaries")
        .join(personal_id);
    std::fs::create_dir_all(&personal_dir).unwrap();
    std::fs::write(personal_dir.join("term_bank_1.json"), b"[1]").unwrap();
    let archive = source._directory.path().join("roundtrip.zip");
    export_from(&source.paths, &archive);

    let target = env("target");
    add_game(
        &target.paths,
        "33333333-3333-4333-8333-333333333333",
        "old-data",
    );
    std::fs::write(
        target.paths.config.join("active-game-profile-v1.json"),
        b"{\"schema_version\":1,\"from\":\"target\"}",
    )
    .unwrap();

    let report = restore_into(&target.paths, &archive);

    assert_eq!(game_titles(&target.paths), vec!["alpha", "beta"]);
    assert_eq!(
        std::fs::read(
            target
                .paths
                .data
                .join("media/sha256")
                .join(format!("{media_hash}.png"))
        )
        .unwrap(),
        b"crop-content"
    );
    assert_eq!(
        std::fs::read(target.paths.config.join("active-game-profile-v1.json")).unwrap(),
        b"{\"schema_version\":1,\"from\":\"source\"}"
    );
    assert_eq!(
        std::fs::read(
            target
                .paths
                .data
                .join("personal-dictionaries")
                .join(personal_id)
                .join("term_bank_1.json")
        )
        .unwrap(),
        b"[1]"
    );
    assert!(report.media_restored >= 1);
    assert!(
        read_journal(&target.paths.state).is_none(),
        "journal is removed after commit"
    );
    assert!(
        staging_files(&target.paths.data.join(".restore-staging")).is_empty(),
        "staging is removed after commit"
    );
    assert!(
        !target
            .paths
            .data
            .join(".gla.sqlite3.replaced-by-restore")
            .exists(),
        "replaced targets are removed after commit"
    );
}

#[test]
fn restore_creates_a_safety_backup_outside_the_daily_rotation() {
    let source = env("source");
    add_game(
        &source.paths,
        "11111111-1111-4111-8111-111111111111",
        "alpha",
    );
    let archive = source._directory.path().join("safety.zip");
    export_from(&source.paths, &archive);
    let target = env("target");
    add_game(
        &target.paths,
        "33333333-3333-4333-8333-333333333333",
        "old-data",
    );

    let report = restore_into(&target.paths, &archive);

    let safety_dir = target.paths.state.join("backups/safety");
    let backups = std::fs::read_dir(&safety_dir)
        .unwrap()
        .flatten()
        .collect::<Vec<_>>();
    assert_eq!(backups.len(), 1, "exactly one safety backup is retained");
    assert_eq!(
        report.safety_backup,
        backups[0].file_name().to_string_lossy()
    );
    gla_storage_sqlite::validate_backup_file(&backups[0].path()).unwrap();
    let connection = open_connection(&backups[0].path()).unwrap();
    let title: String = connection
        .query_row("SELECT title FROM games", [], |row| row.get(0))
        .unwrap();
    assert_eq!(
        title, "old-data",
        "the safety backup preserves pre-restore data"
    );
}

#[test]
fn restore_merges_media_without_removing_files_the_archive_lacks() {
    let source = env("source");
    let archived = add_media(&source.paths, b"archived-crop");
    let archive = source._directory.path().join("merge.zip");
    export_from(&source.paths, &archive);
    let target = env("target");
    let extra = add_media(&target.paths, b"target-only-crop");

    restore_into(&target.paths, &archive);

    for hash in [archived, extra] {
        assert!(
            target
                .paths
                .data
                .join("media/sha256")
                .join(format!("{hash}.png"))
                .exists(),
            "media {hash} must survive the restore"
        );
    }
}

#[test]
fn a_hostile_or_corrupt_archive_changes_nothing() {
    let source = env("source");
    add_game(
        &source.paths,
        "11111111-1111-4111-8111-111111111111",
        "alpha",
    );
    let archive = source._directory.path().join("corrupt.zip");
    export_from(&source.paths, &archive);
    let mut bytes = std::fs::read(&archive).unwrap();
    bytes.truncate(bytes.len() - 3);
    let corrupt = source._directory.path().join("truncated.zip");
    std::fs::write(&corrupt, bytes).unwrap();
    let target = env("target");
    add_game(
        &target.paths,
        "33333333-3333-4333-8333-333333333333",
        "old-data",
    );

    let outcome = restore_archive(
        &target.paths,
        &corrupt,
        Timestamp::now(),
        &ARCHIVE_LIMITS,
        None,
    );

    assert!(matches!(outcome, Err(RestoreError::Archive(_))));
    assert_eq!(game_titles(&target.paths), vec!["old-data"]);
    assert!(read_journal(&target.paths.state).is_none());
    assert!(staging_files(&target.paths.data.join(".restore-staging")).is_empty());
}

#[test]
fn a_cancelled_restore_changes_nothing() {
    let source = env("source");
    add_game(
        &source.paths,
        "11111111-1111-4111-8111-111111111111",
        "alpha",
    );
    let archive = source._directory.path().join("cancel.zip");
    export_from(&source.paths, &archive);
    let target = env("target");
    add_game(
        &target.paths,
        "33333333-3333-4333-8333-333333333333",
        "old-data",
    );
    let cancel = AtomicBool::new(true);

    let outcome = restore_archive(
        &target.paths,
        &archive,
        Timestamp::now(),
        &ARCHIVE_LIMITS,
        Some(&cancel),
    );

    assert!(matches!(outcome, Err(RestoreError::Cancelled)));
    assert_eq!(game_titles(&target.paths), vec!["old-data"]);
}

#[test]
fn recovery_cleans_up_a_prepared_restore_that_never_switched() {
    let target = env("target");
    add_game(
        &target.paths,
        "33333333-3333-4333-8333-333333333333",
        "old-data",
    );
    let staging = target.paths.data.join(".restore-staging");
    std::fs::create_dir_all(&staging).unwrap();
    std::fs::write(staging.join("gla.sqlite3"), b"staged-database").unwrap();
    write_journal(
        &target.paths.state,
        "prepared",
        Some(&sha256_hex(b"staged-database")),
    );

    let recovery = recover_interrupted_restore(&target.paths).unwrap();

    assert_eq!(recovery, RestoreRecovery::DiscardedPrepared);
    assert_eq!(game_titles(&target.paths), vec!["old-data"]);
    assert!(read_journal(&target.paths.state).is_none());
    assert!(staging_files(&staging).is_empty());
}

#[test]
fn recovery_finishes_a_switch_interrupted_before_the_database_rename() {
    let source = env("source");
    add_game(
        &source.paths,
        "11111111-1111-4111-8111-111111111111",
        "new-data",
    );
    let target = env("target");
    add_game(
        &target.paths,
        "33333333-3333-4333-8333-333333333333",
        "old-data",
    );
    // Simulate a crash after the live database was moved aside but before the
    // staged database was renamed into place.
    let staging = target.paths.data.join(".restore-staging");
    std::fs::create_dir_all(&staging).unwrap();
    std::fs::copy(
        source.paths.data.join("gla.sqlite3"),
        staging.join("gla.sqlite3"),
    )
    .unwrap();
    std::fs::rename(
        target.paths.data.join("gla.sqlite3"),
        target.paths.data.join(".gla.sqlite3.replaced-by-restore"),
    )
    .unwrap();
    let staged_hash = sha256_hex(&std::fs::read(staging.join("gla.sqlite3")).unwrap());
    write_journal(&target.paths.state, "switching", Some(&staged_hash));

    let recovery = recover_interrupted_restore(&target.paths).unwrap();

    assert_eq!(recovery, RestoreRecovery::CompletedSwitch);
    assert_eq!(game_titles(&target.paths), vec!["new-data"]);
    assert!(read_journal(&target.paths.state).is_none());
    assert!(staging_files(&staging).is_empty());
    assert!(
        !target
            .paths
            .data
            .join(".gla.sqlite3.replaced-by-restore")
            .exists()
    );
}

#[test]
fn recovery_rolls_back_when_the_staged_database_is_corrupt() {
    let source = env("source");
    add_game(
        &source.paths,
        "11111111-1111-4111-8111-111111111111",
        "new-data",
    );
    let target = env("target");
    add_game(
        &target.paths,
        "33333333-3333-4333-8333-333333333333",
        "old-data",
    );
    let staging = target.paths.data.join(".restore-staging");
    std::fs::create_dir_all(&staging).unwrap();
    std::fs::write(staging.join("gla.sqlite3"), b"corrupted-staged-database").unwrap();
    std::fs::rename(
        target.paths.data.join("gla.sqlite3"),
        target.paths.data.join(".gla.sqlite3.replaced-by-restore"),
    )
    .unwrap();
    // The journal recorded the hash of the intact staged database, so the
    // corrupted staging no longer matches it.
    write_journal(
        &target.paths.state,
        "switching",
        Some(&sha256_hex(b"intact-staged-database")),
    );

    let recovery = recover_interrupted_restore(&target.paths).unwrap();

    assert_eq!(recovery, RestoreRecovery::RolledBack);
    assert_eq!(game_titles(&target.paths), vec!["old-data"]);
    assert!(read_journal(&target.paths.state).is_none());
    assert!(staging_files(&staging).is_empty());
}

#[test]
fn recovery_cleans_up_a_committed_restore() {
    let target = env("target");
    add_game(
        &target.paths,
        "33333333-3333-4333-8333-333333333333",
        "kept",
    );
    let staging = target.paths.data.join(".restore-staging");
    std::fs::create_dir_all(&staging).unwrap();
    std::fs::write(staging.join("leftover"), b"x").unwrap();
    std::fs::write(
        target.paths.data.join(".gla.sqlite3.replaced-by-restore"),
        b"previous",
    )
    .unwrap();
    write_journal(&target.paths.state, "committed", None);

    let recovery = recover_interrupted_restore(&target.paths).unwrap();

    assert_eq!(recovery, RestoreRecovery::CompletedSwitch);
    assert_eq!(game_titles(&target.paths), vec!["kept"]);
    assert!(read_journal(&target.paths.state).is_none());
    assert!(staging_files(&staging).is_empty());
    assert!(
        !target
            .paths
            .data
            .join(".gla.sqlite3.replaced-by-restore")
            .exists()
    );
}

#[test]
fn restore_marks_missing_rebuildable_resources_for_reinstall() {
    let source = env("source");
    add_game(
        &source.paths,
        "11111111-1111-4111-8111-111111111111",
        "alpha",
    );
    {
        let connection = open_connection(&source.paths.data.join("gla.sqlite3")).unwrap();
        connection
            .execute(
                "INSERT INTO resource_packages(
                     id,kind,version,source_url,license_id,checksum,installed,created_at,state,origin
                 ) VALUES ('323e4567-e89b-42d3-a456-426614174000','analyzer','v1','https://example.invalid','MIT','sum',1,?1,'active','built_in_rebuildable')",
                [Timestamp::now().to_storage_string().as_str()],
            )
            .unwrap();
    }
    let archive = source._directory.path().join("reconcile.zip");
    export_from(&source.paths, &archive);
    let target = env("target");

    let report = restore_into(&target.paths, &archive);

    assert_eq!(
        report.resources_requiring_reinstall,
        vec!["analyzer v1".to_owned()]
    );
    let connection = open_connection(&target.paths.data.join("gla.sqlite3")).unwrap();
    let state: String = connection
        .query_row("SELECT state FROM resource_packages", [], |row| row.get(0))
        .unwrap();
    assert_eq!(
        state, "failed",
        "missing rebuildable resource marked reinstallable"
    );
}

fn write_journal(state: &Path, state_value: &str, staged_sha256: Option<&str>) {
    let journal = serde_json::json!({
        "version": 1,
        "state": state_value,
        "created_at": "2026-07-17T00:00:00.000Z",
        "database": staged_sha256.map(|hash| serde_json::json!({ "staged_sha256": hash })),
    });
    std::fs::write(
        state.join("restore.journal"),
        serde_json::to_vec(&journal).unwrap(),
    )
    .unwrap();
}
