use gla_domain::{
    AiProvider, AiRequest, AnalysisRun, CaptureSession, Dictionary, DictionaryEntry, Example, Game,
    GameId, GameProfile, MediaAsset, ResourcePackage, ReviewState, UserReadingOverride,
};
use rusqlite::{Connection, OptionalExtension, Transaction, params};

use crate::{
    StorageError,
    codec::{parse_timestamp, parse_uuid},
};

fn parse_id<T>(
    value: &str,
    field: &'static str,
    constructor: impl FnOnce(uuid::Uuid) -> T,
) -> Result<T, StorageError> {
    Ok(constructor(parse_uuid(value, field)?))
}

pub struct SqliteGameRepository;
impl SqliteGameRepository {
    pub fn create(transaction: &Transaction<'_>, entity: &Game) -> Result<(), StorageError> {
        transaction.execute(
            "INSERT INTO games(id,title,platform_identifier,created_at) VALUES (?1,?2,?3,?4)",
            params![
                entity.id().to_string(),
                entity.title(),
                entity.platform_identifier(),
                entity.created_at().to_storage_string()
            ],
        )?;
        Ok(())
    }
    pub fn get_by_id(connection: &Connection, id: GameId) -> Result<Option<Game>, StorageError> {
        let row = connection
            .query_row(
                "SELECT title,platform_identifier,created_at FROM games WHERE id=?1",
                [id.to_string()],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, Option<String>>(1)?,
                        row.get::<_, String>(2)?,
                    ))
                },
            )
            .optional()?;
        row.map(|row| {
            Game::new(
                id,
                row.0,
                row.1,
                parse_timestamp(&row.2, "games.created_at")?,
            )
            .map_err(Into::into)
        })
        .transpose()
    }
}
pub struct SqliteGameProfileRepository;
impl SqliteGameProfileRepository {
    pub fn create(transaction: &Transaction<'_>, entity: &GameProfile) -> Result<(), StorageError> {
        let region = entity.region();
        transaction.execute("INSERT INTO game_profiles(id,game_id,name,region_x,region_y,region_width,region_height,created_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
            params![entity.id().to_string(), entity.game_id().to_string(), entity.name(), region.x(), region.y(), region.width(), region.height(), entity.created_at().to_storage_string()])?;
        Ok(())
    }
    pub fn get_by_id(
        connection: &Connection,
        id: gla_domain::GameProfileId,
    ) -> Result<Option<GameProfile>, StorageError> {
        let row = connection.query_row("SELECT game_id,name,region_x,region_y,region_width,region_height,created_at FROM game_profiles WHERE id=?1", [id.to_string()],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?, row.get::<_, f64>(2)?, row.get::<_, f64>(3)?, row.get::<_, f64>(4)?, row.get::<_, f64>(5)?, row.get::<_, String>(6)?))).optional()?;
        row.map(|row| {
            GameProfile::new(
                id,
                parse_id(&row.0, "game_profiles.game_id", GameId::from_uuid)?,
                row.1,
                gla_domain::NormalizedRegion::new(row.2, row.3, row.4, row.5)?,
                parse_timestamp(&row.6, "game_profiles.created_at")?,
            )
            .map_err(Into::into)
        })
        .transpose()
    }
}
pub struct SqliteCaptureSessionRepository;
impl SqliteCaptureSessionRepository {
    pub fn create(
        transaction: &Transaction<'_>,
        entity: &CaptureSession,
    ) -> Result<(), StorageError> {
        transaction.execute(
            "INSERT INTO capture_sessions(id,game_id,started_at,ended_at) VALUES (?1,?2,?3,?4)",
            params![
                entity.id().to_string(),
                entity.game_id().to_string(),
                entity.started_at().to_storage_string(),
                entity.ended_at().map(|value| value.to_storage_string())
            ],
        )?;
        Ok(())
    }
    pub fn get_by_id(
        connection: &Connection,
        id: gla_domain::CaptureSessionId,
    ) -> Result<Option<CaptureSession>, StorageError> {
        let row = connection
            .query_row(
                "SELECT game_id,started_at,ended_at FROM capture_sessions WHERE id=?1",
                [id.to_string()],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, Option<String>>(2)?,
                    ))
                },
            )
            .optional()?;
        row.map(|row| {
            Ok(CaptureSession::new(
                id,
                parse_id(&row.0, "capture_sessions.game_id", GameId::from_uuid)?,
                parse_timestamp(&row.1, "capture_sessions.started_at")?,
                row.2
                    .as_deref()
                    .map(|value| parse_timestamp(value, "capture_sessions.ended_at"))
                    .transpose()?,
            ))
        })
        .transpose()
    }
}
pub struct SqliteAnalysisRepository;
impl SqliteAnalysisRepository {
    pub fn create(transaction: &Transaction<'_>, entity: &AnalysisRun) -> Result<(), StorageError> {
        transaction.execute("INSERT INTO analysis_runs(id,revision_id,engine_name,model_version,config_hash,created_at,resource_revision) VALUES (?1,?2,?3,?4,?5,?6,?4)",
            params![entity.id().to_string(), entity.revision_id().to_string(), entity.engine_name(), entity.resource_revision(), entity.config_hash(), entity.created_at().to_storage_string()])?;
        Ok(())
    }
    pub fn get_by_id(
        connection: &Connection,
        id: gla_domain::AnalysisRunId,
    ) -> Result<Option<AnalysisRun>, StorageError> {
        let row = connection.query_row("SELECT revision_id,engine_name,resource_revision,config_hash,created_at FROM analysis_runs WHERE id=?1", [id.to_string()],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?, row.get::<_, String>(2)?, row.get::<_, String>(3)?, row.get::<_, String>(4)?))).optional()?;
        row.map(|row| {
            AnalysisRun::new(
                id,
                parse_id(
                    &row.0,
                    "analysis_runs.revision_id",
                    gla_domain::UtteranceRevisionId::from_uuid,
                )?,
                row.1,
                row.2,
                row.3,
                parse_timestamp(&row.4, "analysis_runs.created_at")?,
            )
            .map_err(Into::into)
        })
        .transpose()
    }
}

