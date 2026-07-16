use serde::Serialize;

use crate::{CardId, DomainError, ReviewLogId, ReviewStateId, Timestamp};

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

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ReviewState {
    id: ReviewStateId,
    card_id: CardId,
    due_at: Timestamp,
    stability: f64,
    difficulty: f64,
    elapsed_days: i64,
    scheduled_days: i64,
    review_count: u32,
    lapse_count: u32,
    updated_at: Timestamp,
}

impl ReviewState {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: ReviewStateId,
        card_id: CardId,
        due_at: Timestamp,
        stability: f64,
        difficulty: f64,
        elapsed_days: i64,
        scheduled_days: i64,
        review_count: u32,
        lapse_count: u32,
        updated_at: Timestamp,
    ) -> Result<Self, DomainError> {
        for (field, value) in [("stability", stability), ("difficulty", difficulty)] {
            if !value.is_finite() || value < 0.0 {
                return Err(DomainError::NegativeValue { field });
            }
        }
        for (field, value) in [
            ("elapsed_days", elapsed_days),
            ("scheduled_days", scheduled_days),
        ] {
            if value < 0 {
                return Err(DomainError::NegativeValue { field });
            }
        }
        Ok(Self {
            id,
            card_id,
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
    pub const fn due_at(&self) -> Timestamp {
        self.due_at
    }
    pub const fn stability(&self) -> f64 {
        self.stability
    }
    pub const fn difficulty(&self) -> f64 {
        self.difficulty
    }
    pub const fn elapsed_days(&self) -> i64 {
        self.elapsed_days
    }
    pub const fn scheduled_days(&self) -> i64 {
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

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ReviewLog {
    id: ReviewLogId,
    card_id: CardId,
    rating: ReviewRating,
    reviewed_at: Timestamp,
    elapsed_days: i64,
    scheduled_days: i64,
    stability: f64,
    difficulty: f64,
}

impl ReviewLog {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: ReviewLogId,
        card_id: CardId,
        rating: ReviewRating,
        reviewed_at: Timestamp,
        elapsed_days: i64,
        scheduled_days: i64,
        stability: f64,
        difficulty: f64,
    ) -> Result<Self, DomainError> {
        for (field, value) in [
            ("elapsed_days", elapsed_days),
            ("scheduled_days", scheduled_days),
        ] {
            if value < 0 {
                return Err(DomainError::NegativeValue { field });
            }
        }
        for (field, value) in [("stability", stability), ("difficulty", difficulty)] {
            if !value.is_finite() || value < 0.0 {
                return Err(DomainError::NegativeValue { field });
            }
        }
        Ok(Self {
            id,
            card_id,
            rating,
            reviewed_at,
            elapsed_days,
            scheduled_days,
            stability,
            difficulty,
        })
    }
    pub const fn id(&self) -> ReviewLogId {
        self.id
    }
    pub const fn card_id(&self) -> CardId {
        self.card_id
    }
    pub const fn rating(&self) -> ReviewRating {
        self.rating
    }
    pub const fn reviewed_at(&self) -> Timestamp {
        self.reviewed_at
    }
    pub const fn elapsed_days(&self) -> i64 {
        self.elapsed_days
    }
    pub const fn scheduled_days(&self) -> i64 {
        self.scheduled_days
    }
    pub const fn stability(&self) -> f64 {
        self.stability
    }
    pub const fn difficulty(&self) -> f64 {
        self.difficulty
    }
}

#[cfg(test)]
mod tests {
    use super::ReviewState;
    use crate::{CardId, DomainError, ReviewStateId, Timestamp};

    #[test]
    fn review_state_rejects_negative_scheduling_values() {
        assert_eq!(
            ReviewState::new(
                ReviewStateId::new(),
                CardId::new(),
                Timestamp::now(),
                -0.1,
                1.0,
                0,
                0,
                0,
                0,
                Timestamp::now()
            ),
            Err(DomainError::NegativeValue { field: "stability" })
        );
    }
}
