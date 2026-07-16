use serde::Serialize;

use crate::{
    DictionaryEntryId, DomainError, ExampleId, LexemeNoteId, LexemeSenseId, Timestamp,
    UtteranceRevisionId,
};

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
    use super::LexemeNote;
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
}
