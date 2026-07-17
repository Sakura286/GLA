use gla_domain::{ReviewSettings, SchedulerConfig, SchedulerConfigId, Timestamp};
use rusqlite::{Connection, OptionalExtension, Transaction, params};

use crate::{
    StorageError,
    codec::{parse_timestamp, parse_uuid},
};

const CONFIG_COLUMNS: &str = "id,algorithm,wrapper_policy_version,upstream_crate_version,parameters_json,parameters_hash,desired_retention,maximum_interval_days,created_at";

type ConfigRow = (
    String,
    String,
    String,
    String,
    String,
    String,
    f64,
    i64,
    String,
);

fn config_from_row(row: ConfigRow) -> Result<SchedulerConfig, StorageError> {
    SchedulerConfig::new(
        SchedulerConfigId::from_uuid(parse_uuid(&row.0, "scheduler_configs.id")?),
        row.1,
        row.2,
        row.3,
        row.4,
        row.5,
        row.6,
        row.7
            .try_into()
            .map_err(|_| StorageError::NumericOutOfRange)?,
        parse_timestamp(&row.8, "scheduler_configs.created_at")?,
    )
    .map_err(Into::into)
}

fn read_config_row(row: &rusqlite::Row<'_>) -> Result<ConfigRow, rusqlite::Error> {
    Ok((
        row.get(0)?,
        row.get(1)?,
        row.get(2)?,
        row.get(3)?,
        row.get(4)?,
        row.get(5)?,
        row.get(6)?,
        row.get(7)?,
        row.get(8)?,
    ))
}

pub struct SqliteSchedulerConfigRepository;

impl SqliteSchedulerConfigRepository {
    /// Inserts the configuration or returns the existing row with the same
    /// scheduling identity. Configurations are immutable, so identical
    /// settings always reference one shared row.
    pub fn get_or_create(
        transaction: &Transaction<'_>,
        config: &SchedulerConfig,
    ) -> Result<SchedulerConfig, StorageError> {
        transaction.execute(
            "INSERT OR IGNORE INTO scheduler_configs(
                 id,algorithm,wrapper_policy_version,upstream_crate_version,
                 parameters_json,parameters_hash,desired_retention,
                 maximum_interval_days,created_at
             ) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)",
            params![
                config.id().to_string(),
                config.algorithm(),
                config.wrapper_policy_version(),
                config.upstream_crate_version(),
                config.parameters_json(),
                config.parameters_hash(),
                config.desired_retention(),
                i64::from(config.maximum_interval_days()),
                config.created_at().to_storage_string(),
            ],
        )?;
        transaction
            .query_row(
                "SELECT id FROM scheduler_configs
                 WHERE algorithm=?1 AND wrapper_policy_version=?2 AND parameters_hash=?3
                   AND desired_retention=?4 AND maximum_interval_days=?5",
                params![
                    config.algorithm(),
                    config.wrapper_policy_version(),
                    config.parameters_hash(),
                    config.desired_retention(),
                    i64::from(config.maximum_interval_days()),
                ],
                |row| row.get::<_, String>(0),
            )
            .optional()?
            .ok_or(StorageError::Conflict)
            .and_then(|id| {
                Self::get_by_id(
                    transaction,
                    SchedulerConfigId::from_uuid(parse_uuid(&id, "scheduler_configs.id")?),
                )?
                .ok_or(StorageError::Conflict)
            })
    }

    pub fn get_by_id(
        connection: &Connection,
        id: SchedulerConfigId,
    ) -> Result<Option<SchedulerConfig>, StorageError> {
        let sql = format!("SELECT {CONFIG_COLUMNS} FROM scheduler_configs WHERE id=?1");
        connection
            .query_row(&sql, [id.to_string()], read_config_row)
            .optional()?
            .map(config_from_row)
            .transpose()
    }
}

pub struct SqliteReviewSettingsRepository;

