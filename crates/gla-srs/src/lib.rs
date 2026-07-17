use fsrs::{FSRS, MemoryState as UpstreamMemoryState};
use thiserror::Error;

pub const WRAPPER_POLICY_VERSION: &str = "gla-fsrs-wrapper-v1";
pub const UPSTREAM_VERSION: &str = "6.6.1";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rating {
    Again,
    Hard,
    Good,
    Easy,
}

impl Rating {
    pub const fn upstream_value(self) -> u8 {
        match self {
            Self::Again => 1,
            Self::Hard => 2,
            Self::Good => 3,
            Self::Easy => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MemoryState {
    pub stability: f64,
    pub difficulty: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScheduledState {
    pub memory: MemoryState,
    pub raw_interval_days: f64,
    pub scheduled_days: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RatingOutcomes {
    pub again: ScheduledState,
    pub hard: ScheduledState,
    pub good: ScheduledState,
    pub easy: ScheduledState,
}

impl RatingOutcomes {
    pub const fn for_rating(self, rating: Rating) -> ScheduledState {
        match rating {
            Rating::Again => self.again,
            Rating::Hard => self.hard,
            Rating::Good => self.good,
            Rating::Easy => self.easy,
        }
    }
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum SchedulerError {
    #[error("desired retention must be finite and between zero and one")]
    InvalidRetention,
    #[error("maximum interval must be at least one day")]
    InvalidMaximumInterval,
    #[error("memory state must be finite and non-negative")]
    InvalidMemoryState,
    #[error("FSRS scheduling failed")]
    Upstream,
}

pub struct Scheduler {
    fsrs: FSRS,
    desired_retention: f32,
    maximum_interval_days: u32,
}

impl Scheduler {
    pub fn new(desired_retention: f64, maximum_interval_days: u32) -> Result<Self, SchedulerError> {
        if !desired_retention.is_finite() || !(0.0..1.0).contains(&desired_retention) {
            return Err(SchedulerError::InvalidRetention);
        }
        if maximum_interval_days == 0 {
            return Err(SchedulerError::InvalidMaximumInterval);
        }
        Ok(Self {
            fsrs: FSRS::new(&[]).map_err(|_| SchedulerError::Upstream)?,
            desired_retention: desired_retention as f32,
            maximum_interval_days,
        })
    }

    pub fn schedule(
        &self,
        memory: Option<MemoryState>,
        elapsed_days: u32,
    ) -> Result<RatingOutcomes, SchedulerError> {
        let state = memory
            .map(|state| {
                if !state.stability.is_finite()
                    || !state.difficulty.is_finite()
                    || state.stability < 0.0
                    || state.difficulty < 0.0
                {
                    return Err(SchedulerError::InvalidMemoryState);
                }
                Ok(UpstreamMemoryState {
                    stability: state.stability as f32,
                    difficulty: state.difficulty as f32,
                })
            })
            .transpose()?;
        let outcomes = self
            .fsrs
            .next_states(state, self.desired_retention, elapsed_days)
            .map_err(|_| SchedulerError::Upstream)?;
        Ok(RatingOutcomes {
            again: self.convert(outcomes.again),
            hard: self.convert(outcomes.hard),
            good: self.convert(outcomes.good),
            easy: self.convert(outcomes.easy),
        })
    }

    fn convert(&self, state: fsrs::ItemState) -> ScheduledState {
        let raw_interval_days = f64::from(state.interval);
        let rounded = raw_interval_days
            .round()
            .max(1.0)
            .min(f64::from(self.maximum_interval_days));
        ScheduledState {
            memory: MemoryState {
                stability: f64::from(state.memory.stability),
                difficulty: f64::from(state.memory.difficulty),
            },
            raw_interval_days,
            scheduled_days: rounded as u32,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{MemoryState, Rating, Scheduler, SchedulerError};

    #[test]
    fn maps_all_four_ratings_and_matches_the_pinned_new_card_vector() {
        let scheduler = Scheduler::new(0.9, 36_500).unwrap();
        let outcomes = scheduler.schedule(None, 0).unwrap();
        assert_eq!(Rating::Again.upstream_value(), 1);
        assert_eq!(Rating::Hard.upstream_value(), 2);
        assert_eq!(Rating::Good.upstream_value(), 3);
        assert_eq!(Rating::Easy.upstream_value(), 4);
        assert!((outcomes.again.raw_interval_days - 0.211_999_997).abs() < 0.000_01);
        assert!((outcomes.hard.raw_interval_days - 1.293_099_999).abs() < 0.000_01);
        assert!((outcomes.good.raw_interval_days - 2.306_499_958).abs() < 0.000_01);
        assert!((outcomes.easy.raw_interval_days - 8.295_599_937).abs() < 0.000_01);
        assert!((outcomes.good.memory.stability - 2.306_499_958).abs() < 0.000_01);
        assert!((outcomes.again.memory.difficulty - 6.413_300_037).abs() < 0.000_01);
        assert!((outcomes.easy.memory.difficulty - 1.0).abs() < 0.000_01);
        assert_eq!(outcomes.again.scheduled_days, 1);
        assert_eq!(outcomes.good.scheduled_days, 2);
        assert_eq!(outcomes.easy.scheduled_days, 8);
    }

    #[test]
    fn rejects_invalid_memory_and_clamps_the_rounded_interval() {
        let scheduler = Scheduler::new(0.95, 10).unwrap();
        assert_eq!(
            scheduler.schedule(
                Some(MemoryState {
                    stability: -1.0,
                    difficulty: 2.0
                }),
                0
            ),
            Err(SchedulerError::InvalidMemoryState)
        );
        let outcomes = scheduler
            .schedule(
                Some(MemoryState {
                    stability: 12.5,
                    difficulty: 6.25,
                }),
                37,
            )
            .unwrap();
        assert_eq!(outcomes.easy.scheduled_days, 10);
    }
}
