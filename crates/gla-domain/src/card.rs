use serde::Serialize;

use crate::{CardId, DomainError, LexemeSenseId, MediaAssetId, Timestamp};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CardType {
    Recognition,
}

impl CardType {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Recognition => "recognition",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Card {
    id: CardId,
    lexeme_sense_id: LexemeSenseId,
    card_type: CardType,
    definition_snapshot: String,
    media_asset_id: Option<MediaAssetId>,
    created_at: Timestamp,
    deleted_at: Option<Timestamp>,
}

impl Card {
    pub fn new(
        id: CardId,
        lexeme_sense_id: LexemeSenseId,
        card_type: CardType,
        definition_snapshot: String,
        media_asset_id: Option<MediaAssetId>,
        created_at: Timestamp,
        deleted_at: Option<Timestamp>,
    ) -> Result<Self, DomainError> {
        if definition_snapshot.is_empty() {
            return Err(DomainError::EmptyField {
                field: "definition_snapshot",
            });
        }
        Ok(Self {
            id,
            lexeme_sense_id,
            card_type,
            definition_snapshot,
            media_asset_id,
            created_at,
            deleted_at,
        })
    }

    pub const fn id(&self) -> CardId {
        self.id
    }
    pub const fn lexeme_sense_id(&self) -> LexemeSenseId {
        self.lexeme_sense_id
    }
    pub const fn card_type(&self) -> CardType {
        self.card_type
    }
    pub fn definition_snapshot(&self) -> &str {
        &self.definition_snapshot
    }
    pub const fn media_asset_id(&self) -> Option<MediaAssetId> {
        self.media_asset_id
    }
    pub const fn created_at(&self) -> Timestamp {
        self.created_at
    }
    pub const fn deleted_at(&self) -> Option<Timestamp> {
        self.deleted_at
    }
}
