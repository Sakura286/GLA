use serde::Serialize;

use crate::{
    CardId, DomainError, MAX_UTC_OFFSET_MINUTES, ReviewLogId, ReviewPromptId, ReviewStateId,
    SchedulerConfigId, Timestamp,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ReviewRating {
    Again,
    Hard,
    Good,
    Easy,
}

impl ReviewRating {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Again => "again",
            Self::Hard => "hard",
            Self::Good => "good",
            Self::Easy => "easy",
        }
    }
}

/// Daily quota bucket a review consumes, as stored on `review_logs`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ReviewQuotaClass {
    /// The accepted first review of a card.
    New,
    /// An accepted review of a card that had been reviewed before.
    DueReview,
}

impl ReviewQuotaClass {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::New => "new",
            Self::DueReview => "due_review",
        }
    }
}

fn validate_memory_value(value: f64, field: &'static str) -> Result<(), DomainError> {
    if !value.is_finite() || value < 0.0 {
        return Err(DomainError::NegativeValue { field });
    }
    Ok(())
}

/// Scheduling state of one card. A card without a memory state (stability and
/// difficulty both `None`) has never been reviewed and is due immediately.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ReviewState {
    id: ReviewStateId,
    card_id: CardId,
    scheduler_config_id: SchedulerConfigId,
    state_revision: u32,
    last_reviewed_at: Option<Timestamp>,
    due_at: Timestamp,
    stability: Option<f64>,
    difficulty: Option<f64>,
    elapsed_days: u32,
    scheduled_days: u32,
    review_count: u32,
    lapse_count: u32,
    updated_at: Timestamp,
}

impl ReviewState {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: ReviewStateId,
        card_id: CardId,
        scheduler_config_id: SchedulerConfigId,
        state_revision: u32,
        last_reviewed_at: Option<Timestamp>,
        due_at: Timestamp,
        stability: Option<f64>,
        difficulty: Option<f64>,
        elapsed_days: u32,
        scheduled_days: u32,
        review_count: u32,
        lapse_count: u32,
        updated_at: Timestamp,
    ) -> Result<Self, DomainError> {
        match (stability, difficulty) {
            (Some(_), None) => {
                return Err(DomainError::MissingMemoryStatePair {
                    field: "difficulty",
                });
            }
            (None, Some(_)) => {
                return Err(DomainError::MissingMemoryStatePair { field: "stability" });
            }
            (Some(stability), Some(difficulty)) => {
                validate_memory_value(stability, "stability")?;
                validate_memory_value(difficulty, "difficulty")?;
            }
            (None, None) => {}
        }
        Ok(Self {
            id,
            card_id,
            scheduler_config_id,
            state_revision,
            last_reviewed_at,
            due_at,
            stability,
            difficulty,
            elapsed_days,
            scheduled_days,
            review_count,
            lapse_count,
            updated_at,
        })
    }

    pub const fn id(&self) -> ReviewStateId {
        self.id
    }
    pub const fn card_id(&self) -> CardId {
        self.card_id
    }
    pub const fn scheduler_config_id(&self) -> SchedulerConfigId {
        self.scheduler_config_id
    }
    pub const fn state_revision(&self) -> u32 {
        self.state_revision
    }
    pub const fn last_reviewed_at(&self) -> Option<Timestamp> {
        self.last_reviewed_at
    }
    pub const fn due_at(&self) -> Timestamp {
        self.due_at
    }
    pub const fn stability(&self) -> Option<f64> {
        self.stability
    }
    pub const fn difficulty(&self) -> Option<f64> {
        self.difficulty
    }
    pub const fn elapsed_days(&self) -> u32 {
        self.elapsed_days
    }
    pub const fn scheduled_days(&self) -> u32 {
        self.scheduled_days
    }
    pub const fn review_count(&self) -> u32 {
        self.review_count
    }
    pub const fn lapse_count(&self) -> u32 {
        self.lapse_count
    }
    pub const fn updated_at(&self) -> Timestamp {
        self.updated_at
    }
}

