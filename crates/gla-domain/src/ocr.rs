use serde::Serialize;

use crate::{DomainError, OcrRunId, Timestamp, UtteranceId};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OcrRun {
    id: OcrRunId,
    utterance_id: UtteranceId,
    generation_id: u64,
    engine_name: String,
    model_version: String,
    confidence: Option<f64>,
    elapsed_ms: u64,
    created_at: Timestamp,
}

impl OcrRun {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: OcrRunId,
        utterance_id: UtteranceId,
        generation_id: u64,
        engine_name: String,
        model_version: String,
        confidence: Option<f64>,
        elapsed_ms: u64,
        created_at: Timestamp,
    ) -> Result<Self, DomainError> {
        if generation_id == 0 {
            return Err(DomainError::NonPositiveValue {
                field: "generation_id",
            });
        }
        if engine_name.is_empty() {
            return Err(DomainError::EmptyField {
                field: "engine_name",
            });
        }
        if model_version.is_empty() {
            return Err(DomainError::EmptyField {
                field: "model_version",
            });
        }
        if confidence.is_some_and(|value| !value.is_finite() || !(0.0..=1.0).contains(&value)) {
            return Err(DomainError::InvalidConfidence);
        }
        Ok(Self {
            id,
            utterance_id,
            generation_id,
            engine_name,
            model_version,
            confidence,
            elapsed_ms,
            created_at,
        })
    }

    pub const fn id(&self) -> OcrRunId {
        self.id
    }

    pub const fn utterance_id(&self) -> UtteranceId {
        self.utterance_id
    }

    pub const fn generation_id(&self) -> u64 {
        self.generation_id
    }

    pub fn engine_name(&self) -> &str {
        &self.engine_name
    }

    pub fn model_version(&self) -> &str {
        &self.model_version
    }

    pub const fn confidence(&self) -> Option<f64> {
        self.confidence
    }

    pub const fn elapsed_ms(&self) -> u64 {
        self.elapsed_ms
    }

    pub const fn created_at(&self) -> Timestamp {
        self.created_at
    }
}

#[cfg(test)]
mod tests {
    use crate::{OcrRunId, Timestamp, UtteranceId};

    use super::OcrRun;

    #[test]
    fn ocr_run_rejects_zero_generation_and_invalid_confidence() {
        let invalid_generation = OcrRun::new(
            OcrRunId::new(),
            UtteranceId::new(),
            0,
            "meikiocr-rust".into(),
            "v0".into(),
            Some(0.8),
            20,
            Timestamp::now(),
        );
        let invalid_confidence = OcrRun::new(
            OcrRunId::new(),
            UtteranceId::new(),
            1,
            "meikiocr-rust".into(),
            "v0".into(),
            Some(f64::NAN),
            20,
            Timestamp::now(),
        );

        assert!(invalid_generation.is_err());
        assert!(invalid_confidence.is_err());
    }
}
