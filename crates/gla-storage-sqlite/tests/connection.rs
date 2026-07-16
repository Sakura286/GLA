use gla_storage_sqlite::open_connection;

#[test]
fn connections_enable_foreign_keys_and_wal() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("gla.db");

    let connection = open_connection(&path).unwrap();
    let foreign_keys: i64 = connection
        .query_row("PRAGMA foreign_keys", [], |row| row.get(0))
        .unwrap();
    let journal_mode: String = connection
        .query_row("PRAGMA journal_mode", [], |row| row.get(0))
        .unwrap();

    assert_eq!(foreign_keys, 1);
    assert_eq!(journal_mode, "wal");
    assert_eq!(
        connection
            .query_row("SELECT sqlite_version()", [], |row| row.get::<_, String>(0))
            .unwrap(),
        "3.51.3"
    );

    drop(connection);
    let reopened = open_connection(&path).unwrap();
    assert_eq!(
        reopened
            .query_row("PRAGMA foreign_keys", [], |row| row.get::<_, i64>(0))
            .unwrap(),
        1
    );
}