/// Immutable record of one accepted review, written together with the state
/// transition it caused. `study_day` and `utc_offset_minutes` freeze the local
/// day used for quota accounting so later timezone changes cannot reclassify
/// the review.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ReviewLog {
    id: ReviewLogId,
    prompt_id: ReviewPromptId,
    card_id: CardId,
    rating: ReviewRating,
    scheduler_config_id: SchedulerConfigId,
    parameters_hash: String,
    state_revision_before: u32,
    state_revision_after: u32,
    due_at_before: Timestamp,
    due_at_after: Timestamp,
    reviewed_at: Timestamp,
    study_day: String,
    utc_offset_minutes: i32,
    elapsed_days: u32,
    scheduled_days: u32,
    stability: f64,
    difficulty: f64,
    quota_class: ReviewQuotaClass,
}

impl ReviewLog {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: ReviewLogId,
        prompt_id: ReviewPromptId,
        card_id: CardId,
        rating: ReviewRating,
        scheduler_config_id: SchedulerConfigId,
        parameters_hash: String,
        state_revision_before: u32,
        state_revision_after: u32,
        due_at_before: Timestamp,
        due_at_after: Timestamp,
        reviewed_at: Timestamp,
        study_day: String,
        utc_offset_minutes: i32,
        elapsed_days: u32,
        scheduled_days: u32,
        stability: f64,
        difficulty: f64,
        quota_class: ReviewQuotaClass,
    ) -> Result<Self, DomainError> {
        if parameters_hash.is_empty() {
            return Err(DomainError::EmptyField {
                field: "parameters_hash",
            });
        }
        if state_revision_before.checked_add(1) != Some(state_revision_after) {
            return Err(DomainError::ValueOutOfRange {
                field: "state_revision_after",
            });
        }
        if study_day.len() != 10 {
            return Err(DomainError::ValueOutOfRange { field: "study_day" });
        }
        if !(-MAX_UTC_OFFSET_MINUTES..=MAX_UTC_OFFSET_MINUTES).contains(&utc_offset_minutes) {
            return Err(DomainError::ValueOutOfRange {
                field: "utc_offset_minutes",
            });
        }
        validate_memory_value(stability, "stability")?;
        validate_memory_value(difficulty, "difficulty")?;
        Ok(Self {
            id,
            prompt_id,
            card_id,
            rating,
            scheduler_config_id,
            parameters_hash,
            state_revision_before,
            state_revision_after,
            due_at_before,
            due_at_after,
            reviewed_at,
            study_day,
            utc_offset_minutes,
            elapsed_days,
            scheduled_days,
            stability,
            difficulty,
            quota_class,
        })
    }

    pub const fn id(&self) -> ReviewLogId {
        self.id
    }
    pub const fn prompt_id(&self) -> ReviewPromptId {
        self.prompt_id
    }
    pub const fn card_id(&self) -> CardId {
        self.card_id
    }
    pub const fn rating(&self) -> ReviewRating {
        self.rating
    }
    pub const fn scheduler_config_id(&self) -> SchedulerConfigId {
        self.scheduler_config_id
    }
    pub fn parameters_hash(&self) -> &str {
        &self.parameters_hash
    }
    pub const fn state_revision_before(&self) -> u32 {
        self.state_revision_before
    }
    pub const fn state_revision_after(&self) -> u32 {
        self.state_revision_after
    }
    pub const fn due_at_before(&self) -> Timestamp {
        self.due_at_before
    }
    pub const fn due_at_after(&self) -> Timestamp {
        self.due_at_after
    }
    pub const fn reviewed_at(&self) -> Timestamp {
        self.reviewed_at
    }
    pub fn study_day(&self) -> &str {
        &self.study_day
    }
    pub const fn utc_offset_minutes(&self) -> i32 {
        self.utc_offset_minutes
    }
    pub const fn elapsed_days(&self) -> u32 {
        self.elapsed_days
    }
    pub const fn scheduled_days(&self) -> u32 {
        self.scheduled_days
    }
    pub const fn stability(&self) -> f64 {
        self.stability
    }
    pub const fn difficulty(&self) -> f64 {
        self.difficulty
    }
    pub const fn quota_class(&self) -> ReviewQuotaClass {
        self.quota_class
    }
}

