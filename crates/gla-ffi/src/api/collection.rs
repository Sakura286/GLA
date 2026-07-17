use gla_application::{
    collect_vocabulary, open_phase5_dictionary, phase5_dictionary_source_info,
    uncollect_vocabulary, AppPaths, CollectionError, CollectionRequest, RetainedCropCache,
    RetainedCropError,
};
use gla_domain::{CardId, Timestamp, TokenId, UtteranceId, UtteranceRevisionId};
use gla_storage_sqlite::{open_connection, run_migrations, SqliteVocabularyCollectionRepository};
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollectionStateDto {
    pub collected: bool,
    pub card_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollectionResultDto {
    pub outcome: String,
    pub card_id: String,
    pub note_id: String,
    pub sense_id: String,
    pub example_id: String,
    pub media_attached: bool,
}

pub fn collection_state(
    lemma: String,
    reading: Option<String>,
) -> Result<CollectionStateDto, String> {
    let paths = AppPaths::current().map_err(|error| error.to_string())?;
    let mut connection =
        open_connection(&paths.data.join("gla.sqlite3")).map_err(|error| error.to_string())?;
    run_migrations(&mut connection).map_err(|error| error.to_string())?;
    let card_id = SqliteVocabularyCollectionRepository::find_active_card(
        &connection,
        lemma.trim(),
        reading.as_deref().unwrap_or_default(),
    )
    .map_err(|error| error.to_string())?;
    Ok(CollectionStateDto {
        collected: card_id.is_some(),
        card_id: card_id.map(|id| id.to_string()),
    })
}

pub fn collection_screenshot_available(utterance_id: String) -> Result<bool, String> {
    let utterance_id =
        parse_uuid(&utterance_id, "utterance id 无效").map(UtteranceId::from_uuid)?;
    let paths = AppPaths::current().map_err(|error| error.to_string())?;
    Ok(RetainedCropCache::new(&paths.cache).contains(utterance_id))
}

#[allow(clippy::too_many_arguments)]
pub fn collect_vocabulary_sense(
    utterance_id: String,
    token_id: String,
    revision_id: String,
    dictionary_id: String,
    dictionary_version: String,
    entry_key: String,
    sense_ordinal: u32,
    confirmed_lemma: String,
    confirmed_reading: String,
    user_definition: Option<String>,
) -> Result<CollectionResultDto, String> {
    let utterance_id =
        parse_uuid(&utterance_id, "utterance id 无效").map(UtteranceId::from_uuid)?;
    let token_id = parse_uuid(&token_id, "token id 无效").map(TokenId::from_uuid)?;
    let revision_id =
        parse_uuid(&revision_id, "revision id 无效").map(UtteranceRevisionId::from_uuid)?;
    let paths = AppPaths::current().map_err(|error| error.to_string())?;
    paths.prepare_private().map_err(|error| error.to_string())?;
    let database_path = paths.data.join("gla.sqlite3");
    let mut connection = open_connection(&database_path).map_err(|error| error.to_string())?;
    run_migrations(&mut connection).map_err(|error| error.to_string())?;
    drop(connection);
    // Validate everything that can fail for user-actionable reasons before
    // promoting the crop, so a failed attempt neither orphans media nor loses
    // the retained screenshot. A storage failure inside persist can still
    // orphan a promoted file; startup media reconciliation (Phase 6 Gate 3)
    // collects those.
    gla_application::validate_collection_token_revision(&database_path, token_id, revision_id)
        .map_err(|error| match error {
            gla_application::CollectionInputError::TokenNotFound => {
                collection_error_message(CollectionError::TokenNotFound)
            }
            gla_application::CollectionInputError::RevisionMismatch => {
                collection_error_message(CollectionError::RevisionMismatch)
            }
            gla_application::CollectionInputError::Storage(storage) => storage.to_string(),
        })?;
    let index = open_phase5_dictionary(&paths)
        .map_err(|_| "无法读取词典索引，请重新安装语言资源".to_owned())?;
    if index.dictionary_id() != dictionary_id || index.version() != dictionary_version {
        return Err(collection_error_message(CollectionError::StaleDictionary));
    }
    match index.resolve_sense(&entry_key, sense_ordinal) {
        Ok(Some(_)) => {}
        Ok(None) => return Err(collection_error_message(CollectionError::StaleSense)),
        Err(_) => {
            return Err(collection_error_message(
                CollectionError::DictionaryUnavailable,
            ));
        }
    }
    let crop = match RetainedCropCache::new(&paths.cache).promote(utterance_id, &paths.data) {
        Ok(crop) => Some(crop),
        Err(RetainedCropError::Io(error)) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(error.to_string()),
    };
    let result = collect_vocabulary(
        &database_path,
        &index,
        &phase5_dictionary_source_info(),
        &CollectionRequest {
            token_id,
            revision_id,
            dictionary_id,
            dictionary_version,
            entry_key,
            sense_ordinal,
            confirmed_lemma,
            confirmed_reading,
            user_definition,
        },
        crop.as_ref(),
        Timestamp::now(),
    )
    .map_err(collection_error_message)?;
    crate::api::backup::spawn_daily_backup(&paths);
    Ok(CollectionResultDto {
        outcome: outcome_name(result.outcome).to_owned(),
        card_id: result.card_id.to_string(),
        note_id: result.note_id.to_string(),
        sense_id: result.sense_id.to_string(),
        example_id: result.example_id.to_string(),
        media_attached: result.media_attached,
    })
}

pub fn uncollect_vocabulary_card(card_id: String) -> Result<(), String> {
    let card_id = parse_uuid(&card_id, "card id 无效").map(CardId::from_uuid)?;
    let paths = AppPaths::current().map_err(|error| error.to_string())?;
    let mut connection =
        open_connection(&paths.data.join("gla.sqlite3")).map_err(|error| error.to_string())?;
    run_migrations(&mut connection).map_err(|error| error.to_string())?;
    drop(connection);
    uncollect_vocabulary(&paths.data.join("gla.sqlite3"), card_id, Timestamp::now())
        .map_err(collection_error_message)
}

/// Startup hook: removes orphan media left by collections whose SQLite
/// transaction failed after the crop was promoted. Best effort — a failure
/// must not block app startup.
pub(crate) fn reconcile_media_on_startup(paths: &AppPaths) {
    match gla_application::reconcile_orphan_media(&paths.data, &paths.data.join("gla.sqlite3")) {
        Ok(report) if report.removed_orphans > 0 || report.removed_temporary > 0 => {
            eprintln!(
                "gla: media reconciliation removed {} orphan and {} temporary files",
                report.removed_orphans, report.removed_temporary
            );
        }
        Ok(_) => {}
        Err(error) => eprintln!("gla: media reconciliation failed: {error}"),
    }
    expire_retained_crops(paths);
}

/// Bounded cleanup of retained crops older than the one-day collection
/// window. Runs at startup and when a reader session starts (the periodic
/// point); best effort in both places.
pub(crate) fn expire_retained_crops(paths: &AppPaths) {
    match RetainedCropCache::new(&paths.cache).cleanup_expired(
        std::time::SystemTime::now(),
        gla_application::RETAINED_CROP_MAXIMUM_AGE,
        gla_application::RETAINED_CROP_CLEANUP_MAXIMUM_ENTRIES,
    ) {
        Ok(report) if report.removed > 0 => {
            eprintln!("gla: expired {} retained crops", report.removed);
        }
        Ok(_) => {}
        Err(error) => eprintln!("gla: retained crop cleanup failed: {error}"),
    }
}

fn parse_uuid(value: &str, message: &str) -> Result<Uuid, String> {
    Uuid::parse_str(value).map_err(|_| message.to_owned())
}

const fn outcome_name(outcome: gla_application::CollectionOutcome) -> &'static str {
    match outcome {
        gla_application::CollectionOutcome::Created => "created",
        gla_application::CollectionOutcome::Restored => "restored",
        gla_application::CollectionOutcome::ExampleAdded => "example_added",
        gla_application::CollectionOutcome::AlreadyCollected => "already_collected",
    }
}