impl SqliteReviewSettingsRepository {
    /// Reads the singleton review-settings row created by migration v4.
    pub fn get(connection: &Connection) -> Result<ReviewSettings, StorageError> {
        connection
            .query_row(
                "SELECT new_limit,review_limit,active_scheduler_config_id,updated_at
                 FROM review_settings WHERE id=1",
                [],
                |row| {
                    Ok((
                        row.get::<_, i64>(0)?,
                        row.get::<_, i64>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?,
                    ))
                },
            )
            .optional()?
            .ok_or(StorageError::Conflict)
            .and_then(|row| {
                Ok(ReviewSettings::new(
                    row.0
                        .try_into()
                        .map_err(|_| StorageError::NumericOutOfRange)?,
                    row.1
                        .try_into()
                        .map_err(|_| StorageError::NumericOutOfRange)?,
                    SchedulerConfigId::from_uuid(parse_uuid(
                        &row.2,
                        "review_settings.active_scheduler_config_id",
                    )?),
                    parse_timestamp(&row.3, "review_settings.updated_at")?,
                )?)
            })
    }

    /// Validates and stores new daily limits, keeping the active scheduler
    /// configuration unchanged.
    pub fn update_limits(
        connection: &Connection,
        new_limit: u32,
        review_limit: u32,
        updated_at: Timestamp,
    ) -> Result<ReviewSettings, StorageError> {
        let current = Self::get(connection)?;
        let updated = ReviewSettings::new(
            new_limit,
            review_limit,
            current.active_scheduler_config_id(),
            updated_at,
        )?;
        connection.execute(
            "UPDATE review_settings SET new_limit=?1,review_limit=?2,updated_at=?3 WHERE id=1",
            params![
                i64::from(new_limit),
                i64::from(review_limit),
                updated_at.to_storage_string()
            ],
        )?;
        Ok(updated)
    }

    /// Points the settings at an existing scheduler configuration. History is
    /// preserved because configurations themselves are immutable.
    pub fn set_active_config(
        connection: &Connection,
        config_id: SchedulerConfigId,
        updated_at: Timestamp,
    ) -> Result<ReviewSettings, StorageError> {
        connection.execute(
            "UPDATE review_settings SET active_scheduler_config_id=?1,updated_at=?2 WHERE id=1",
            params![config_id.to_string(), updated_at.to_storage_string()],
        )?;
        Self::get(connection)
    }
}

pub struct SqliteReviewStateRepository;

impl SqliteReviewStateRepository {
    pub fn get_for_card(
        connection: &Connection,
        card_id: gla_domain::CardId,
    ) -> Result<Option<gla_domain::ReviewState>, StorageError> {
        connection
            .query_row(
                "SELECT id,scheduler_config_id,state_revision,last_reviewed_at,due_at,
                        stability,difficulty,elapsed_days,scheduled_days,
                        review_count,lapse_count,updated_at
                 FROM review_states WHERE card_id=?1",
                [card_id.to_string()],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, i64>(2)?,
                        row.get::<_, Option<String>>(3)?,
                        row.get::<_, String>(4)?,
                        row.get::<_, Option<f64>>(5)?,
                        row.get::<_, Option<f64>>(6)?,
                        row.get::<_, i64>(7)?,
                        row.get::<_, i64>(8)?,
                        row.get::<_, i64>(9)?,
                        row.get::<_, i64>(10)?,
                        row.get::<_, String>(11)?,
                    ))
                },
            )
            .optional()?
            .map(|row| {
                let last_reviewed_at = row
                    .3
                    .as_deref()
                    .map(|value| parse_timestamp(value, "review_states.last_reviewed_at"))
                    .transpose()?;
                Ok(gla_domain::ReviewState::new(
                    gla_domain::ReviewStateId::from_uuid(parse_uuid(&row.0, "review_states.id")?),
                    card_id,
                    SchedulerConfigId::from_uuid(parse_uuid(
                        &row.1,
                        "review_states.scheduler_config_id",
                    )?),
                    row.2
                        .try_into()
                        .map_err(|_| StorageError::NumericOutOfRange)?,
                    last_reviewed_at,
                    parse_timestamp(&row.4, "review_states.due_at")?,
                    row.5,
                    row.6,
                    row.7
                        .try_into()
                        .map_err(|_| StorageError::NumericOutOfRange)?,
                    row.8
                        .try_into()
                        .map_err(|_| StorageError::NumericOutOfRange)?,
                    row.9
                        .try_into()
                        .map_err(|_| StorageError::NumericOutOfRange)?,
                    row.10
                        .try_into()
                        .map_err(|_| StorageError::NumericOutOfRange)?,
                    parse_timestamp(&row.11, "review_states.updated_at")?,
                )?)
            })
            .transpose()
    }
}

