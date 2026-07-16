use serde::Serialize;

use crate::{DomainError, Timestamp, UserReadingOverrideId};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UserReadingOverride {
    id: UserReadingOverrideId,
    surface: String,
    lemma: Option<String>,
    reading: String,
    created_at: Timestamp,
}

impl UserReadingOverride {
    pub fn new(
        id: UserReadingOverrideId,
        surface: String,
        lemma: Option<String>,
        reading: String,
        created_at: Timestamp,
    ) -> Result<Self, DomainError> {
        if surface.is_empty() {
            return Err(DomainError::EmptyField { field: "surface" });
        }
        if reading.is_empty() {
            return Err(DomainError::EmptyField { field: "reading" });
        }
        if lemma.as_deref() == Some("") {
            return Err(DomainError::EmptyField { field: "lemma" });
        }
        Ok(Self {
            id,
            surface,
            lemma,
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
    pub fn lemma(&self) -> Option<&str> {
        self.lemma.as_deref()
    }
    pub fn reading(&self) -> &str {
        &self.reading
    }
    pub const fn created_at(&self) -> Timestamp {
        self.created_at
    }
}

#[cfg(test)]
mod tests {
    use super::UserReadingOverride;
    use crate::{Timestamp, UserReadingOverrideId};

    #[test]
    fn override_key_is_surface_plus_optional_lemma() {
        let value = UserReadingOverride::new(
            UserReadingOverrideId::new(),
            "今日".into(),
            Some("今日".into()),
            "きょう".into(),
            Timestamp::now(),
        )
        .unwrap();
        assert_eq!(value.lemma(), Some("今日"));
    }
}
