use chrono::{DateTime, SecondsFormat, Utc};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(transparent)]
pub struct Timestamp(DateTime<Utc>);

impl Timestamp {
    pub fn from_datetime(value: DateTime<Utc>) -> Self {
        Self(
            DateTime::from_timestamp_millis(value.timestamp_millis())
                .expect("an existing DateTime always has a representable millisecond timestamp"),
        )
    }

    pub fn now() -> Self {
        Self::from_datetime(Utc::now())
    }

    pub const fn as_datetime(self) -> DateTime<Utc> {
        self.0
    }

    pub fn to_storage_string(self) -> String {
        self.0.to_rfc3339_opts(SecondsFormat::Millis, true)
    }
}

#[cfg(test)]
mod tests {
    use super::Timestamp;
    use chrono::{DateTime, Utc};

    #[test]
    fn timestamp_storage_format_is_fixed_millisecond_utc() {
        let value = DateTime::parse_from_rfc3339("2026-07-15T12:00:00.123456+08:00")
            .unwrap()
            .with_timezone(&Utc);

        assert_eq!(
            Timestamp::from_datetime(value).to_storage_string(),
            "2026-07-15T04:00:00.123Z"
        );
    }

    #[test]
    fn timestamp_domain_value_is_normalized_to_storage_precision() {
        let value = DateTime::parse_from_rfc3339("2026-07-15T04:00:00.123456Z")
            .unwrap()
            .with_timezone(&Utc);
        assert_eq!(
            Timestamp::from_datetime(value)
                .as_datetime()
                .timestamp_subsec_nanos(),
            123_000_000
        );
    }
}