/// One frozen queue position. Due reviews always precede new cards; the
/// service concatenates [`SqliteReviewQueueRepository::list_due`] and
/// [`SqliteReviewQueueRepository::list_new`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReviewQueueEntry {
    pub card_id: gla_domain::CardId,
    pub queue_class: gla_domain::ReviewQuotaClass,
}

pub struct SqliteReviewQueueRepository;

impl SqliteReviewQueueRepository {
    /// Active cards with at least one accepted review whose due instant has
    /// been reached, ordered by `due_at, card_id`.
    pub fn list_due(
        connection: &Connection,
        now: gla_domain::Timestamp,
        limit: u32,
    ) -> Result<Vec<ReviewQueueEntry>, StorageError> {
        Self::list(
            connection,
            "SELECT c.id FROM cards c
             JOIN review_states rs ON rs.card_id=c.id
             WHERE c.deleted_at IS NULL AND rs.review_count > 0 AND rs.due_at <= ?1
             ORDER BY rs.due_at, c.id
             LIMIT ?2",
            params![now.to_storage_string(), i64::from(limit)],
            gla_domain::ReviewQuotaClass::DueReview,
        )
    }

    /// Active cards never reviewed, ordered by `created_at, card_id`. New
    /// cards have no memory state and are due immediately.
    pub fn list_new(
        connection: &Connection,
        limit: u32,
    ) -> Result<Vec<ReviewQueueEntry>, StorageError> {
        Self::list(
            connection,
            "SELECT c.id FROM cards c
             JOIN review_states rs ON rs.card_id=c.id
             WHERE c.deleted_at IS NULL AND rs.review_count = 0
             ORDER BY c.created_at, c.id
             LIMIT ?1",
            params![i64::from(limit)],
            gla_domain::ReviewQuotaClass::New,
        )
    }

    fn list(
        connection: &Connection,
        sql: &str,
        parameters: impl rusqlite::Params,
        queue_class: gla_domain::ReviewQuotaClass,
    ) -> Result<Vec<ReviewQueueEntry>, StorageError> {
        let mut statement = connection.prepare(sql)?;
        let rows = statement.query_map(parameters, |row| row.get::<_, String>(0))?;
        rows.map(|row| {
            Ok(ReviewQueueEntry {
                card_id: gla_domain::CardId::from_uuid(parse_uuid(&row?, "cards.id")?),
                queue_class,
            })
        })
        .collect()
    }
}

/// Accepted-review counts for one local study day, split by quota class.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct QuotaUsage {
    pub new: u32,
    pub due_review: u32,
}

pub struct SqliteReviewRepository;

impl SqliteReviewRepository {
    /// Counts accepted Phase 6 reviews recorded against a local study day.
    /// The stored day is frozen at acceptance time, so later timezone changes
    /// cannot move usage between days. Legacy pre-Phase-6 rows are excluded.
    pub fn quota_usage(
        connection: &Connection,
        study_day: &str,
    ) -> Result<QuotaUsage, StorageError> {
        let mut statement = connection.prepare(
            "SELECT quota_class, COUNT(*) FROM review_logs
             WHERE study_day=?1 AND quota_class IN ('new','due_review')
             GROUP BY quota_class",
        )?;
        let rows = statement.query_map([study_day], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
        })?;
        let mut usage = QuotaUsage::default();
        for row in rows {
            let (quota_class, count) = row?;
            let count = u32::try_from(count).map_err(|_| StorageError::NumericOutOfRange)?;
            match quota_class.as_str() {
                "new" => usage.new = count,
                "due_review" => usage.due_review = count,
                _ => {
                    return Err(StorageError::InvalidStoredValue {
                        field: "review_logs.quota_class",
                        value: quota_class,
                    });
                }
            }
        }
        Ok(usage)
    }
}

