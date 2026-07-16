use chrono::Utc;
use gla_domain::Timestamp;
use uuid::Uuid;

use crate::StorageError;

pub(crate) fn parse_uuid(value: &str, field: &'static str) -> Result<Uuid, StorageError> {
    let parsed = Uuid::parse_str(value).map_err(|_| StorageError::InvalidStoredValue {
        field,
        value: value.to_owned(),
    })?;
    if parsed.hyphenated().to_string() != value {
        return Err(StorageError::InvalidStoredValue {
            field,
            value: value.to_owned(),
        });
    }
    Ok(parsed)
}

pub(crate) fn parse_timestamp(value: &str, field: &'static str) -> Result<Timestamp, StorageError> {
    let parsed = chrono::DateTime::parse_from_rfc3339(value).map_err(|_| {
        StorageError::InvalidStoredValue {
            field,
            value: value.to_owned(),
        }
    })?;
    let timestamp = Timestamp::from_datetime(parsed.with_timezone(&Utc));
    if timestamp.to_storage_string() != value {
        return Err(StorageError::InvalidStoredValue {
            field,
            value: value.to_owned(),
        });
    }
    Ok(timestamp)
}

#[cfg(test)]
mod tests {
    use super::{parse_timestamp, parse_uuid};
    use crate::StorageError;

    #[test]
    fn storage_codecs_reject_parseable_but_non_canonical_values() {
        assert!(matches!(
            parse_uuid("A0B1C2D3-E4F5-4678-9ABC-DEF012345678", "id"),
            Err(StorageError::InvalidStoredValue { .. })
        ));
        assert!(matches!(
            parse_timestamp("2026-07-15T00:00:00Z", "created_at"),
            Err(StorageError::InvalidStoredValue { .. })
        ));
    }
}
