use serde::Serialize;

use crate::{
    AiProviderId, AiRequestId, AiUsageId, CaptureSessionId, DomainError, Timestamp,
    UtteranceRevisionId,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AiProvider {
    id: AiProviderId,
    name: String,
    base_url: String,
    default_model: String,
    created_at: Timestamp,
}

impl AiProvider {
    pub fn new(
        id: AiProviderId,
        name: String,
        base_url: String,
        default_model: String,
        created_at: Timestamp,
    ) -> Result<Self, DomainError> {
        for (field, value) in [
            ("name", name.as_str()),
            ("base_url", base_url.as_str()),
            ("default_model", default_model.as_str()),
        ] {
            if value.is_empty() {
                return Err(DomainError::EmptyField { field });
            }
        }
        Ok(Self {
            id,
            name,
            base_url,
            default_model,
            created_at,
        })
    }

    pub const fn id(&self) -> AiProviderId {
        self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    pub fn default_model(&self) -> &str {
        &self.default_model
    }

    pub const fn created_at(&self) -> Timestamp {
        self.created_at
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AiRequest {
    id: AiRequestId,
    provider_id: AiProviderId,
    capture_session_id: CaptureSessionId,
    revision_id: Option<UtteranceRevisionId>,
    target_language: String,
    prompt_version: String,
    schema_version: String,
    created_at: Timestamp,
}

impl AiRequest {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: AiRequestId,
        provider_id: AiProviderId,
        capture_session_id: CaptureSessionId,
        revision_id: Option<UtteranceRevisionId>,
        target_language: String,
        prompt_version: String,
        schema_version: String,
        created_at: Timestamp,
    ) -> Result<Self, DomainError> {
        for (field, value) in [
            ("target_language", target_language.as_str()),
            ("prompt_version", prompt_version.as_str()),
            ("schema_version", schema_version.as_str()),
        ] {
            if value.is_empty() {
                return Err(DomainError::EmptyField { field });
            }
        }
        Ok(Self {
            id,
            provider_id,
            capture_session_id,
            revision_id,
            target_language,
            prompt_version,
            schema_version,
            created_at,
        })
    }

    pub const fn id(&self) -> AiRequestId {
        self.id
    }

    pub const fn provider_id(&self) -> AiProviderId {
        self.provider_id
    }

    pub const fn capture_session_id(&self) -> CaptureSessionId {
        self.capture_session_id
    }

    pub const fn revision_id(&self) -> Option<UtteranceRevisionId> {
        self.revision_id
    }

    pub fn target_language(&self) -> &str {
        &self.target_language
    }

    pub fn prompt_version(&self) -> &str {
        &self.prompt_version
    }

    pub fn schema_version(&self) -> &str {
        &self.schema_version
    }

    pub const fn created_at(&self) -> Timestamp {
        self.created_at
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UsageSource {
    Reported,
    Estimated,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AiUsage {
    id: AiUsageId,
    ai_request_id: AiRequestId,
    provider_id: AiProviderId,
    model_name: String,
    attempt_number: u32,
    input_tokens: u64,
    output_tokens: u64,
    usage_source: UsageSource,
    estimator_version: Option<String>,
    created_at: Timestamp,
}

impl AiUsage {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: AiUsageId,
        ai_request_id: AiRequestId,
        provider_id: AiProviderId,
        model_name: String,
        attempt_number: u32,
        input_tokens: u64,
        output_tokens: u64,
        usage_source: UsageSource,
        estimator_version: Option<String>,
        created_at: Timestamp,
    ) -> Result<Self, DomainError> {
        if model_name.is_empty() {
            return Err(DomainError::EmptyField {
                field: "model_name",
            });
        }
        if attempt_number == 0 {
            return Err(DomainError::NegativeValue {
                field: "attempt_number",
            });
        }
        match (usage_source, estimator_version.as_deref()) {
            (UsageSource::Reported, Some(_)) => {
                return Err(DomainError::ReportedUsageHasEstimator);
            }
            (UsageSource::Estimated, None | Some("")) => {
                return Err(DomainError::EstimatedUsageMissingEstimator);
            }
            (UsageSource::Reported, None) | (UsageSource::Estimated, Some(_)) => {}
        }
        Ok(Self {
            id,
            ai_request_id,
            provider_id,
            model_name,
            attempt_number,
            input_tokens,
            output_tokens,
            usage_source,
            estimator_version,
            created_at,
        })
    }

    pub const fn id(&self) -> AiUsageId {
        self.id
    }

    pub const fn ai_request_id(&self) -> AiRequestId {
        self.ai_request_id
    }

    pub const fn provider_id(&self) -> AiProviderId {
        self.provider_id
    }

    pub fn model_name(&self) -> &str {
        &self.model_name
    }

    pub const fn attempt_number(&self) -> u32 {
        self.attempt_number
    }

    pub const fn input_tokens(&self) -> u64 {
        self.input_tokens
    }

    pub const fn output_tokens(&self) -> u64 {
        self.output_tokens
    }

    pub const fn usage_source(&self) -> UsageSource {
        self.usage_source
    }

    pub fn estimator_version(&self) -> Option<&str> {
        self.estimator_version.as_deref()
    }

    pub const fn created_at(&self) -> Timestamp {
        self.created_at
    }
}

#[cfg(test)]
mod tests {
    use super::{AiUsage, UsageSource};
    use crate::{AiProviderId, AiRequestId, AiUsageId, DomainError, Timestamp};

    #[test]
    fn usage_source_and_estimator_are_bidirectionally_consistent() {
        let reported = AiUsage::new(
            AiUsageId::new(),
            AiRequestId::new(),
            AiProviderId::new(),
            "model".into(),
            1,
            10,
            5,
            UsageSource::Reported,
            Some("estimator-v1".into()),
            Timestamp::now(),
        );
        assert_eq!(reported, Err(DomainError::ReportedUsageHasEstimator));

        let estimated = AiUsage::new(
            AiUsageId::new(),
            AiRequestId::new(),
            AiProviderId::new(),
            "model".into(),
            1,
            10,
            5,
            UsageSource::Estimated,
            None,
            Timestamp::now(),
        );
        assert_eq!(estimated, Err(DomainError::EstimatedUsageMissingEstimator));
    }
}