pub struct SqliteDictionaryRepository;
impl SqliteDictionaryRepository {
    pub fn create(transaction: &Transaction<'_>, entity: &Dictionary) -> Result<(), StorageError> {
        transaction.execute("INSERT INTO dictionaries(id,title,revision,source_url,source_language,target_languages,license_id,attribution,format,checksum,enabled,priority,created_at)
            VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13)",
            params![entity.id().to_string(), entity.title(), entity.revision(), entity.source_url(), entity.source_language(),
                serde_json::to_string(entity.target_languages())?, entity.license_id(), entity.attribution(), entity.format(), entity.checksum(),
                if entity.enabled() { 1 } else { 0 }, entity.priority(), entity.created_at().to_storage_string()])?;
        Ok(())
    }
    pub fn get_by_id(
        connection: &Connection,
        id: gla_domain::DictionaryId,
    ) -> Result<Option<Dictionary>, StorageError> {
        let row = connection.query_row("SELECT title,revision,source_url,source_language,target_languages,license_id,attribution,format,checksum,enabled,priority,created_at FROM dictionaries WHERE id=?1", [id.to_string()],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?, row.get::<_, String>(2)?, row.get::<_, String>(3)?,
                row.get::<_, String>(4)?, row.get::<_, String>(5)?, row.get::<_, String>(6)?, row.get::<_, String>(7)?, row.get::<_, String>(8)?,
                row.get::<_, i64>(9)?, row.get::<_, i64>(10)?, row.get::<_, String>(11)?))).optional()?;
        row.map(|row| {
            Dictionary::new(
                id,
                row.0,
                row.1,
                row.2,
                row.3,
                serde_json::from_str(&row.4)?,
                row.5,
                row.6,
                row.7,
                row.8,
                row.9 == 1,
                row.10,
                parse_timestamp(&row.11, "dictionaries.created_at")?,
            )
            .map_err(Into::into)
        })
        .transpose()
    }
}

