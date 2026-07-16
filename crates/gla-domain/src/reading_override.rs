use serde::Serialize;

use crate::{DomainError, Timestamp, UserReadingOverrideId};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UserReadingOverride {
    id: UserReadingOverrideId,
    surface: String,
    reading: String,
    created_at: Timestamp,
}

impl UserReadingOverride {
    pub fn new(
        id: UserReadingOverrideId,
        surface: String,
        reading: String,
        created_at: Timestamp,
    ) -> Result<Self, DomainError> {
        if surface.is_empty() {
            return Err(DomainError::EmptyField { field: "surface" });
        }
        if reading.is_empty() {
            return Err(DomainError::EmptyField { field: "reading" });
        }
        Ok(Self {
            id,
            surface,
            reading,
            created_at,
        })
    }
    pub const fn id(&self) -> UserReadingOverrideId {
        self.id
    }
    pub fn surface(&self) -> &str {
        &self.surface
    }
    pub fn reading(&self) -> &str {
        &self.reading
    }
    pub const fn created_at(&self) -> Timestamp {
        self.created_at
    }
}