/// Everything needed to record one accepted review. All values come from the
/// frozen review prompt and the injecting session clock; the service computes
/// `next_due_at` as `reviewed_at + scheduled_days` whole days.
#[derive(Debug, Clone, PartialEq)]
pub struct ReviewApply {
    pub prompt_id: gla_domain::ReviewPromptId,
    pub card_id: gla_domain::CardId,
    pub rating: gla_domain::ReviewRating,
    pub scheduler_config_id: SchedulerConfigId,
    pub parameters_hash: String,
    pub expected_state_revision: u32,
    pub stability_after: f64,
    pub difficulty_after: f64,
    pub elapsed_days: u32,
    pub scheduled_days: u32,
    pub reviewed_at: gla_domain::Timestamp,
    pub next_due_at: gla_domain::Timestamp,
    pub study_day: String,
    pub utc_offset_minutes: i32,
    pub quota_class: gla_domain::ReviewQuotaClass,
}

/// The accepted outcome of [`SqliteReviewRepository::apply`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AppliedReview {
    pub log_id: gla_domain::ReviewLogId,
    pub next_due_at: gla_domain::Timestamp,
    pub state_revision_after: u32,
    /// True when the prompt had already been accepted and the stored outcome
    /// was replayed without writing anything.
    pub idempotent_replay: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum ReviewApplyError {
    #[error("SQLite error: {0}")]
    Storage(#[from] StorageError),
    #[error("the card has no review state")]
    StateMissing,
    #[error("the card state changed since the prompt was created")]
    RevisionConflict,
    #[error("the prompt id was already used for a different review")]
    PromptConflict,
}

impl From<rusqlite::Error> for ReviewApplyError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Storage(StorageError::from_sqlite(error))
    }
}

impl From<gla_domain::DomainError> for ReviewApplyError {
    fn from(error: gla_domain::DomainError) -> Self {
        Self::Storage(StorageError::Domain(error))
    }
}

