use serde::Serialize;

use crate::{CaptureSessionId, DomainError, GameId, GameProfileId, NormalizedRegion, Timestamp};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Game {
    id: GameId,
    title: String,
    platform_identifier: Option<String>,
    created_at: Timestamp,
}

impl Game {
    pub fn new(
        id: GameId,
        title: String,
        platform_identifier: Option<String>,
        created_at: Timestamp,
    ) -> Result<Self, DomainError> {
        if title.is_empty() {
            return Err(DomainError::EmptyField { field: "title" });
        }
        Ok(Self {
            id,
            title,
            platform_identifier,
            created_at,
        })
    }

    pub const fn id(&self) -> GameId {
        self.id
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn platform_identifier(&self) -> Option<&str> {
        self.platform_identifier.as_deref()
    }

    pub const fn created_at(&self) -> Timestamp {
        self.created_at
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GameProfile {
    id: GameProfileId,
    game_id: GameId,
    name: String,
    region: NormalizedRegion,
    created_at: Timestamp,
}

impl GameProfile {
    pub fn new(
        id: GameProfileId,
        game_id: GameId,
        name: String,
        region: NormalizedRegion,
        created_at: Timestamp,
    ) -> Result<Self, DomainError> {
        if name.is_empty() {
            return Err(DomainError::EmptyField { field: "name" });
        }
        Ok(Self {
            id,
            game_id,
            name,
            region,
            created_at,
        })
    }

    pub const fn id(&self) -> GameProfileId {
        self.id
    }

    pub const fn game_id(&self) -> GameId {
        self.game_id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub const fn region(&self) -> NormalizedRegion {
        self.region
    }

    pub const fn created_at(&self) -> Timestamp {
        self.created_at
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CaptureSession {
    id: CaptureSessionId,
    game_id: GameId,
    started_at: Timestamp,
    ended_at: Option<Timestamp>,
}

impl CaptureSession {
    pub const fn new(
        id: CaptureSessionId,
        game_id: GameId,
        started_at: Timestamp,
        ended_at: Option<Timestamp>,
    ) -> Self {
        Self {
            id,
            game_id,
            started_at,
            ended_at,
        }
    }

    pub const fn id(&self) -> CaptureSessionId {
        self.id
    }

    pub const fn game_id(&self) -> GameId {
        self.game_id
    }

    pub const fn started_at(&self) -> Timestamp {
        self.started_at
    }

    pub const fn ended_at(&self) -> Option<Timestamp> {
        self.ended_at
    }
}

#[cfg(test)]
mod tests {
    use super::Game;
    use crate::{DomainError, GameId, Timestamp};

    #[test]
    fn game_title_must_not_be_empty() {
        assert_eq!(
            Game::new(GameId::new(), "".into(), None, Timestamp::now()),
            Err(DomainError::EmptyField { field: "title" })
        );
    }
}
