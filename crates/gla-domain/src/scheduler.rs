use serde::Serialize;

use crate::{DomainError, SchedulerConfigId, Timestamp};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SchedulerConfig {
    id: SchedulerConfigId,
    algorithm: String,
    wrapper_policy_version: String,
    upstream_crate_version: String,
    parameters_json: String,
    parameters_hash: String,
    desired_retention: f64,
    maximum_interval_days: u32,
    created_at: Timestamp,
}

impl SchedulerConfig {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: SchedulerConfigId,
        algorithm: String,
        wrapper_policy_version: String,
        upstream_crate_version: String,
        parameters_json: String,
        parameters_hash: String,
        desired_retention: f64,
        maximum_interval_days: u32,
        created_at: Timestamp,
    ) -> Result<Self, DomainError> {
        for (field, value) in [
            ("algorithm", algorithm.as_str()),
            ("wrapper_policy_version", wrapper_policy_version.as_str()),
            ("upstream_crate_version", upstream_crate_version.as_str()),
            ("parameters_json", parameters_json.as_str()),
            ("parameters_hash", parameters_hash.as_str()),
        ] {
            if value.is_empty() {
                return Err(DomainError::EmptyField { field });
            }
        }
        if !desired_retention.is_finite() || desired_retention <= 0.0 || desired_retention >= 1.0 {
            return Err(DomainError::ValueOutOfRange {
                field: "desired_retention",
            });
        }
        if !(1..=36_500).contains(&maximum_interval_days) {
            return Err(DomainError::ValueOutOfRange {
                field: "maximum_interval_days",
            });
        }
        Ok(Self {
            id,
            algorithm,
            wrapper_policy_version,
            upstream_crate_version,
            parameters_json,
            parameters_hash,
            desired_retention,
            maximum_interval_days,
            created_at,
        })
    }

    pub const fn id(&self) -> SchedulerConfigId {
        self.id
    }
    pub fn algorithm(&self) -> &str {
        &self.algorithm
    }
    pub fn wrapper_policy_version(&self) -> &str {
        &self.wrapper_policy_version
    }
    pub fn upstream_crate_version(&self) -> &str {
        &self.upstream_crate_version
    }
    pub fn parameters_json(&self) -> &str {
        &self.parameters_json
    }
    pub fn parameters_hash(&self) -> &str {
        &self.parameters_hash
    }
    pub const fn desired_retention(&self) -> f64 {
        self.desired_retention
    }
    pub const fn maximum_interval_days(&self) -> u32 {
        self.maximum_interval_days
    }
    pub const fn created_at(&self) -> Timestamp {
        self.created_at
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReviewSettings {
    new_limit: u32,
    review_limit: u32,
    active_scheduler_config_id: SchedulerConfigId,
    updated_at: Timestamp,
}

impl ReviewSettings {
    pub fn new(
        new_limit: u32,
        review_limit: u32,
        active_scheduler_config_id: SchedulerConfigId,
        updated_at: Timestamp,
    ) -> Result<Self, DomainError> {
        if new_limit > 9_999 {
            return Err(DomainError::ValueOutOfRange { field: "new_limit" });
        }
        if review_limit > 9_999 {
            return Err(DomainError::ValueOutOfRange {
                field: "review_limit",
            });
        }
        Ok(Self {
            new_limit,
            review_limit,
            active_scheduler_config_id,
            updated_at,
        })
    }

    pub const fn new_limit(&self) -> u32 {
        self.new_limit
    }
    pub const fn review_limit(&self) -> u32 {
        self.review_limit
    }
    pub const fn active_scheduler_config_id(&self) -> SchedulerConfigId {
        self.active_scheduler_config_id
    }
    pub const fn updated_at(&self) -> Timestamp {
        self.updated_at
    }
}

#[cfg(test)]
mod tests {
    use super::{ReviewSettings, SchedulerConfig};
    use crate::{DomainError, SchedulerConfigId, Timestamp};

    fn config(retention: f64, maximum_interval_days: u32) -> Result<SchedulerConfig, DomainError> {
        SchedulerConfig::new(
            SchedulerConfigId::new(),
            "fsrs-6".into(),
            "gla-fsrs-wrapper-v1".into(),
            "6.6.1".into(),
            "{}".into(),
            "hash".into(),
            retention,
            maximum_interval_days,
            Timestamp::now(),
        )
    }

    #[test]
    fn scheduler_config_rejects_invalid_retention_and_interval() {
        assert_eq!(
            config(1.0, 36500),
            Err(DomainError::ValueOutOfRange {
                field: "desired_retention"
            })
        );
        assert_eq!(
            config(0.9, 0),
            Err(DomainError::ValueOutOfRange {
                field: "maximum_interval_days"
            })
        );
    }

    #[test]
    fn review_settings_accept_zero_but_reject_values_above_9999() {
        assert!(ReviewSettings::new(0, 0, SchedulerConfigId::new(), Timestamp::now()).is_ok());
        assert_eq!(
            ReviewSettings::new(10_000, 200, SchedulerConfigId::new(), Timestamp::now()),
            Err(DomainError::ValueOutOfRange { field: "new_limit" })
        );
    }
}
