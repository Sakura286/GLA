use gla_domain::DomainError;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("SQLite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("domain validation error: {0}")]
    Domain(#[from] DomainError),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("database setting was not applied: {0}")]
    PragmaNotApplied(&'static str),
    #[error("invalid stored {field}: {value}")]
    InvalidStoredValue { field: &'static str, value: String },
    #[error("database is busy")]
    Busy,
    #[error("write conflict")]
    Conflict,
    #[error("database schema version {found} is newer than supported version {supported}")]
    DatabaseVersionTooNew { found: i64, supported: i64 },
    #[error("migration versions must be strictly increasing")]
    InvalidMigrationOrder,
    #[error("numeric value cannot be represented by SQLite")]
    NumericOutOfRange,
}

impl StorageError {
    pub(crate) fn from_sqlite(error: rusqlite::Error) -> Self {
        match error.sqlite_error_code() {
            Some(rusqlite::ErrorCode::DatabaseBusy | rusqlite::ErrorCode::DatabaseLocked) => {
                Self::Busy
            }
            Some(rusqlite::ErrorCode::ConstraintViolation) => Self::Conflict,
            _ => Self::Sqlite(error),
        }
    }
}
