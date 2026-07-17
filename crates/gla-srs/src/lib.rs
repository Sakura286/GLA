use fsrs::{FSRS, MemoryState as UpstreamMemoryState};
use sha2::{Digest, Sha256};
use thiserror::Error;

pub const WRAPPER_POLICY_VERSION: &str = "gla-fsrs-wrapper-v1";
pub const UPSTREAM_VERSION: &str = "6.6.1";

/// Algorithm identity recorded for new scheduler configurations.
pub const ALGORITHM: &str = "fsrs-6";
/// Default desired retention from the wrapper policy.
pub const DEFAULT_DESIRED_RETENTION: f64 = 0.9;
/// Default maximum interval from the wrapper policy.
pub const DEFAULT_MAXIMUM_INTERVAL_DAYS: u32 = 36_500;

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
    desired_retention: f64,
    maximum_interval_days: u32,
}

impl Scheduler {
    pub fn new(desired_retention: f64, maximum_interval_days: u32) -> Result<Self, SchedulerError> {
        if !desired_retention.is_finite() || desired_retention <= 0.0 || desired_retention >= 1.0 {
            return Err(SchedulerError::InvalidRetention);
        }
        if maximum_interval_days == 0 {
            return Err(SchedulerError::InvalidMaximumInterval);
        }
        Ok(Self {
            fsrs: FSRS::new(&[]).map_err(|_| SchedulerError::Upstream)?,
            desired_retention,
            maximum_interval_days,
        })
    }

    /// Canonical JSON identifying the exact scheduling configuration. The
    /// empty `parameters` array records that the pinned upstream default
    /// weights are used; their identity comes from the pinned upstream crate
    /// version. Any behavior-affecting change must change this string.
    pub fn parameters_json(&self) -> String {
        format!(
            concat!(
                "{{\"algorithm\":\"{}\",",
                "\"upstream_crate_version\":\"{}\",",
                "\"wrapper_policy_version\":\"{}\",",
                "\"parameters\":[],",
                "\"desired_retention\":{},",
                "\"maximum_interval_days\":{},",
                "\"rounding\":\"nearest whole day\",",
                "\"minimum_interval_days\":1,",
                "\"fuzzing\":false}}"
            ),
            ALGORITHM,
            UPSTREAM_VERSION,
            WRAPPER_POLICY_VERSION,
            self.desired_retention,
            self.maximum_interval_days,
        )
    }

