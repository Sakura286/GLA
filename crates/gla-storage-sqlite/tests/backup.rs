use std::{
    sync::{Arc, Barrier},
    thread,
    time::Duration,
};

use gla_storage_sqlite::{backup_database, open_connection, run_migrations};

#[test]
fn backup_during_wal_writes_reopens_as_a_complete_committed_snapshot() {
    let directory = tempfile::tempdir().unwrap();
    let source_path = directory.path().join("source.db");
    let backup_path = directory.path().join("backup.db");
    let mut source = open_connection(&source_path).unwrap();
    run_migrations(&mut source).unwrap();
    source
        .execute_batch(
            "CREATE TABLE backup_markers(sequence INTEGER PRIMARY KEY);
         INSERT INTO backup_markers(sequence) VALUES (0);",
        )
        .unwrap();

    let barrier = Arc::new(Barrier::new(2));
    let writer_barrier = Arc::clone(&barrier);
    let writer_path = source_path.clone();
    let writer = thread::spawn(move || {
        let writer = open_connection(&writer_path).unwrap();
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
    backup_database(&source, &backup_path).unwrap();
    writer.join().unwrap();

    let backup = rusqlite::Connection::open(&backup_path).unwrap();
    assert_eq!(
        backup
            .query_row("PRAGMA integrity_check", [], |row| row.get::<_, String>(0))
            .unwrap(),
        "ok"
    );
    let foreign_key_violations: i64 = backup
        .query_row("SELECT COUNT(*) FROM pragma_foreign_key_check", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(foreign_key_violations, 0);
    let (count, minimum, maximum): (i64, i64, i64) = backup
        .query_row(
            "SELECT COUNT(*),MIN(sequence),MAX(sequence) FROM backup_markers",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .unwrap();
    assert_eq!(minimum, 0);
    assert_eq!(maximum, count - 1);
    assert!((1..=101).contains(&count));
}
