use serde::Serialize;

use crate::{CaptureSessionId, DomainError, Timestamp, UtteranceId, UtteranceRevisionId};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Utterance {
    id: UtteranceId,
    capture_session_id: CaptureSessionId,
    original_text: String,
    speaker: Option<String>,
    captured_at: Timestamp,
}

impl Utterance {
    pub fn new(
        id: UtteranceId,
        capture_session_id: CaptureSessionId,
        original_text: String,
        speaker: Option<String>,
        captured_at: Timestamp,
    ) -> Result<Self, DomainError> {
        if original_text.is_empty() {
            return Err(DomainError::EmptyField {
                field: "original_text",
            });
        }
        Ok(Self {
            id,
            capture_session_id,
            original_text,
            speaker,
            captured_at,
        })
    }

    pub const fn id(&self) -> UtteranceId {
        self.id
    }
    pub const fn capture_session_id(&self) -> CaptureSessionId {
        self.capture_session_id
    }
    pub fn original_text(&self) -> &str {
        &self.original_text
    }
    pub fn speaker(&self) -> Option<&str> {
        self.speaker.as_deref()
    }
    pub const fn captured_at(&self) -> Timestamp {
        self.captured_at
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UtteranceRevision {
    id: UtteranceRevisionId,
    utterance_id: UtteranceId,
    revision_number: u32,
    corrected_text: String,
    reason: String,
    created_at: Timestamp,
}

impl UtteranceRevision {
    pub fn initial(
        id: UtteranceRevisionId,
        utterance_id: UtteranceId,
        original_text: String,
        created_at: Timestamp,
    ) -> Result<Self, DomainError> {
        Self::new(
            id,
            utterance_id,
            0,
            original_text,
            "initial_ocr".into(),
            created_at,
        )
    }

    pub fn new(
        id: UtteranceRevisionId,
        utterance_id: UtteranceId,
        revision_number: u32,
        corrected_text: String,
        reason: String,
        created_at: Timestamp,
    ) -> Result<Self, DomainError> {
        if corrected_text.is_empty() {
            return Err(DomainError::EmptyField {
                field: "corrected_text",
            });
        }
        if reason.is_empty() {
            return Err(DomainError::EmptyField { field: "reason" });
        }
        Ok(Self {
            id,
            utterance_id,
            revision_number,
            corrected_text,
            reason,
            created_at,
        })
    }

    pub const fn id(&self) -> UtteranceRevisionId {
        self.id
    }
    pub const fn utterance_id(&self) -> UtteranceId {
        self.utterance_id
    }
    pub const fn revision_number(&self) -> u32 {
        self.revision_number
    }
    pub fn corrected_text(&self) -> &str {
        &self.corrected_text
    }
    pub fn reason(&self) -> &str {
        &self.reason
    }
    pub const fn created_at(&self) -> Timestamp {
        self.created_at
    }
}

#[cfg(test)]
mod tests {
    use super::UtteranceRevision;
    use crate::{Timestamp, UtteranceId, UtteranceRevisionId};

    #[test]
    fn initial_revision_is_number_zero_and_preserves_ocr_text() {
        let revision = UtteranceRevision::initial(
            UtteranceRevisionId::new(),
            UtteranceId::new(),
            "原文".into(),
            Timestamp::now(),
        )
        .unwrap();

        assert_eq!(revision.revision_number(), 0);
        assert_eq!(revision.corrected_text(), "原文");
        assert_eq!(revision.reason(), "initial_ocr");
    }
}
