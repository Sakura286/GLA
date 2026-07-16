use serde::Serialize;

use crate::{AnalysisRunId, DomainError, Timestamp, UtteranceRevisionId};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AnalysisRun {
    id: AnalysisRunId,
    revision_id: UtteranceRevisionId,
    engine_name: String,
    resource_revision: String,
    config_hash: String,
    created_at: Timestamp,
}

impl AnalysisRun {
    pub fn new(
        id: AnalysisRunId,
        revision_id: UtteranceRevisionId,
        engine_name: String,
        resource_revision: String,
        config_hash: String,
        created_at: Timestamp,
    ) -> Result<Self, DomainError> {
        for (field, value) in [
            ("engine_name", engine_name.as_str()),
            ("resource_revision", resource_revision.as_str()),
            ("config_hash", config_hash.as_str()),
        ] {
            if value.is_empty() {
                return Err(DomainError::EmptyField { field });
            }
        }
        Ok(Self {
            id,
            revision_id,
            engine_name,
            resource_revision,
            config_hash,
            created_at,
        })
    }

    pub const fn id(&self) -> AnalysisRunId {
        self.id
    }
    pub const fn revision_id(&self) -> UtteranceRevisionId {
        self.revision_id
    }
    pub fn engine_name(&self) -> &str {
        &self.engine_name
    }
    pub fn resource_revision(&self) -> &str {
        &self.resource_revision
    }
    pub fn config_hash(&self) -> &str {
        &self.config_hash
    }
    pub const fn created_at(&self) -> Timestamp {
        self.created_at
    }
}

#[cfg(test)]
mod tests {
    use super::AnalysisRun;
    use crate::{AnalysisRunId, Timestamp, UtteranceRevisionId};

    #[test]
    fn analysis_provenance_exposes_exact_resource_revision() {
        let run = AnalysisRun::new(
            AnalysisRunId::new(),
            UtteranceRevisionId::new(),
            "vibrato".into(),
            "sha256:abc".into(),
            "config-v1".into(),
            Timestamp::now(),
        )
        .unwrap();
        assert_eq!(run.resource_revision(), "sha256:abc");
    }
}
