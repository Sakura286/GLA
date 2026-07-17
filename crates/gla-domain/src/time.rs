use chrono::{DateTime, SecondsFormat, Utc};
use serde::Serialize;

use crate::DomainError;

/// Largest accepted UTC offset in minutes, matching the `review_logs`
/// schema check (UTC-14:00 through UTC+14:00).
pub const MAX_UTC_OFFSET_MINUTES: i32 = 14 * 60;

/// Local calendar day (`YYYY-MM-DD`) used for study quota accounting. The
/// day is derived from the UTC instant shifted by the device's UTC offset at
/// that moment; once stored on a review log it never changes.
pub fn study_day_for(timestamp: Timestamp, utc_offset_minutes: i32) -> Result<String, DomainError> {
    if !(-MAX_UTC_OFFSET_MINUTES..=MAX_UTC_OFFSET_MINUTES).contains(&utc_offset_minutes) {
        return Err(DomainError::ValueOutOfRange {
            field: "utc_offset_minutes",
        });
    }
    let local = timestamp.as_datetime() + chrono::Duration::minutes(i64::from(utc_offset_minutes));
    Ok(local.date_naive().to_string())
}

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

    /// Adds whole days. Day counts are bounded by the validated maximum
    /// scheduler interval (36500), so the result is always representable.
    pub fn plus_days(self, days: u32) -> Self {
        Self::from_datetime(
            self.0
                .checked_add_signed(chrono::Duration::days(i64::from(days)))
                .expect("bounded day counts stay within the representable range"),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{Timestamp, study_day_for};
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

    #[test]
    fn study_day_matches_the_frozen_fixture_boundary_cases() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/phase6/study-day-cases-v1.json");
        let fixture: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        assert_eq!(fixture["schema_version"], 1);
        let mut matched_ids = Vec::new();
        for case in fixture["cases"].as_array().unwrap() {
            let (Some(utc), Some(offset), Some(expected)) = (
                case["utc"].as_str(),
                case["offset_minutes"].as_i64(),
                case["expected_study_day"].as_str(),
            ) else {
                continue;
            };
            let timestamp =
                Timestamp::from_datetime(DateTime::parse_from_rfc3339(utc).unwrap().to_utc());
            assert_eq!(
                study_day_for(timestamp, i32::try_from(offset).unwrap()).unwrap(),
                expected,
                "fixture case {}",
                case["id"].as_str().unwrap()
            );
            matched_ids.push(case["id"].as_str().unwrap());
        }
        assert_eq!(
            matched_ids,
            [
                "positive-offset-before-local-midnight",
                "positive-offset-at-local-midnight",
                "negative-offset-previous-local-day",
            ]
        );
    }

    #[test]
    fn study_day_rejects_offsets_beyond_fourteen_hours() {
        let timestamp = Timestamp::from_datetime(
            DateTime::parse_from_rfc3339("2026-07-17T00:00:00.000Z")
                .unwrap()
                .to_utc(),
        );
        for offset in [-841, 841, i32::MIN, i32::MAX] {
            assert_eq!(
                study_day_for(timestamp, offset),
                Err(crate::DomainError::ValueOutOfRange {
                    field: "utc_offset_minutes"
                }),
                "offset {offset}"
            );
        }
        for offset in [-840, 0, 840] {
            assert!(study_day_for(timestamp, offset).is_ok(), "offset {offset}");
        }
    }

    #[test]
    fn plus_days_adds_whole_days_preserving_the_instant_within_a_day() {
        let timestamp = Timestamp::from_datetime(
            DateTime::parse_from_rfc3339("2026-07-17T15:59:59.999Z")
                .unwrap()
                .to_utc(),
        );
        assert_eq!(timestamp.plus_days(0), timestamp);
        assert_eq!(
            timestamp.plus_days(2).to_storage_string(),
            "2026-07-19T15:59:59.999Z"
        );
    }
}