pub struct SqliteDictionaryEntryRepository;
impl SqliteDictionaryEntryRepository {
    pub fn create(
        transaction: &Transaction<'_>,
        entity: &DictionaryEntry,
    ) -> Result<(), StorageError> {
        transaction.execute("INSERT INTO dictionary_entries(id,dictionary_id,entry_key,headwords,readings,senses,raw_payload) VALUES (?1,?2,?3,?4,?5,?6,?7)",
            params![entity.id().to_string(), entity.dictionary_id().to_string(), entity.entry_key(), serde_json::to_string(entity.headwords())?,
                serde_json::to_string(entity.readings())?, serde_json::to_string(entity.senses())?, entity.raw_payload()])?;
        Ok(())
    }
    pub fn get_by_id(
        connection: &Connection,
        id: gla_domain::DictionaryEntryId,
    ) -> Result<Option<DictionaryEntry>, StorageError> {
        let row = connection.query_row("SELECT dictionary_id,entry_key,headwords,readings,senses,raw_payload FROM dictionary_entries WHERE id=?1", [id.to_string()],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?, row.get::<_, String>(2)?, row.get::<_, String>(3)?, row.get::<_, String>(4)?, row.get::<_, Option<String>>(5)?))).optional()?;
        row.map(|row| {
            DictionaryEntry::new(
                id,
                parse_id(
                    &row.0,
                    "dictionary_entries.dictionary_id",
                    gla_domain::DictionaryId::from_uuid,
                )?,
                row.1,
                serde_json::from_str(&row.2)?,
                serde_json::from_str(&row.3)?,
                serde_json::from_str(&row.4)?,
                row.5,
            )
            .map_err(Into::into)
        })
        .transpose()
    }
}
pub struct SqliteMediaRepository;
impl SqliteMediaRepository {
    pub fn create(transaction: &Transaction<'_>, entity: &MediaAsset) -> Result<(), StorageError> {
        transaction.execute("INSERT INTO media_assets(id,content_hash,relative_path,media_type,created_at) VALUES (?1,?2,?3,?4,?5)",
            params![entity.id().to_string(), entity.content_hash(), entity.relative_path(), entity.media_type(), entity.created_at().to_storage_string()])?;
        Ok(())
    }
    pub fn get_by_id(
        connection: &Connection,
        id: gla_domain::MediaAssetId,
    ) -> Result<Option<MediaAsset>, StorageError> {
        let row = connection.query_row("SELECT content_hash,relative_path,media_type,created_at FROM media_assets WHERE id=?1", [id.to_string()],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?, row.get::<_, String>(2)?, row.get::<_, String>(3)?))).optional()?;
        row.map(|row| {
            MediaAsset::new(
                id,
                row.0,
                row.1,
                row.2,
                parse_timestamp(&row.3, "media_assets.created_at")?,
            )
            .map_err(Into::into)
        })
        .transpose()
    }
}

pub struct SqliteResourceRepository;
impl SqliteResourceRepository {
    pub fn create(
        transaction: &Transaction<'_>,
        entity: &ResourcePackage,
    ) -> Result<(), StorageError> {
        transaction.execute("INSERT INTO resource_packages(id,kind,version,source_url,license_id,checksum,installed,created_at,state) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)",
            params![entity.id().to_string(), entity.kind(), entity.version(), entity.source_url(), entity.license_id(), entity.checksum(), if entity.state().is_queryable() { 1 } else { 0 }, entity.created_at().to_storage_string(), entity.state().as_str()])?;
        Ok(())
    }
    pub fn get_by_id(
        connection: &Connection,
        id: gla_domain::ResourcePackageId,
    ) -> Result<Option<ResourcePackage>, StorageError> {
        let row = connection.query_row("SELECT kind,version,source_url,license_id,checksum,state,created_at FROM resource_packages WHERE id=?1", [id.to_string()],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?, row.get::<_, String>(2)?, row.get::<_, String>(3)?, row.get::<_, String>(4)?, row.get::<_, String>(5)?, row.get::<_, String>(6)?))).optional()?;
        row.map(|row| {
            ResourcePackage::new(
                id,
                row.0,
                row.1,
                row.2,
                row.3,
                row.4,
                gla_domain::ResourceState::from_storage(&row.5).ok_or(
                    StorageError::InvalidStoredValue {
                        field: "resource_packages.state",
                        value: row.5.clone(),
                    },
                )?,
                parse_timestamp(&row.6, "resource_packages.created_at")?,
            )
            .map_err(Into::into)
        })
        .transpose()
    }
}

