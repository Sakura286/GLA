use serde::Serialize;

use crate::{DomainError, MediaAssetId, Timestamp};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MediaAsset {
    id: MediaAssetId,
    content_hash: String,
    relative_path: String,
    media_type: String,
    created_at: Timestamp,
}

impl MediaAsset {
    pub fn new(
        id: MediaAssetId,
        content_hash: String,
        relative_path: String,
        media_type: String,
        created_at: Timestamp,
    ) -> Result<Self, DomainError> {
        for (field, value) in [
            ("content_hash", content_hash.as_str()),
            ("relative_path", relative_path.as_str()),
            ("media_type", media_type.as_str()),
        ] {
            if value.is_empty() {
                return Err(DomainError::EmptyField { field });
            }
        }
        Ok(Self {
            id,
            content_hash,
            relative_path,
            media_type,
            created_at,
        })
    }
    pub const fn id(&self) -> MediaAssetId {
        self.id
    }
    pub fn content_hash(&self) -> &str {
        &self.content_hash
    }
    pub fn relative_path(&self) -> &str {
        &self.relative_path
    }
    pub fn media_type(&self) -> &str {
        &self.media_type
    }
    pub const fn created_at(&self) -> Timestamp {
        self.created_at
    }
}