impl SqliteReviewRepository {
    /// Appends the review log and advances the card state in one `Immediate`
    /// transaction. A retry of an already accepted prompt replays its stored
    /// outcome instead of writing a second log.
    pub fn apply(
        connection: &mut Connection,
        apply: &ReviewApply,
    ) -> Result<AppliedReview, ReviewApplyError> {
        let transaction = crate::begin_write_transaction(connection)?;
        // Idempotency comes first: a retry of an already accepted prompt
        // replays its stored outcome even though the state has moved on.
        let existing: Option<(String, String, String, String, i64)> = transaction
            .query_row(
                "SELECT id,card_id,rating,due_at_after,state_revision_after
                 FROM review_logs WHERE prompt_id=?1",
                [apply.prompt_id.to_string()],
                |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                    ))
                },
            )
            .optional()?;
        if let Some((log_id, card_id, rating, due_at_after, state_revision_after)) = existing {
            if card_id != apply.card_id.to_string() || rating != apply.rating.as_str() {
                return Err(ReviewApplyError::PromptConflict);
            }
            return Ok(AppliedReview {
                log_id: gla_domain::ReviewLogId::from_uuid(parse_uuid(&log_id, "review_logs.id")?),
                next_due_at: parse_timestamp(&due_at_after, "review_logs.due_at_after")?,
                state_revision_after: state_revision_after
                    .try_into()
                    .map_err(|_| StorageError::NumericOutOfRange)?,
                idempotent_replay: true,
            });
        }
        let state: Option<(i64, String, i64, i64)> = transaction
            .query_row(
                "SELECT state_revision,due_at,review_count,lapse_count
                 FROM review_states WHERE card_id=?1",
                [apply.card_id.to_string()],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .optional()?;
        let Some((state_revision, due_at_before, review_count, lapse_count)) = state else {
            return Err(ReviewApplyError::StateMissing);
        };
        let expected_state_revision = i64::from(apply.expected_state_revision);
        if state_revision != expected_state_revision {
            return Err(ReviewApplyError::RevisionConflict);
        }
        // A first-time Again is not a lapse; the card was never reviewed.
        let lapse_increment =
            u32::from(apply.rating == gla_domain::ReviewRating::Again && review_count > 0);
        let state_revision_after = apply
            .expected_state_revision
            .checked_add(1)
            .ok_or(StorageError::NumericOutOfRange)?;
        let log = gla_domain::ReviewLog::new(
            gla_domain::ReviewLogId::new(),
            apply.prompt_id,
            apply.card_id,
            apply.rating,
            apply.scheduler_config_id,
            apply.parameters_hash.clone(),
            apply.expected_state_revision,
            state_revision_after,
            parse_timestamp(&due_at_before, "review_states.due_at")?,
            apply.next_due_at,
            apply.reviewed_at,
            apply.study_day.clone(),
            apply.utc_offset_minutes,
            apply.elapsed_days,
            apply.scheduled_days,
            apply.stability_after,
            apply.difficulty_after,
            apply.quota_class,
        )?;
        transaction.execute(
            "INSERT INTO review_logs(
                 id,prompt_id,card_id,rating,scheduler_config_id,parameters_hash,
                 state_revision_before,state_revision_after,due_at_before,due_at_after,
                 reviewed_at,study_day,utc_offset_minutes,elapsed_days,scheduled_days,
                 stability,difficulty,quota_class
             ) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18)",
            params![
                log.id().to_string(),
                log.prompt_id().to_string(),
                log.card_id().to_string(),
                log.rating().as_str(),
                log.scheduler_config_id().to_string(),
                log.parameters_hash(),
                i64::from(log.state_revision_before()),
                i64::from(log.state_revision_after()),
                log.due_at_before().to_storage_string(),
                log.due_at_after().to_storage_string(),
                log.reviewed_at().to_storage_string(),
                log.study_day(),
                i64::from(log.utc_offset_minutes()),
                i64::from(log.elapsed_days()),
                i64::from(log.scheduled_days()),
                log.stability(),
                log.difficulty(),
                log.quota_class().as_str(),
            ],
        )?;
        let changed = transaction.execute(
            "UPDATE review_states
             SET scheduler_config_id=?2,state_revision=?3,last_reviewed_at=?4,due_at=?5,
                 stability=?6,difficulty=?7,elapsed_days=?8,scheduled_days=?9,
                 review_count=?10,lapse_count=?11,updated_at=?4
             WHERE card_id=?1 AND state_revision=?12",
            params![
                apply.card_id.to_string(),
                apply.scheduler_config_id.to_string(),
                i64::from(state_revision_after),
                apply.reviewed_at.to_storage_string(),
                apply.next_due_at.to_storage_string(),
                apply.stability_after,
                apply.difficulty_after,
                i64::from(apply.elapsed_days),
                i64::from(apply.scheduled_days),
                review_count + 1,
                lapse_count + i64::from(lapse_increment),
                expected_state_revision,
            ],
        )?;
        if changed != 1 {
            return Err(ReviewApplyError::RevisionConflict);
        }
        transaction.commit().map_err(StorageError::from_sqlite)?;
        Ok(AppliedReview {
            log_id: log.id(),
            next_due_at: apply.next_due_at,
            state_revision_after,
            idempotent_replay: false,
        })
    }
}

/// The placeholder identity created by migration v4 for pre-Phase-6 rows.
const LEGACY_UNVERSIONED: &str = "legacy_unversioned";

impl SqliteReviewSettingsRepository {
    /// Returns the active scheduler configuration, replacing the legacy
    /// placeholder with `desired` when the settings still point at it. Any
    /// other configuration is returned unchanged; replacing a versioned
    /// configuration is an explicit settings decision, not an automatic step.
    pub fn ensure_active_config(
        connection: &mut Connection,
        desired: &SchedulerConfig,
        updated_at: gla_domain::Timestamp,
    ) -> Result<(ReviewSettings, SchedulerConfig), StorageError> {
        let settings = Self::get(connection)?;
        let config = SqliteSchedulerConfigRepository::get_by_id(
            connection,
            settings.active_scheduler_config_id(),
        )?
        .ok_or(StorageError::Conflict)?;
        if config.algorithm() != LEGACY_UNVERSIONED {
            return Ok((settings, config));
        }
        let transaction = crate::begin_write_transaction(connection)?;
        let config = SqliteSchedulerConfigRepository::get_or_create(&transaction, desired)?;
        transaction.commit().map_err(StorageError::from_sqlite)?;
        let settings = Self::set_active_config(connection, config.id(), updated_at)?;
        Ok((settings, config))
    }
}