fn collection_error_message(error: CollectionError) -> String {
    match error {
        CollectionError::TokenNotFound => "所选 token 已失效，请重新分析当前文本".to_owned(),
        CollectionError::RevisionMismatch => {
            "所选 token 已不属于当前文本修订，请重新分析并查询".to_owned()
        }
        CollectionError::StaleDictionary => "词典版本已更新，请重新查询该词条".to_owned(),
        CollectionError::DictionaryUnavailable => "无法读取词典索引，请重新安装语言资源".to_owned(),
        CollectionError::StaleSense => "所选词典义项已不存在，请重新查询并选择".to_owned(),
        CollectionError::EmptyLemma => "词元不能为空".to_owned(),
        CollectionError::CardNotFound => "卡片不存在或已被移除".to_owned(),
        technical => technical.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outcome_names_are_stable_for_the_dart_state_machine() {
        assert_eq!(
            outcome_name(gla_application::CollectionOutcome::Created),
            "created"
        );
        assert_eq!(
            outcome_name(gla_application::CollectionOutcome::Restored),
            "restored"
        );
        assert_eq!(
            outcome_name(gla_application::CollectionOutcome::ExampleAdded),
            "example_added"
        );
        assert_eq!(
            outcome_name(gla_application::CollectionOutcome::AlreadyCollected),
            "already_collected"
        );
    }

    #[test]
    fn user_actionable_collection_errors_are_localized() {
        assert_eq!(
            collection_error_message(CollectionError::StaleSense),
            "所选词典义项已不存在，请重新查询并选择"
        );
        assert_eq!(
            collection_error_message(CollectionError::EmptyLemma),
            "词元不能为空"
        );
    }
}
