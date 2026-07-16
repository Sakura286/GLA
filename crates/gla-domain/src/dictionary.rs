use serde::Serialize;

use crate::{DictionaryEntryId, DictionaryId, DomainError, Timestamp};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Dictionary {
    id: DictionaryId,
    title: String,
    revision: String,
    source_url: String,
    source_language: String,
    target_languages: Vec<String>,
    license_id: String,
    attribution: String,
    format: String,
    checksum: String,
    enabled: bool,
    priority: i64,
    created_at: Timestamp,
}

impl Dictionary {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: DictionaryId,
        title: String,
        revision: String,
        source_url: String,
        source_language: String,
        target_languages: Vec<String>,
        license_id: String,
        attribution: String,
        format: String,
        checksum: String,
        enabled: bool,
        priority: i64,
        created_at: Timestamp,
    ) -> Result<Self, DomainError> {
        for (field, value) in [
            ("title", title.as_str()),
            ("revision", revision.as_str()),
            ("source_url", source_url.as_str()),
            ("source_language", source_language.as_str()),
            ("license_id", license_id.as_str()),
            ("format", format.as_str()),
            ("checksum", checksum.as_str()),
        ] {
            if value.is_empty() {
                return Err(DomainError::EmptyField { field });
            }
        }
        if target_languages.is_empty() {
            return Err(DomainError::EmptyField {
                field: "target_languages",
            });
        }
        Ok(Self {
            id,
            title,
            revision,
            source_url,
            source_language,
            target_languages,
            license_id,
            attribution,
            format,
            checksum,
            enabled,
            priority,
            created_at,
        })
    }

    pub const fn id(&self) -> DictionaryId {
        self.id
    }
    pub fn title(&self) -> &str {
        &self.title
    }
    pub fn revision(&self) -> &str {
        &self.revision
    }
    pub fn source_url(&self) -> &str {
        &self.source_url
    }
    pub fn source_language(&self) -> &str {
        &self.source_language
    }
    pub fn target_languages(&self) -> &[String] {
        &self.target_languages
    }
    pub fn license_id(&self) -> &str {
        &self.license_id
    }
    pub fn attribution(&self) -> &str {
        &self.attribution
    }
    pub fn format(&self) -> &str {
        &self.format
    }
    pub fn checksum(&self) -> &str {
        &self.checksum
    }
    pub const fn enabled(&self) -> bool {
        self.enabled
    }
    pub const fn priority(&self) -> i64 {
        self.priority
    }
    pub const fn created_at(&self) -> Timestamp {
        self.created_at
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DictionaryEntry {
    id: DictionaryEntryId,
    dictionary_id: DictionaryId,
    entry_key: String,
    headwords: Vec<String>,
    readings: Vec<String>,
    senses: Vec<String>,
    raw_payload: Option<String>,
}

impl DictionaryEntry {
    pub fn new(
        id: DictionaryEntryId,
        dictionary_id: DictionaryId,
        entry_key: String,
        headwords: Vec<String>,
        readings: Vec<String>,
        senses: Vec<String>,
        raw_payload: Option<String>,
    ) -> Result<Self, DomainError> {
        if entry_key.is_empty() {
            return Err(DomainError::EmptyField { field: "entry_key" });
        }
        if headwords.is_empty() {
            return Err(DomainError::EmptyField { field: "headwords" });
        }
        Ok(Self {
            id,
            dictionary_id,
            entry_key,
            headwords,
            readings,
            senses,
            raw_payload,
        })
    }
    pub const fn id(&self) -> DictionaryEntryId {
        self.id
    }
    pub const fn dictionary_id(&self) -> DictionaryId {
        self.dictionary_id
    }
    pub fn entry_key(&self) -> &str {
        &self.entry_key
    }
    pub fn headwords(&self) -> &[String] {
        &self.headwords
    }
    pub fn readings(&self) -> &[String] {
        &self.readings
    }
    pub fn senses(&self) -> &[String] {
        &self.senses
    }
    pub fn raw_payload(&self) -> Option<&str> {
        self.raw_payload.as_deref()
    }
}
