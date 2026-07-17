use serde::Serialize;

use crate::{
    DictionaryEntryId, DomainError, ExampleId, LexemeNoteId, LexemeSenseId, Timestamp,
    UtteranceRevisionId,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DictionarySenseSnapshot {
    dictionary_id: String,
    dictionary_version: String,
    entry_key: String,
    sense_ordinal: u32,
    original_definition: String,
    displayed_definition: String,
    source_title: String,
    source_license: String,
    attribution_url: String,
    transform_metadata_json: String,
}

impl DictionarySenseSnapshot {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        dictionary_id: String,
        dictionary_version: String,
        entry_key: String,
        sense_ordinal: u32,
        original_definition: String,
        displayed_definition: String,
        source_title: String,
        source_license: String,
        attribution_url: String,
        transform_metadata_json: String,
    ) -> Result<Self, DomainError> {
        for (field, value) in [
            ("dictionary_id", dictionary_id.as_str()),
            ("dictionary_version", dictionary_version.as_str()),
            ("entry_key", entry_key.as_str()),
            ("original_definition", original_definition.as_str()),
            ("displayed_definition", displayed_definition.as_str()),
            ("source_title", source_title.as_str()),
            ("source_license", source_license.as_str()),
            ("attribution_url", attribution_url.as_str()),
            ("transform_metadata_json", transform_metadata_json.as_str()),
        ] {
            if value.is_empty() {
                return Err(DomainError::EmptyField { field });
            }
        }
        Ok(Self {
            dictionary_id,
            dictionary_version,
            entry_key,
            sense_ordinal,
            original_definition,
            displayed_definition,
            source_title,
            source_license,
            attribution_url,
            transform_metadata_json,
        })
    }

    pub fn exact_source_key(&self) -> String {
        format!(
            "source:{}:{}:{}:{}",
            self.dictionary_id,
            self.entry_key.len(),
            self.entry_key,
            self.sense_ordinal
        )
    }

    pub fn dictionary_id(&self) -> &str {
        &self.dictionary_id
    }
    pub fn dictionary_version(&self) -> &str {
        &self.dictionary_version
    }
    pub fn entry_key(&self) -> &str {
        &self.entry_key
    }
    pub const fn sense_ordinal(&self) -> u32 {
        self.sense_ordinal
    }
    pub fn original_definition(&self) -> &str {
        &self.original_definition
    }
    pub fn displayed_definition(&self) -> &str {
        &self.displayed_definition
    }
    pub fn source_title(&self) -> &str {
        &self.source_title
    }
    pub fn source_license(&self) -> &str {
        &self.source_license
    }
    pub fn attribution_url(&self) -> &str {
        &self.attribution_url
    }
    pub fn transform_metadata_json(&self) -> &str {
        &self.transform_metadata_json
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LexemeNote {
    id: LexemeNoteId,
    lemma: String,
    reading: String,
    created_at: Timestamp,
}

impl LexemeNote {
    pub fn new(
        id: LexemeNoteId,
        lemma: String,
        reading: String,
        created_at: Timestamp,
    ) -> Result<Self, DomainError> {
        if lemma.is_empty() {
            return Err(DomainError::EmptyField { field: "lemma" });
        }
        Ok(Self {
            id,
            lemma,
            reading,
            created_at,
        })
    }

    pub const fn id(&self) -> LexemeNoteId {
        self.id
    }

    pub fn lemma(&self) -> &str {
        &self.lemma
    }

    pub fn reading(&self) -> &str {
        &self.reading
    }

    pub const fn created_at(&self) -> Timestamp {
        self.created_at
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LexemeSense {
    id: LexemeSenseId,
    lexeme_note_id: LexemeNoteId,
    sense_label: String,
    dictionary_entry_id: Option<DictionaryEntryId>,
    definition_snapshot: String,
    created_at: Timestamp,
}

impl LexemeSense {
    pub fn new(
        id: LexemeSenseId,
        lexeme_note_id: LexemeNoteId,
        sense_label: String,
        dictionary_entry_id: Option<DictionaryEntryId>,
        definition_snapshot: String,
        created_at: Timestamp,
    ) -> Result<Self, DomainError> {
        if definition_snapshot.is_empty() {
            return Err(DomainError::EmptyField {
                field: "definition_snapshot",
            });
        }
        Ok(Self {
            id,
            lexeme_note_id,
            sense_label,
            dictionary_entry_id,
            definition_snapshot,
            created_at,
        })
    }

    pub const fn id(&self) -> LexemeSenseId {
        self.id
    }

    pub const fn lexeme_note_id(&self) -> LexemeNoteId {
        self.lexeme_note_id
    }

    pub fn sense_label(&self) -> &str {
        &self.sense_label
    }

    pub const fn dictionary_entry_id(&self) -> Option<DictionaryEntryId> {
        self.dictionary_entry_id
    }

    pub fn definition_snapshot(&self) -> &str {
        &self.definition_snapshot
    }

    pub const fn created_at(&self) -> Timestamp {
        self.created_at
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Example {
    id: ExampleId,
    lexeme_note_id: LexemeNoteId,
    revision_id: UtteranceRevisionId,
    created_at: Timestamp,
}

impl Example {
    pub const fn new(
        id: ExampleId,
        lexeme_note_id: LexemeNoteId,
        revision_id: UtteranceRevisionId,
        created_at: Timestamp,
    ) -> Self {
        Self {
            id,
            lexeme_note_id,
            revision_id,
            created_at,
        }
    }

    pub const fn id(&self) -> ExampleId {
        self.id
    }

    pub const fn lexeme_note_id(&self) -> LexemeNoteId {
        self.lexeme_note_id
    }

    pub const fn revision_id(&self) -> UtteranceRevisionId {
        self.revision_id
    }

    pub const fn created_at(&self) -> Timestamp {
        self.created_at
    }
}

#[cfg(test)]
mod tests {
    use super::{DictionarySenseSnapshot, LexemeNote};
    use crate::{DomainError, LexemeNoteId, Timestamp};

    #[test]
    fn unknown_reading_is_empty_but_lemma_must_not_be_empty() {
        let now = Timestamp::now();
        assert!(LexemeNote::new(LexemeNoteId::new(), "猫".into(), "".into(), now).is_ok());
        assert_eq!(
            LexemeNote::new(LexemeNoteId::new(), "".into(), "ねこ".into(), now),
            Err(DomainError::EmptyField { field: "lemma" })
        );
    }

    fn snapshot(version: &str, entry_key: &str, ordinal: u32) -> DictionarySenseSnapshot {
        DictionarySenseSnapshot::new(
            "dict-ja-zh-wiktionary".into(),
            version.into(),
            entry_key.into(),
            ordinal,
            "學習".into(),
            "学习".into(),
            "fixture".into(),
            "CC-BY-SA-4.0".into(),
            "https://example.invalid/entry".into(),
            "{}".into(),
        )
        .unwrap()
    }

    #[test]
    fn exact_source_identity_excludes_version_but_includes_entry_and_ordinal() {
        let dictionary_id = "dict-ja-zh-wiktionary";
        let make = |version: &str, entry: &str, ordinal: u32| {
            DictionarySenseSnapshot::new(
                dictionary_id.into(),
                version.into(),
                entry.into(),
                ordinal,
                "學習".into(),
                "学习".into(),
                "fixture".into(),
                "CC-BY-SA-4.0".into(),
                "https://example.invalid/entry".into(),
                "{}".into(),
            )
            .unwrap()
        };

        assert_eq!(
            make("v1", "entry", 0).exact_source_key(),
            make("v2", "entry", 0).exact_source_key()
        );
        assert_ne!(
            make("v1", "entry", 0).exact_source_key(),
            make("v1", "entry", 1).exact_source_key()
        );
        assert_ne!(
            make("v1", "entry", 0).exact_source_key(),
            DictionarySenseSnapshot::new(
                "another-dictionary".into(),
                "v1".into(),
                "entry".into(),
                0,
                "學習".into(),
                "学习".into(),
                "fixture".into(),
                "CC-BY-SA-4.0".into(),
                "https://example.invalid/entry".into(),
                "{}".into(),
            )
            .unwrap()
            .exact_source_key()
        );
    }

    #[test]
    fn dictionary_snapshot_rejects_empty_provenance() {
        assert_eq!(
            DictionarySenseSnapshot::new(
                "dict-ja-zh-wiktionary".into(),
                "v1".into(),
                "entry".into(),
                0,
                "".into(),
                "学习".into(),
                "fixture".into(),
                "CC-BY-SA-4.0".into(),
                "https://example.invalid/entry".into(),
                "{}".into(),
            ),
            Err(DomainError::EmptyField {
                field: "original_definition"
            })
        );
        let _ = snapshot("v1", "entry", 0);
    }
}
