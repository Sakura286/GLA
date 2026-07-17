use gla_domain::Timestamp;
use rusqlite::{Connection, params};

use crate::StorageError;

pub const LATEST_SCHEMA_VERSION: i64 = 5;

const SCHEMA_MIGRATIONS_TABLE: &str = "
CREATE TABLE IF NOT EXISTS schema_migrations (
    version INTEGER PRIMARY KEY,
    description TEXT NOT NULL,
    applied_at TEXT NOT NULL
);";

pub(crate) struct Migration {
    pub(crate) version: i64,
    pub(crate) description: &'static str,
    pub(crate) sql: &'static str,
}

const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        description: "initial domain schema",
        sql: include_str!("sql/migration_v1.sql"),
    },
    Migration {
        version: 2,
        description: "reader OCR provenance and history index",
        sql: include_str!("sql/migration_v2.sql"),
    },
    Migration {
        version: 3,
        description: "Japanese analysis and versioned dictionary resources",
        sql: include_str!("sql/migration_v3.sql"),
    },
    Migration {
        version: 4,
        description: "vocabulary collection, FSRS review, backup metadata",
        sql: include_str!("sql/migration_v4.sql"),
    },
    Migration {
        version: 5,
        description: "append-only backup run history",
        sql: include_str!("sql/migration_v5.sql"),
    },
];

pub fn run_migrations(connection: &mut Connection) -> Result<(), StorageError> {
    connection.execute_batch(SCHEMA_MIGRATIONS_TABLE)?;
    let current = current_version(connection)?;
    if current > LATEST_SCHEMA_VERSION {
        return Err(StorageError::DatabaseVersionTooNew {
            found: current,
            supported: LATEST_SCHEMA_VERSION,
        });
    }
    apply_migrations(connection, MIGRATIONS)
}

fn current_version(connection: &Connection) -> Result<i64, StorageError> {
    connection
        .query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
            [],
            |row| row.get(0),
        )
        .map_err(StorageError::from)
}

pub(crate) fn apply_migrations(
    connection: &mut Connection,
    migrations: &[Migration],
) -> Result<(), StorageError> {
    if migrations
        .first()
        .is_some_and(|migration| migration.version <= 0)
        || migrations
            .windows(2)
            .any(|pair| pair[0].version >= pair[1].version)
    {
        return Err(StorageError::InvalidMigrationOrder);
    }
    let current = current_version(connection)?;
    for migration in migrations
        .iter()
        .filter(|migration| migration.version > current)
    {
        let transaction = connection.transaction()?;
        transaction.execute_batch(migration.sql)?;
        transaction.execute(
            "INSERT INTO schema_migrations(version, description, applied_at) VALUES (?1, ?2, ?3)",
            params![
                migration.version,
                migration.description,
                Timestamp::now().to_storage_string()
            ],
        )?;
        transaction.commit()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{Migration, apply_migrations};
    use crate::StorageError;
    use rusqlite::Connection;

    fn connection_with_version_table() -> Connection {
        let connection = Connection::open_in_memory().unwrap();
        connection
            .execute_batch(super::SCHEMA_MIGRATIONS_TABLE)
            .unwrap();
        connection
    }

    #[test]
    fn migration_versions_must_be_strictly_increasing() {
        let mut connection = connection_with_version_table();
        let migrations = [
            Migration {
                version: 2,
                description: "two",
                sql: "SELECT 1;",
            },
            Migration {
                version: 1,
                description: "one",
                sql: "SELECT 1;",
            },
        ];

        assert!(matches!(
            apply_migrations(&mut connection, &migrations),
            Err(StorageError::InvalidMigrationOrder)
        ));
    }

    #[test]
    fn failed_migration_does_not_leave_ddl_or_version_row() {
        let mut connection = connection_with_version_table();
        let migrations = [Migration {
            version: 1,
            description: "broken",
            sql: "CREATE TABLE partial(id INTEGER); THIS IS NOT SQL;",
        }];

        assert!(apply_migrations(&mut connection, &migrations).is_err());
        let table_count: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='partial'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        let version_count: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM schema_migrations WHERE version=1",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!((table_count, version_count), (0, 0));
    }
}
