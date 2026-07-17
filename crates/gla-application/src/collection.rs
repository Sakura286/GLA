use std::path::Path;

use gla_domain::{TokenId, UtteranceRevisionId};
use thiserror::Error;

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