    /// Lowercase hex SHA-256 of [`Self::parameters_json`].
    pub fn parameters_hash(&self) -> String {
        Sha256::digest(self.parameters_json().as_bytes())
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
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
            .next_states(state, self.desired_retention as f32, elapsed_days)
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

const MILLIS_PER_DAY: i64 = 86_400_000;

/// Counts the completed 24-hour periods between the accepted prior review and
/// the evaluation instant, both in Unix milliseconds. Clock skew (evaluation
/// before the review) yields zero and huge spans saturate at `u32::MAX`.
pub fn completed_elapsed_days(previous_reviewed_at_ms: i64, evaluated_at_ms: i64) -> u32 {
    let elapsed_ms = evaluated_at_ms
        .saturating_sub(previous_reviewed_at_ms)
        .max(0);
    u32::try_from(elapsed_ms / MILLIS_PER_DAY).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::{
        ALGORITHM, DEFAULT_DESIRED_RETENTION, DEFAULT_MAXIMUM_INTERVAL_DAYS, MemoryState, Rating,
        Scheduler, SchedulerError, completed_elapsed_days,
    };
    use sha2::{Digest, Sha256};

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

    #[test]
    fn exposes_the_default_retention_interval_and_algorithm_identity() {
        assert_eq!(DEFAULT_DESIRED_RETENTION, 0.9);
        assert_eq!(DEFAULT_MAXIMUM_INTERVAL_DAYS, 36_500);
        assert_eq!(ALGORITHM, "fsrs-6");
    }

    #[test]
    fn parameters_json_is_canonical_and_the_hash_is_its_sha256() {
        let scheduler = Scheduler::new(0.9, 36_500).unwrap();
        let json = scheduler.parameters_json();
        assert_eq!(
            json,
            r#"{"algorithm":"fsrs-6","upstream_crate_version":"6.6.1","wrapper_policy_version":"gla-fsrs-wrapper-v1","parameters":[],"desired_retention":0.9,"maximum_interval_days":36500,"rounding":"nearest whole day","minimum_interval_days":1,"fuzzing":false}"#
        );
        let expected_hash: String = Sha256::digest(json.as_bytes())
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        assert_eq!(scheduler.parameters_hash(), expected_hash);
        assert_eq!(scheduler.parameters_hash().len(), 64);
        // The identity is immutable for identical configurations and changes
        // with any behavior-affecting setting.
        assert_eq!(
            Scheduler::new(0.9, 36_500).unwrap().parameters_hash(),
            scheduler.parameters_hash()
        );
        assert_ne!(
            Scheduler::new(0.95, 36_500).unwrap().parameters_hash(),
            scheduler.parameters_hash()
        );
        assert_ne!(
            Scheduler::new(0.9, 30).unwrap().parameters_hash(),
            scheduler.parameters_hash()
        );
    }

    #[test]
    fn completed_elapsed_days_counts_whole_utc_days_without_going_negative() {
        const DAY_MS: i64 = 86_400_000;
        assert_eq!(completed_elapsed_days(1_000, 1_000), 0);
        assert_eq!(completed_elapsed_days(1_000, 1_000 + DAY_MS - 1), 0);
        assert_eq!(completed_elapsed_days(1_000, 1_000 + DAY_MS), 1);
        assert_eq!(completed_elapsed_days(1_000, 1_000 + 2 * DAY_MS - 1), 1);
        assert_eq!(completed_elapsed_days(1_000, 1_000 + 2 * DAY_MS), 2);
        // Clock skew never yields a negative count.
        assert_eq!(completed_elapsed_days(2_000, 1_000), 0);
        // Huge spans saturate instead of overflowing.
        assert_eq!(completed_elapsed_days(0, i64::MAX), u32::MAX);
        assert_eq!(completed_elapsed_days(i64::MIN, i64::MAX), u32::MAX);
    }

    #[test]
    fn rejects_invalid_retention_and_maximum_interval() {
        for retention in [0.0, 1.0, -0.5, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(
                Scheduler::new(retention, 36_500).err(),
                Some(SchedulerError::InvalidRetention),
                "retention {retention}"
            );
        }
        assert_eq!(
            Scheduler::new(0.9, 0).err(),
            Some(SchedulerError::InvalidMaximumInterval)
        );
    }

    #[test]
    fn rejects_non_finite_or_negative_memory_state() {
        let scheduler = Scheduler::new(0.9, 36_500).unwrap();
        for (stability, difficulty) in [
            (f64::NAN, 1.0),
            (1.0, f64::NAN),
            (f64::INFINITY, 1.0),
            (1.0, f64::NEG_INFINITY),
            (-0.1, 1.0),
            (1.0, -0.1),
        ] {
            assert_eq!(
                scheduler
                    .schedule(
                        Some(MemoryState {
                            stability,
                            difficulty
                        }),
                        0
                    )
                    .err(),
                Some(SchedulerError::InvalidMemoryState),
                "stability {stability} difficulty {difficulty}"
            );
        }
    }

    #[test]
    fn repeated_scheduling_is_deterministic_with_fuzzing_disabled() {
        let scheduler = Scheduler::new(0.9, 36_500).unwrap();
        let memory = Some(MemoryState {
            stability: 12.5,
            difficulty: 6.25,
        });
        assert_eq!(
            scheduler.schedule(memory, 37).unwrap(),
            scheduler.schedule(memory, 37).unwrap()
        );
        assert_eq!(
            scheduler.schedule(None, 0).unwrap(),
            scheduler.schedule(None, 0).unwrap()
        );
    }

    #[test]
    fn extreme_inputs_stay_finite_and_clamped_without_panicking() {
        let scheduler = Scheduler::new(0.9, 36_500).unwrap();
        for (stability, elapsed_days) in [(1.0e30, 30), (3.4e38, 30), (12.5, u32::MAX)] {
            let outcomes = scheduler
                .schedule(
                    Some(MemoryState {
                        stability,
                        difficulty: 5.0,
                    }),
                    elapsed_days,
                )
                .unwrap();
            for scheduled in [outcomes.again, outcomes.hard, outcomes.good, outcomes.easy] {
                assert!(scheduled.raw_interval_days.is_finite());
                assert!(scheduled.memory.stability.is_finite());
                assert!(scheduled.memory.difficulty.is_finite());
                assert!((1..=36_500).contains(&scheduled.scheduled_days));
            }
        }
    }
}