pub struct SqliteReadingOverrideRepository;
impl SqliteReadingOverrideRepository {
    pub fn create(
        transaction: &Transaction<'_>,
        entity: &UserReadingOverride,
    ) -> Result<(), StorageError> {
        transaction.execute("INSERT INTO user_reading_overrides(id,surface,lemma,reading,active,created_at) VALUES (?1,?2,?3,?4,1,?5)",
            params![entity.id().to_string(), entity.surface(), entity.lemma(), entity.reading(), entity.created_at().to_storage_string()])?;
        Ok(())
    }
    pub fn get_by_id(
        connection: &Connection,
        id: gla_domain::UserReadingOverrideId,
    ) -> Result<Option<UserReadingOverride>, StorageError> {
        let row = connection
            .query_row(
                "SELECT surface,lemma,reading,created_at FROM user_reading_overrides WHERE id=?1",
                [id.to_string()],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, Option<String>>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?,
                    ))
                },
            )
            .optional()?;
        row.map(|row| {
            UserReadingOverride::new(
                id,
                row.0,
                row.1,
                row.2,
                parse_timestamp(&row.3, "user_reading_overrides.created_at")?,
            )
            .map_err(Into::into)
        })
        .transpose()
    }

    pub fn replace(
        transaction: &Transaction<'_>,
        entity: &UserReadingOverride,
    ) -> Result<(), StorageError> {
        transaction.execute(
            "UPDATE user_reading_overrides
             SET active=0
             WHERE surface=?1 AND COALESCE(lemma, '')=COALESCE(?2, '') AND active=1",
            params![entity.surface(), entity.lemma()],
        )?;
        Self::create(transaction, entity)
    }

    pub fn remove_active(
        transaction: &Transaction<'_>,
        surface: &str,
        lemma: Option<&str>,
    ) -> Result<bool, StorageError> {
        let changed = transaction.execute(
            "UPDATE user_reading_overrides
             SET active=0
             WHERE surface=?1 AND COALESCE(lemma, '')=COALESCE(?2, '') AND active=1",
            params![surface, lemma],
        )?;
        Ok(changed == 1)
    }

    pub fn get_active(
        connection: &Connection,
        surface: &str,
        lemma: Option<&str>,
    ) -> Result<Option<UserReadingOverride>, StorageError> {
        let row = connection
            .query_row(
                "SELECT id,surface,lemma,reading,created_at
                 FROM user_reading_overrides
                 WHERE surface=?1 AND COALESCE(lemma, '')=COALESCE(?2, '') AND active=1",
                params![surface, lemma],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, Option<String>>(2)?,
                        row.get::<_, String>(3)?,
                        row.get::<_, String>(4)?,
                    ))
                },
            )
            .optional()?;
        row.map(reading_override_from_row).transpose()
    }

    pub fn list_active(connection: &Connection) -> Result<Vec<UserReadingOverride>, StorageError> {
        let mut statement = connection.prepare(
            "SELECT id,surface,lemma,reading,created_at
             FROM user_reading_overrides
             WHERE active=1
             ORDER BY surface, COALESCE(lemma, ''), created_at, id",
        )?;
        let rows = statement.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
            ))
        })?;
        rows.map(|row| reading_override_from_row(row?)).collect()
    }
}

