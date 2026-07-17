use std::path::{Path, PathBuf};

use gla_domain::{ReviewQuotaClass, SchedulerConfig, SchedulerConfigId, Timestamp, study_day_for};
use gla_storage_sqlite::{
    ReviewQueueEntry, SqliteReviewQueueRepository, SqliteReviewRepository,
    SqliteReviewSettingsRepository, StorageError, open_connection,
};
use thiserror::Error;

/// Injected UTC instant plus the device's UTC offset at that moment. All
/// session study-day math derives from this value, never from the system
/// clock, so tests control midnight and timezone boundaries exactly.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StudyClock {
    now: Timestamp,
    utc_offset_minutes: i32,
}

impl StudyClock {
    pub fn new(now: Timestamp, utc_offset_minutes: i32) -> Result<Self, ReviewError> {
        study_day_for(now, utc_offset_minutes)?;
        Ok(Self {
            now,
            utc_offset_minutes,
        })
    }

    pub const fn now(self) -> Timestamp {
        self.now
    }

    pub const fn utc_offset_minutes(self) -> i32 {
        self.utc_offset_minutes
    }

    pub fn study_day(self) -> String {
        study_day_for(self.now, self.utc_offset_minutes)
            .expect("StudyClock::new validated the offset range")
    }
}

#[derive(Debug, Error)]
pub enum ReviewError {
    #[error("cannot access review storage: {0}")]
    Storage(#[from] StorageError),
    #[error("review data is invalid: {0}")]
    Domain(#[from] gla_domain::DomainError),
    #[error("cannot schedule the review: {0}")]
    Scheduler(#[from] gla_srs::SchedulerError),
    #[error("the active scheduler configuration is not supported by this build")]
    UnsupportedSchedulerConfig,
    #[error("the card is not part of this review session")]
    CardNotInSession,
    #[error("the answer must be revealed before rating")]
    PromptNotRevealed,
    #[error("the review session crossed local midnight; rebuild it under the new study day")]
    SessionExpired,
    #[error("the card state changed since the prompt was created")]
    StateConflict,
}

/// A frozen review queue for one local study day: due reviews first, then new
/// cards, each truncated to the remaining daily quota. Crossing local midnight
/// invalidates the session; build a new one under the new day.
pub struct ReviewSession {
    database_path: PathBuf,
    config: SchedulerConfig,
    scheduler: gla_srs::Scheduler,
    study_day: String,
    utc_offset_minutes: i32,
    entries: Vec<ReviewQueueEntry>,
}

impl ReviewSession {
    pub fn build(database_path: &Path, clock: &StudyClock) -> Result<Self, ReviewError> {
        let mut connection = open_connection(database_path)?;
        let default_scheduler = gla_srs::Scheduler::new(
            gla_srs::DEFAULT_DESIRED_RETENTION,
            gla_srs::DEFAULT_MAXIMUM_INTERVAL_DAYS,
        )?;
        let desired = SchedulerConfig::new(
            SchedulerConfigId::new(),
            gla_srs::ALGORITHM.to_owned(),
            gla_srs::WRAPPER_POLICY_VERSION.to_owned(),
            gla_srs::UPSTREAM_VERSION.to_owned(),
            default_scheduler.parameters_json(),
            default_scheduler.parameters_hash(),
            gla_srs::DEFAULT_DESIRED_RETENTION,
            gla_srs::DEFAULT_MAXIMUM_INTERVAL_DAYS,
            clock.now(),
        )?;
        let (settings, config) = SqliteReviewSettingsRepository::ensure_active_config(
            &mut connection,
            &desired,
            clock.now(),
        )?;
        if config.algorithm() != gla_srs::ALGORITHM
            || config.wrapper_policy_version() != gla_srs::WRAPPER_POLICY_VERSION
            || config.upstream_crate_version() != gla_srs::UPSTREAM_VERSION
        {
            return Err(ReviewError::UnsupportedSchedulerConfig);
        }
        let scheduler =
            gla_srs::Scheduler::new(config.desired_retention(), config.maximum_interval_days())?;
        if scheduler.parameters_hash() != config.parameters_hash() {
            return Err(ReviewError::UnsupportedSchedulerConfig);
        }
        let study_day = clock.study_day();
        let usage = SqliteReviewRepository::quota_usage(&connection, &study_day)?;
        let remaining_due = settings.review_limit().saturating_sub(usage.due_review);
        let remaining_new = settings.new_limit().saturating_sub(usage.new);
        let mut entries =
            SqliteReviewQueueRepository::list_due(&connection, clock.now(), remaining_due)?;
        entries.extend(SqliteReviewQueueRepository::list_new(
            &connection,
            remaining_new,
        )?);
        Ok(Self {
            database_path: database_path.to_owned(),
            config,
            scheduler,
            study_day,
            utc_offset_minutes: clock.utc_offset_minutes(),
            entries,
        })
    }

    pub fn study_day(&self) -> &str {
        &self.study_day
    }

    pub const fn utc_offset_minutes(&self) -> i32 {
        self.utc_offset_minutes
    }

    pub fn entries(&self) -> &[ReviewQueueEntry] {
        &self.entries
    }

    /// True when the session can still accept answers under this clock.
    fn is_fresh(&self, clock: &StudyClock) -> bool {
        clock.study_day() == self.study_day
    }
}

/// An opaque, single-use review prompt. The four rating outcomes are computed
/// once at creation and retained, so the intervals displayed on the buttons
/// are exactly the values a submission applies.
pub struct ReviewPrompt {
    prompt_id: gla_domain::ReviewPromptId,
    card_id: gla_domain::CardId,
    study_day: String,
    state_revision: u32,
    elapsed_days: u32,
    quota_class: ReviewQuotaClass,
    outcomes: gla_srs::RatingOutcomes,
    revealed: bool,
}

impl ReviewPrompt {
    pub const fn card_id(&self) -> gla_domain::CardId {
        self.card_id
    }

    pub const fn revealed(&self) -> bool {
        self.revealed
    }

    /// Marks the answer as revealed. Rating is rejected before this.
    pub fn reveal(&mut self) {
        self.revealed = true;
    }

    /// The whole-day interval a rating would schedule, as shown on its button.
    pub fn interval_days(&self, rating: gla_domain::ReviewRating) -> u32 {
        self.outcomes.for_rating(srs_rating(rating)).scheduled_days
    }
}

fn srs_rating(rating: gla_domain::ReviewRating) -> gla_srs::Rating {
    match rating {
        gla_domain::ReviewRating::Again => gla_srs::Rating::Again,
        gla_domain::ReviewRating::Hard => gla_srs::Rating::Hard,
        gla_domain::ReviewRating::Good => gla_srs::Rating::Good,
        gla_domain::ReviewRating::Easy => gla_srs::Rating::Easy,
    }
}

impl ReviewSession {
    /// Creates a prompt for a card in the frozen queue, capturing its current
    /// scheduling state and the four rating outcomes in one computation.
    pub fn prompt(
        &self,
        card_id: gla_domain::CardId,
        clock: &StudyClock,
    ) -> Result<ReviewPrompt, ReviewError> {
        if !self.is_fresh(clock) {
            return Err(ReviewError::SessionExpired);
        }
        if !self.entries.iter().any(|entry| entry.card_id == card_id) {
            return Err(ReviewError::CardNotInSession);
        }
        let connection = open_connection(&self.database_path)?;
        let state =
            gla_storage_sqlite::SqliteReviewStateRepository::get_for_card(&connection, card_id)?
                .ok_or(ReviewError::StateConflict)?;
        let elapsed_days = state.last_reviewed_at().map_or(0, |last_reviewed_at| {
            gla_srs::completed_elapsed_days(
                last_reviewed_at.as_datetime().timestamp_millis(),
                clock.now().as_datetime().timestamp_millis(),
            )
        });
        let memory = state
            .stability()
            .zip(state.difficulty())
            .map(|(stability, difficulty)| gla_srs::MemoryState {
                stability,
                difficulty,
            });
        let outcomes = self.scheduler.schedule(memory, elapsed_days)?;
        Ok(ReviewPrompt {
            prompt_id: gla_domain::ReviewPromptId::new(),
            card_id,
            study_day: self.study_day.clone(),
            state_revision: state.state_revision(),
            elapsed_days,
            quota_class: if state.review_count() == 0 {
                ReviewQuotaClass::New
            } else {
                ReviewQuotaClass::DueReview
            },
            outcomes,
            revealed: false,
        })
    }
}

pub use gla_storage_sqlite::AppliedReview;

impl ReviewSession {
    /// Accepts a rating for a revealed prompt. The log and the state
    /// transition commit atomically; the accepted `next_due_at` is the
    /// authority, not a client-side estimate.
    pub fn submit(
        &mut self,
        prompt: &ReviewPrompt,
        rating: gla_domain::ReviewRating,
        clock: &StudyClock,
    ) -> Result<AppliedReview, ReviewError> {
        if !self.is_fresh(clock) || prompt.study_day != self.study_day {
            return Err(ReviewError::SessionExpired);
        }
        if !prompt.revealed() {
            return Err(ReviewError::PromptNotRevealed);
        }
        let scheduled = prompt.outcomes.for_rating(srs_rating(rating));
        let mut connection = open_connection(&self.database_path)?;
        let apply = gla_storage_sqlite::ReviewApply {
            prompt_id: prompt.prompt_id,
            card_id: prompt.card_id,
            rating,
            scheduler_config_id: self.config.id(),
            parameters_hash: self.config.parameters_hash().to_owned(),
            expected_state_revision: prompt.state_revision,
            stability_after: scheduled.memory.stability,
            difficulty_after: scheduled.memory.difficulty,
            elapsed_days: prompt.elapsed_days,
            scheduled_days: scheduled.scheduled_days,
            reviewed_at: clock.now(),
            next_due_at: clock.now().plus_days(scheduled.scheduled_days),
            study_day: self.study_day.clone(),
            utc_offset_minutes: self.utc_offset_minutes,
            quota_class: prompt.quota_class,
        };
        let applied = gla_storage_sqlite::SqliteReviewRepository::apply(&mut connection, &apply)
            .map_err(|error| match error {
                gla_storage_sqlite::ReviewApplyError::Storage(storage) => {
                    ReviewError::Storage(storage)
                }
                gla_storage_sqlite::ReviewApplyError::StateMissing
                | gla_storage_sqlite::ReviewApplyError::RevisionConflict
                | gla_storage_sqlite::ReviewApplyError::PromptConflict => {
                    ReviewError::StateConflict
                }
            })?;
        if !applied.idempotent_replay {
            self.entries.retain(|entry| entry.card_id != prompt.card_id);
        }
        Ok(applied)
    }
}
