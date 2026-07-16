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
        let valid_hash = content_hash.len() == 64
            && content_hash
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
        let expected_path = format!("media/sha256/{content_hash}.png");
        if !valid_hash || relative_path != expected_path || media_type != "image/png" {
            return Err(DomainError::InvalidMediaAsset);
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

#[cfg(test)]
mod tests {
    use super::MediaAsset;
    use crate::{DomainError, MediaAssetId, Timestamp};

    #[test]
    fn media_asset_requires_sha256_derived_png_identity() {
        let hash = "a".repeat(64);
        assert!(
            MediaAsset::new(
                MediaAssetId::new(),
                hash.clone(),
                format!("media/sha256/{hash}.png"),
                "image/png".into(),
                Timestamp::now(),
            )
            .is_ok()
        );
        assert_eq!(
            MediaAsset::new(
                MediaAssetId::new(),
                "not-a-sha256".into(),
                "media/sha256/not-a-sha256.png".into(),
                "image/png".into(),
                Timestamp::now(),
            ),
            Err(DomainError::InvalidMediaAsset)
        );
        assert_eq!(
            MediaAsset::new(
                MediaAssetId::new(),
                hash,
                "../escape.png".into(),
                "image/png".into(),
                Timestamp::now(),
            ),
            Err(DomainError::InvalidMediaAsset)
        );
    }
}