fn reading_override_from_row(
    row: (String, String, Option<String>, String, String),
) -> Result<UserReadingOverride, StorageError> {
    UserReadingOverride::new(
        parse_id(
            &row.0,
            "user_reading_overrides.id",
            gla_domain::UserReadingOverrideId::from_uuid,
        )?,
        row.1,
        row.2,
        row.3,
        parse_timestamp(&row.4, "user_reading_overrides.created_at")?,
    )
    .map_err(Into::into)
}
pub struct SqliteAiProviderRepository;
impl SqliteAiProviderRepository {
    pub fn create(transaction: &Transaction<'_>, entity: &AiProvider) -> Result<(), StorageError> {
        transaction.execute("INSERT INTO ai_providers(id,name,base_url,default_model,created_at) VALUES (?1,?2,?3,?4,?5)",
            params![entity.id().to_string(), entity.name(), entity.base_url(), entity.default_model(), entity.created_at().to_storage_string()])?;
        Ok(())
    }
    pub fn get_by_id(
        connection: &Connection,
        id: gla_domain::AiProviderId,
    ) -> Result<Option<AiProvider>, StorageError> {
        let row = connection
            .query_row(
                "SELECT name,base_url,default_model,created_at FROM ai_providers WHERE id=?1",
                [id.to_string()],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?,
                    ))
                },
            )
            .optional()?;
        row.map(|row| {
            AiProvider::new(
                id,
                row.0,
                row.1,
                row.2,
                parse_timestamp(&row.3, "ai_providers.created_at")?,
            )
            .map_err(Into::into)
        })
        .transpose()
    }
}

pub struct SqliteAiRequestRepository;
impl SqliteAiRequestRepository {
    pub fn create(transaction: &Transaction<'_>, entity: &AiRequest) -> Result<(), StorageError> {
        transaction.execute("INSERT INTO ai_requests(id,provider_id,capture_session_id,revision_id,target_language,prompt_version,schema_version,created_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
            params![entity.id().to_string(), entity.provider_id().to_string(), entity.capture_session_id().to_string(), entity.revision_id().map(|id| id.to_string()),
                entity.target_language(), entity.prompt_version(), entity.schema_version(), entity.created_at().to_storage_string()])?;
        Ok(())
    }
    pub fn get_by_id(
        connection: &Connection,
        id: gla_domain::AiRequestId,
    ) -> Result<Option<AiRequest>, StorageError> {
        let row = connection.query_row("SELECT provider_id,capture_session_id,revision_id,target_language,prompt_version,schema_version,created_at FROM ai_requests WHERE id=?1", [id.to_string()],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?, row.get::<_, Option<String>>(2)?, row.get::<_, String>(3)?, row.get::<_, String>(4)?, row.get::<_, String>(5)?, row.get::<_, String>(6)?))).optional()?;
        row.map(|row| {
            AiRequest::new(
                id,
                parse_id(
                    &row.0,
                    "ai_requests.provider_id",
                    gla_domain::AiProviderId::from_uuid,
                )?,
                parse_id(
                    &row.1,
                    "ai_requests.capture_session_id",
                    gla_domain::CaptureSessionId::from_uuid,
                )?,
                row.2
                    .as_deref()
                    .map(|value| {
                        parse_id(
                            value,
                            "ai_requests.revision_id",
                            gla_domain::UtteranceRevisionId::from_uuid,
                        )
                    })
                    .transpose()?,
                row.3,
                row.4,
                row.5,
                parse_timestamp(&row.6, "ai_requests.created_at")?,
            )
            .map_err(Into::into)
        })
        .transpose()
    }
}

