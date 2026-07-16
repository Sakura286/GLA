use gla_storage_sqlite::{LATEST_SCHEMA_VERSION, StorageError, open_connection, run_migrations};

#[test]
fn migration_runner_is_idempotent_and_records_latest_version() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("gla.db");
    let mut connection = open_connection(&path).unwrap();

    run_migrations(&mut connection).unwrap();
    run_migrations(&mut connection).unwrap();

    let versions: Vec<i64> = connection
        .prepare("SELECT version FROM schema_migrations ORDER BY version")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(versions, vec![LATEST_SCHEMA_VERSION]);
}

#[test]
fn migration_runner_rejects_a_database_from_a_newer_application() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("future.db");
    let mut connection = open_connection(&path).unwrap();
    run_migrations(&mut connection).unwrap();
    connection
        .execute(
            "INSERT INTO schema_migrations(version, description, applied_at) VALUES (?1, 'future', '2026-07-15T00:00:00.000Z')",
            [LATEST_SCHEMA_VERSION + 1],
        )
        .unwrap();

    assert!(matches!(
        run_migrations(&mut connection),
        Err(StorageError::DatabaseVersionTooNew { .. })
    ));
}