#[cfg(test)]
mod tests {
    use super::{ReviewLog, ReviewQuotaClass, ReviewRating, ReviewState};
    use crate::{
        CardId, DomainError, ReviewLogId, ReviewPromptId, ReviewStateId, SchedulerConfigId,
        Timestamp,
    };

    fn state(memory: (Option<f64>, Option<f64>)) -> Result<ReviewState, DomainError> {
        ReviewState::new(
            ReviewStateId::new(),
            CardId::new(),
            SchedulerConfigId::new(),
            0,
            None,
            Timestamp::now(),
            memory.0,
            memory.1,
            0,
            0,
            0,
            0,
            Timestamp::now(),
        )
    }

    #[test]
    fn review_state_requires_memory_pair_to_be_present_together() {
        assert_eq!(
            state((Some(1.0), None)),
            Err(DomainError::MissingMemoryStatePair {
                field: "difficulty"
            })
        );
        assert_eq!(
            state((None, Some(1.0))),
            Err(DomainError::MissingMemoryStatePair { field: "stability" })
        );
        assert!(state((None, None)).is_ok());
        assert!(state((Some(1.0), Some(2.0))).is_ok());
        assert_eq!(
            state((Some(-1.0), Some(2.0))),
            Err(DomainError::NegativeValue { field: "stability" })
        );
        assert_eq!(
            state((Some(f64::NAN), Some(2.0))),
            Err(DomainError::NegativeValue { field: "stability" })
        );
    }

    fn log(
        parameters_hash: &str,
        revision_before: u32,
        revision_after: u32,
        study_day: &str,
        utc_offset_minutes: i32,
    ) -> Result<ReviewLog, DomainError> {
        ReviewLog::new(
            ReviewLogId::new(),
            ReviewPromptId::new(),
            CardId::new(),
            ReviewRating::Good,
            SchedulerConfigId::new(),
            parameters_hash.to_owned(),
            revision_before,
            revision_after,
            Timestamp::now(),
            Timestamp::now(),
            Timestamp::now(),
            study_day.to_owned(),
            utc_offset_minutes,
            0,
            1,
            1.0,
            2.0,
            ReviewQuotaClass::New,
        )
    }

    #[test]
    fn review_log_enforces_the_phase6_identity_invariants() {
        assert!(log("hash", 0, 1, "2026-07-17", 480).is_ok());
        assert_eq!(
            log("", 0, 1, "2026-07-17", 480),
            Err(DomainError::EmptyField {
                field: "parameters_hash"
            })
        );
        assert_eq!(
            log("hash", 0, 0, "2026-07-17", 480),
            Err(DomainError::ValueOutOfRange {
                field: "state_revision_after"
            })
        );
        assert_eq!(
            log("hash", 0, 2, "2026-07-17", 480),
            Err(DomainError::ValueOutOfRange {
                field: "state_revision_after"
            })
        );
        assert_eq!(
            log("hash", 0, 1, "2026-7-17", 480),
            Err(DomainError::ValueOutOfRange { field: "study_day" })
        );
        assert_eq!(
            log("hash", 0, 1, "2026-07-17", 841),
            Err(DomainError::ValueOutOfRange {
                field: "utc_offset_minutes"
            })
        );
    }

    #[test]
    fn review_quota_class_has_stable_storage_strings() {
        assert_eq!(ReviewQuotaClass::New.as_str(), "new");
        assert_eq!(ReviewQuotaClass::DueReview.as_str(), "due_review");
    }
}