pub struct SqliteExampleRepository;
impl SqliteExampleRepository {
    pub fn add_collected(
        transaction: &Transaction<'_>,
        example: &Example,
        token_id: Option<gla_domain::TokenId>,
        media_asset_id: Option<gla_domain::MediaAssetId>,
    ) -> Result<(), StorageError> {
        if let Some(token_id) = token_id {
            let token_matches_revision: bool = transaction.query_row(
                "SELECT EXISTS(
                     SELECT 1
                     FROM tokens t
                     JOIN analysis_runs a ON a.id=t.analysis_run_id
                     WHERE t.id=?1 AND a.revision_id=?2
                 )",
                params![token_id.to_string(), example.revision_id().to_string()],
                |row| row.get(0),
            )?;
            if !token_matches_revision {
                return Err(StorageError::Conflict);
            }
        }
        transaction.execute(
            "INSERT INTO examples(
                 id,lexeme_note_id,revision_id,created_at,token_id,media_asset_id
             ) VALUES (?1,?2,?3,?4,?5,?6)",
            params![
                example.id().to_string(),
                example.lexeme_note_id().to_string(),
                example.revision_id().to_string(),
                example.created_at().to_storage_string(),
                token_id.map(|id| id.to_string()),
                media_asset_id.map(|id| id.to_string()),
            ],
        )?;
        Ok(())
    }

    pub fn add(transaction: &Transaction<'_>, example: &Example) -> Result<(), StorageError> {
        transaction.execute(
            "INSERT INTO examples(id,lexeme_note_id,revision_id,created_at) VALUES (?1,?2,?3,?4)",
            params![
                example.id().to_string(),
                example.lexeme_note_id().to_string(),
                example.revision_id().to_string(),
                example.created_at().to_storage_string()
            ],
        )?;
        Ok(())
    }
    pub fn list_for_note(
        connection: &Connection,
        note_id: gla_domain::LexemeNoteId,
    ) -> Result<Vec<Example>, StorageError> {
        let mut statement = connection.prepare("SELECT id,revision_id,created_at FROM examples WHERE lexeme_note_id=?1 ORDER BY created_at,id")?;
        statement
            .query_map([note_id.to_string()], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            })?
            .map(|row| {
                let row = row?;
                Ok(Example::new(
                    parse_id(&row.0, "examples.id", gla_domain::ExampleId::from_uuid)?,
                    note_id,
                    parse_id(
                        &row.1,
                        "examples.revision_id",
                        gla_domain::UtteranceRevisionId::from_uuid,
                    )?,
                    parse_timestamp(&row.2, "examples.created_at")?,
                ))
            })
            .collect()
    }
}

pub struct SqliteReviewStateRepository;
impl SqliteReviewStateRepository {
    pub fn upsert(transaction: &Transaction<'_>, state: &ReviewState) -> Result<(), StorageError> {
        transaction.execute(
            "INSERT INTO review_states(id,card_id,due_at,stability,difficulty,elapsed_days,scheduled_days,review_count,lapse_count,updated_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)
             ON CONFLICT(card_id) DO UPDATE SET due_at=excluded.due_at,stability=excluded.stability,difficulty=excluded.difficulty,
             elapsed_days=excluded.elapsed_days,scheduled_days=excluded.scheduled_days,review_count=excluded.review_count,
             lapse_count=excluded.lapse_count,updated_at=excluded.updated_at",
            params![state.id().to_string(), state.card_id().to_string(), state.due_at().to_storage_string(), state.stability(), state.difficulty(),
                state.elapsed_days(), state.scheduled_days(), i64::from(state.review_count()), i64::from(state.lapse_count()), state.updated_at().to_storage_string()],
        )?;
        Ok(())
    }
    pub fn get_for_card(
        connection: &Connection,
        card_id: gla_domain::CardId,
    ) -> Result<Option<ReviewState>, StorageError> {
        let row = connection.query_row("SELECT id,due_at,stability,difficulty,elapsed_days,scheduled_days,review_count,lapse_count,updated_at FROM review_states WHERE card_id=?1",
            [card_id.to_string()], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?, row.get::<_, f64>(2)?, row.get::<_, f64>(3)?,
                row.get::<_, i64>(4)?, row.get::<_, i64>(5)?, row.get::<_, i64>(6)?, row.get::<_, i64>(7)?, row.get::<_, String>(8)?))).optional()?;
        row.map(|row| {
            ReviewState::new(
                parse_id(
                    &row.0,
                    "review_states.id",
                    gla_domain::ReviewStateId::from_uuid,
                )?,
                card_id,
                parse_timestamp(&row.1, "review_states.due_at")?,
                row.2,
                row.3,
                row.4,
                row.5,
                row.6
                    .try_into()
                    .map_err(|_| StorageError::NumericOutOfRange)?,
                row.7
                    .try_into()
                    .map_err(|_| StorageError::NumericOutOfRange)?,
                parse_timestamp(&row.8, "review_states.updated_at")?,
            )
            .map_err(Into::into)
        })
        .transpose()
    }
}
