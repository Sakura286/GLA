use std::path::Path;

use gla_dictionary::DictionaryIndex;
use gla_domain::{
    CardId, ExampleId, LexemeNoteId, LexemeSenseId, Timestamp, TokenId, UtteranceRevisionId,
};
use thiserror::Error;

use crate::retained_crop::PromotedCrop;

#[derive(Debug, Error)]
pub enum CollectionInputError {
    #[error("cannot validate collection input: {0}")]
    Storage(#[from] gla_storage_sqlite::StorageError),
    #[error("the selected token is no longer available; reanalyze the current text")]
    TokenNotFound,
    #[error(
        "the selected token no longer belongs to the requested text revision; reanalyze and look up again"
    )]
    RevisionMismatch,
}

pub fn validate_collection_token_revision(
    database_path: &Path,
    token_id: TokenId,
    revision_id: UtteranceRevisionId,
) -> Result<(), CollectionInputError> {
    let connection = gla_storage_sqlite::open_connection(database_path)?;
    match gla_storage_sqlite::SqliteTokenRepository::revision_id_for(&connection, token_id)? {
        Some(actual_revision_id) if actual_revision_id == revision_id => Ok(()),
        Some(_) => Err(CollectionInputError::RevisionMismatch),
        None => Err(CollectionInputError::TokenNotFound),
    }
}

#[derive(Debug, Error)]
pub enum CollectionError {
    #[error("cannot persist collection: {0}")]
    Storage(#[from] gla_storage_sqlite::StorageError),
    #[error("collection snapshot is invalid: {0}")]
    Domain(#[from] gla_domain::DomainError),
    #[error("the selected token is no longer available; reanalyze the current text")]
    TokenNotFound,
    #[error(
        "the selected token no longer belongs to the requested text revision; reanalyze and look up again"
    )]
    RevisionMismatch,
    #[error(
        "the requested dictionary version is no longer installed; reopen the dictionary lookup"
    )]
    StaleDictionary,
    #[error("the dictionary index cannot be read; reinstall language resources")]
    DictionaryUnavailable,
    #[error("the selected dictionary sense no longer exists; look up and select the sense again")]
    StaleSense,
    #[error("confirmed lemma must not be empty")]
    EmptyLemma,
    #[error("the requested card does not exist")]
    CardNotFound,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CollectionOutcome {
    Created,
    Restored,
    ExampleAdded,
    AlreadyCollected,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollectionResult {
    pub outcome: CollectionOutcome,
    pub note_id: LexemeNoteId,
    pub sense_id: LexemeSenseId,
    pub card_id: CardId,
    pub example_id: ExampleId,
    pub media_attached: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollectionRequest {
    pub token_id: TokenId,
    pub revision_id: UtteranceRevisionId,
    pub dictionary_id: String,
    pub dictionary_version: String,
    pub entry_key: String,
    pub sense_ordinal: u32,
    pub confirmed_lemma: String,
    pub confirmed_reading: String,
    pub user_definition: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DictionarySourceInfo {
    pub source_license: String,
    pub fallback_attribution_url: String,
    pub transform_metadata_json: String,
}

fn user_sense_key(snapshot: &gla_domain::DictionarySenseSnapshot, definition: &str) -> String {
    use sha2::{Digest, Sha256};
    let digest: String = Sha256::digest(definition.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    format!("user:{digest}:{}", snapshot.exact_source_key())
}

pub fn uncollect_vocabulary(
    database_path: &Path,
    card_id: CardId,
    now: Timestamp,
) -> Result<(), CollectionError> {
    let mut connection = gla_storage_sqlite::open_connection(database_path)?;
    match gla_storage_sqlite::SqliteVocabularyCollectionRepository::uncollect(
        &mut connection,
        card_id,
        now,
    ) {
        Ok(()) => Ok(()),
        Err(gla_storage_sqlite::StorageError::Conflict) => Err(CollectionError::CardNotFound),
        Err(error) => Err(CollectionError::Storage(error)),
    }
}

pub fn collect_vocabulary(
    database_path: &Path,
    index: &DictionaryIndex,
    source: &DictionarySourceInfo,
    request: &CollectionRequest,
    crop: Option<&PromotedCrop>,
    now: Timestamp,
) -> Result<CollectionResult, CollectionError> {
    let lemma = request.confirmed_lemma.trim();
    if lemma.is_empty() {
        return Err(CollectionError::EmptyLemma);
    }
    let reading = request.confirmed_reading.trim();
    if index.dictionary_id() != request.dictionary_id
        || index.version() != request.dictionary_version
    {
        return Err(CollectionError::StaleDictionary);
    }
    let resolved = index
        .resolve_sense(&request.entry_key, request.sense_ordinal)
        .map_err(|_| CollectionError::DictionaryUnavailable)?
        .ok_or(CollectionError::StaleSense)?;
    let snapshot = gla_domain::DictionarySenseSnapshot::new(
        request.dictionary_id.clone(),
        request.dictionary_version.clone(),
        request.entry_key.clone(),
        request.sense_ordinal,
        resolved.sense().original_gloss().to_owned(),
        resolved.sense().displayed_gloss().to_owned(),
        index.title().to_owned(),
        source.source_license.clone(),
        resolved
            .attribution_url()
            .unwrap_or(&source.fallback_attribution_url)
            .to_owned(),
        source.transform_metadata_json.clone(),
    )?;
    match validate_collection_token_revision(database_path, request.token_id, request.revision_id) {
        Ok(()) => {}
        Err(CollectionInputError::TokenNotFound) => return Err(CollectionError::TokenNotFound),
        Err(CollectionInputError::RevisionMismatch) => {
            return Err(CollectionError::RevisionMismatch);
        }
        Err(CollectionInputError::Storage(error)) => return Err(CollectionError::Storage(error)),
    }
    let user_sense = request
        .user_definition
        .as_deref()
        .map(str::trim)
        .filter(|definition| {
            !definition.is_empty() && *definition != snapshot.displayed_definition()
        })
        .map(|definition| (user_sense_key(&snapshot, definition), definition));
    let mut connection = gla_storage_sqlite::open_connection(database_path)?;
    let persisted = gla_storage_sqlite::SqliteVocabularyCollectionRepository::persist(
        &mut connection,
        &gla_storage_sqlite::CollectionWrite {
            token_id: request.token_id,
            revision_id: request.revision_id,
            lemma,
            reading,
            snapshot: &snapshot,
            user_sense: user_sense.as_ref().map(|(sense_key, definition)| {
                gla_storage_sqlite::UserSenseWrite {
                    sense_key,
                    definition,
                }
            }),
            card_definition: user_sense.as_ref().map_or_else(
                || snapshot.displayed_definition(),
                |(_, definition)| definition,
            ),
            media_content_hash: crop.map(|crop| crop.content_hash.as_str()),
            created_at: now,
        },
    )?;
    Ok(CollectionResult {
        outcome: match persisted.outcome {
            gla_storage_sqlite::CollectedCardOutcome::Created => CollectionOutcome::Created,
            gla_storage_sqlite::CollectedCardOutcome::Restored => CollectionOutcome::Restored,
            gla_storage_sqlite::CollectedCardOutcome::ExampleAdded => {
                CollectionOutcome::ExampleAdded
            }
            gla_storage_sqlite::CollectedCardOutcome::AlreadyCollected => {
                CollectionOutcome::AlreadyCollected
            }
        },
        note_id: persisted.note_id,
        sense_id: persisted.sense_id,
        card_id: persisted.card_id,
        example_id: persisted.example_id,
        media_attached: persisted.media_asset_id.is_some(),
    })
}
