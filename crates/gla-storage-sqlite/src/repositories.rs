use gla_domain::{
    AiProviderId, AiUsage, AnalysisRun, CaptureSessionId, Card, CardId, CardType,
    DictionarySenseSnapshot, Example, ExampleId, LexemeNote, LexemeNoteId, LexemeSense,
    LexemeSenseId, MediaAsset, MediaAssetId, ReviewStateId, Timestamp, Token, TokenId, UsageSource,
    Utterance, UtteranceId, UtteranceRevision, UtteranceRevisionId, validate_token_sequence,
};
use rusqlite::{Connection, OptionalExtension, Transaction, params};

use crate::{
    StorageError, begin_write_transaction,
    codec::{parse_timestamp, parse_uuid},
};

fn parse_id<T>(
    value: &str,
    field: &'static str,
    constructor: impl FnOnce(uuid::Uuid) -> T,
) -> Result<T, StorageError> {
    Ok(constructor(parse_uuid(value, field)?))
}

fn i64_from_u64(value: u64) -> Result<i64, StorageError> {
    value
        .try_into()
        .map_err(|_| StorageError::NumericOutOfRange)
}

pub struct SqliteUtteranceRepository;

impl SqliteUtteranceRepository {
    pub fn create(
        transaction: &Transaction<'_>,
        utterance: &Utterance,
    ) -> Result<UtteranceRevision, StorageError> {
        transaction.execute(
            "INSERT INTO utterances(id,capture_session_id,original_text,speaker,captured_at) VALUES (?1,?2,?3,?4,?5)",
            params![utterance.id().to_string(), utterance.capture_session_id().to_string(), utterance.original_text(), utterance.speaker(), utterance.captured_at().to_storage_string()],
        )?;
        let revision = UtteranceRevision::initial(
            UtteranceRevisionId::new(),
            utterance.id(),
            utterance.original_text().to_owned(),
            utterance.captured_at(),
        )?;
        Self::insert_revision(transaction, &revision)?;
        Ok(revision)
    }

    fn insert_revision(
        transaction: &Transaction<'_>,
        revision: &UtteranceRevision,
    ) -> Result<(), StorageError> {
        transaction.execute(
            "INSERT INTO utterance_revisions(id,utterance_id,revision_number,corrected_text,reason,created_at) VALUES (?1,?2,?3,?4,?5,?6)",
            params![revision.id().to_string(), revision.utterance_id().to_string(), i64::from(revision.revision_number()), revision.corrected_text(), revision.reason(), revision.created_at().to_storage_string()],
        )?;
        Ok(())
    }

    pub fn append_revision(
        connection: &mut Connection,
        utterance_id: UtteranceId,
        corrected_text: String,
        reason: String,
        created_at: Timestamp,
    ) -> Result<UtteranceRevision, StorageError> {
        let transaction = begin_write_transaction(connection)?;
        let current: Option<i64> = transaction.query_row(
            "SELECT MAX(revision_number) FROM utterance_revisions WHERE utterance_id=?1",
            [utterance_id.to_string()],
            |row| row.get(0),
        )?;
        let next: u32 = current
            .unwrap_or(-1)
            .checked_add(1)
            .and_then(|value| value.try_into().ok())
            .ok_or(StorageError::NumericOutOfRange)?;
        let revision = UtteranceRevision::new(
            UtteranceRevisionId::new(),
            utterance_id,
            next,
            corrected_text,
            reason,
            created_at,
        )?;
        Self::insert_revision(&transaction, &revision)?;
        transaction.commit()?;
        Ok(revision)
    }

    pub fn current_revision(
        connection: &Connection,
        utterance_id: UtteranceId,
    ) -> Result<Option<UtteranceRevision>, StorageError> {
        let row = connection
            .query_row(
                "SELECT id,revision_number,corrected_text,reason,created_at
                 FROM utterance_revisions
                 WHERE utterance_id=?1
                 ORDER BY revision_number DESC
                 LIMIT 1",
                [utterance_id.to_string()],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, i64>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?,
                        row.get::<_, String>(4)?,
                    ))
                },
            )
            .optional()?;
        row.map(|row| {
            UtteranceRevision::new(
                parse_id(
                    &row.0,
                    "utterance_revisions.id",
                    UtteranceRevisionId::from_uuid,
                )?,
                utterance_id,
                row.1
                    .try_into()
                    .map_err(|_| StorageError::NumericOutOfRange)?,
                row.2,
                row.3,
                parse_timestamp(&row.4, "utterance_revisions.created_at")?,
            )
            .map_err(Into::into)
        })
        .transpose()
    }
}

pub struct SqliteLexemeRepository;

impl SqliteLexemeRepository {
    pub fn find_or_create_note(
        transaction: &Transaction<'_>,
        lemma: &str,
        reading: &str,
        created_at: Timestamp,
    ) -> Result<LexemeNote, StorageError> {
        if let Some(row) = transaction
            .query_row(
                "SELECT id,created_at FROM lexeme_notes WHERE lemma=?1 AND reading=?2",
                params![lemma, reading],
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
            )
            .optional()?
        {
            return LexemeNote::new(
                parse_id(&row.0, "lexeme_notes.id", LexemeNoteId::from_uuid)?,
                lemma.to_owned(),
                reading.to_owned(),
                parse_timestamp(&row.1, "lexeme_notes.created_at")?,
            )
            .map_err(Into::into);
        }
        let note = LexemeNote::new(
            LexemeNoteId::new(),
            lemma.to_owned(),
            reading.to_owned(),
            created_at,
        )?;
        transaction.execute(
            "INSERT INTO lexeme_notes(id,lemma,reading,created_at) VALUES (?1,?2,?3,?4)",
            params![
                note.id().to_string(),
                note.lemma(),
                note.reading(),
                note.created_at().to_storage_string()
            ],
        )?;
        Ok(note)
    }

    pub fn find_or_create_sense(
        transaction: &Transaction<'_>,
        lexeme_note_id: LexemeNoteId,
        sense_label: &str,
        definition_snapshot: &str,
        created_at: Timestamp,
    ) -> Result<LexemeSense, StorageError> {
        if let Some(row) = transaction.query_row(
            "SELECT id,dictionary_entry_id,definition_snapshot,created_at FROM lexeme_senses WHERE lexeme_note_id=?1 AND sense_label=?2",
            params![lexeme_note_id.to_string(), sense_label],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, Option<String>>(1)?, row.get::<_, String>(2)?, row.get::<_, String>(3)?)),
        ).optional()? {
            let dictionary_entry_id = row.1.as_deref().map(|value| parse_id(value, "lexeme_senses.dictionary_entry_id", gla_domain::DictionaryEntryId::from_uuid)).transpose()?;
            return LexemeSense::new(parse_id(&row.0, "lexeme_senses.id", LexemeSenseId::from_uuid)?, lexeme_note_id,
                sense_label.to_owned(), dictionary_entry_id, row.2, parse_timestamp(&row.3, "lexeme_senses.created_at")?).map_err(Into::into);
        }
        let sense = LexemeSense::new(
            LexemeSenseId::new(),
            lexeme_note_id,
            sense_label.to_owned(),
            None,
            definition_snapshot.to_owned(),
            created_at,
        )?;
        transaction.execute(
            "INSERT INTO lexeme_senses(id,lexeme_note_id,sense_label,dictionary_entry_id,definition_snapshot,created_at) VALUES (?1,?2,?3,NULL,?4,?5)",
            params![sense.id().to_string(), sense.lexeme_note_id().to_string(), sense.sense_label(), sense.definition_snapshot(), sense.created_at().to_storage_string()],
        )?;
        Ok(sense)
    }

    pub fn find_or_create_user_sense(
        transaction: &Transaction<'_>,
        lexeme_note_id: LexemeNoteId,
        sense_key: &str,
        definition: &str,
        snapshot: &DictionarySenseSnapshot,
        created_at: Timestamp,
    ) -> Result<LexemeSense, StorageError> {
        if let Some(row) = transaction
            .query_row(
                "SELECT id,definition_snapshot,created_at
                 FROM lexeme_senses
                 WHERE lexeme_note_id=?1 AND sense_key=?2",
                params![lexeme_note_id.to_string(), sense_key],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                    ))
                },
            )
            .optional()?
        {
            return LexemeSense::new(
                parse_id(&row.0, "lexeme_senses.id", LexemeSenseId::from_uuid)?,
                lexeme_note_id,
                sense_key.to_owned(),
                None,
                row.1,
                parse_timestamp(&row.2, "lexeme_senses.created_at")?,
            )
            .map_err(Into::into);
        }
        let sense = LexemeSense::new(
            LexemeSenseId::new(),
            lexeme_note_id,
            sense_key.to_owned(),
            None,
            definition.to_owned(),
            created_at,
        )?;
        transaction.execute(
            "INSERT INTO lexeme_senses(
                 id,lexeme_note_id,sense_label,dictionary_entry_id,definition_snapshot,created_at,
                 sense_key,source_dictionary_id,source_dictionary_version,source_entry_key,
                 source_sense_ordinal,original_definition_snapshot,displayed_definition_snapshot,
                 source_title,source_license,attribution_url,transform_metadata_json,user_modified
             ) VALUES (
                 ?1,?2,?3,NULL,?4,?5,
                 ?3,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,1
             )",
            params![
                sense.id().to_string(),
                sense.lexeme_note_id().to_string(),
                sense.sense_label(),
                sense.definition_snapshot(),
                sense.created_at().to_storage_string(),
                snapshot.dictionary_id(),
                snapshot.dictionary_version(),
                snapshot.entry_key(),
                i64::from(snapshot.sense_ordinal()),
                snapshot.original_definition(),
                snapshot.displayed_definition(),
                snapshot.source_title(),
                snapshot.source_license(),
                snapshot.attribution_url(),
                snapshot.transform_metadata_json(),
            ],
        )?;
        Ok(sense)
    }

    pub fn find_or_create_source_sense(
        transaction: &Transaction<'_>,
        lexeme_note_id: LexemeNoteId,
        snapshot: &DictionarySenseSnapshot,
        created_at: Timestamp,
    ) -> Result<LexemeSense, StorageError> {
        let sense_key = snapshot.exact_source_key();
        if let Some(row) = transaction
            .query_row(
                "SELECT id,definition_snapshot,created_at
                 FROM lexeme_senses
                 WHERE lexeme_note_id=?1 AND sense_key=?2",
                params![lexeme_note_id.to_string(), sense_key],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                    ))
                },
            )
            .optional()?
        {
            return LexemeSense::new(
                parse_id(&row.0, "lexeme_senses.id", LexemeSenseId::from_uuid)?,
                lexeme_note_id,
                sense_key,
                None,
                row.1,
                parse_timestamp(&row.2, "lexeme_senses.created_at")?,
            )
            .map_err(Into::into);
        }
        let sense = LexemeSense::new(
            LexemeSenseId::new(),
            lexeme_note_id,
            sense_key.clone(),
            None,
            snapshot.displayed_definition().to_owned(),
            created_at,
        )?;
        transaction.execute(
            "INSERT INTO lexeme_senses(
                 id,lexeme_note_id,sense_label,dictionary_entry_id,definition_snapshot,created_at,
                 sense_key,source_dictionary_id,source_dictionary_version,source_entry_key,
                 source_sense_ordinal,original_definition_snapshot,displayed_definition_snapshot,
                 source_title,source_license,attribution_url,transform_metadata_json,user_modified
             ) VALUES (
                 ?1,?2,?3,NULL,?4,?5,
                 ?3,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,0
             )",
            params![
                sense.id().to_string(),
                sense.lexeme_note_id().to_string(),
                sense.sense_label(),
                sense.definition_snapshot(),
                sense.created_at().to_storage_string(),
                snapshot.dictionary_id(),
                snapshot.dictionary_version(),
                snapshot.entry_key(),
                i64::from(snapshot.sense_ordinal()),
                snapshot.original_definition(),
                snapshot.displayed_definition(),
                snapshot.source_title(),
                snapshot.source_license(),
                snapshot.attribution_url(),
                snapshot.transform_metadata_json(),
            ],
        )?;
        Ok(sense)
    }
}

pub struct SqliteTokenRepository;

impl SqliteTokenRepository {
    pub fn revision_id_for(
        connection: &Connection,
        token_id: gla_domain::TokenId,
    ) -> Result<Option<UtteranceRevisionId>, StorageError> {
        let revision_id = connection
            .query_row(
                "SELECT a.revision_id
                 FROM tokens t
                 JOIN analysis_runs a ON a.id=t.analysis_run_id
                 WHERE t.id=?1",
                [token_id.to_string()],
                |row| row.get::<_, String>(0),
            )
            .optional()?;
        revision_id
            .as_deref()
            .map(|value| {
                parse_id(
                    value,
                    "analysis_runs.revision_id",
                    UtteranceRevisionId::from_uuid,
                )
            })
            .transpose()
    }

    pub fn create(transaction: &Transaction<'_>, token: &Token) -> Result<(), StorageError> {
        let text: String = transaction.query_row(
            "SELECT r.corrected_text FROM analysis_runs a JOIN utterance_revisions r ON r.id=a.revision_id WHERE a.id=?1",
            [token.analysis_run_id().to_string()], |row| row.get(0),
        )?;
        token.validate_against(&text)?;
        transaction.execute(
            "INSERT INTO tokens(id,analysis_run_id,surface,lemma,reading_katakana,reading_hiragana,part_of_speech,conjugation,source_range_start,source_range_end,furigana_segments,ordinal,alignment_uncertain)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13)",
            params![token.id().to_string(), token.analysis_run_id().to_string(), token.surface(), token.lemma(),
                token.reading_katakana(), token.reading_hiragana(), serde_json::to_string(token.part_of_speech())?,
                token.conjugation(), i64::try_from(token.source_range().start()).map_err(|_| StorageError::NumericOutOfRange)?,
                i64::try_from(token.source_range().end()).map_err(|_| StorageError::NumericOutOfRange)?,
                serde_json::to_string(token.furigana_segments())?,
                i64::try_from(token.ordinal()).map_err(|_| StorageError::NumericOutOfRange)?,
                if token.alignment_uncertain() { 1 } else { 0 }],
        )?;
        Ok(())
    }
}

pub struct SqliteCompleteAnalysisRepository;

impl SqliteCompleteAnalysisRepository {
    pub fn record(
        connection: &mut Connection,
        analysis: &AnalysisRun,
        tokens: &[Token],
    ) -> Result<(), StorageError> {
        let text: String = connection.query_row(
            "SELECT corrected_text FROM utterance_revisions WHERE id=?1",
            [analysis.revision_id().to_string()],
            |row| row.get(0),
        )?;
        validate_token_sequence(&text, tokens)?;
        let transaction = begin_write_transaction(connection)?;
        crate::SqliteAnalysisRepository::create(&transaction, analysis)?;
        for token in tokens {
            SqliteTokenRepository::create(&transaction, token)?;
        }
        transaction.commit()?;
        Ok(())
    }
}

/// Presentation snapshot for one active card: the note lemma/reading, the
/// card's definition snapshot, provenance kept for attribution, and the
/// optional primary-example sentence, game, speaker and crop path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardPresentation {
    pub lemma: String,
    pub reading: String,
    pub definition: String,
    pub user_modified: bool,
    pub source_title: Option<String>,
    pub source_license: Option<String>,
    pub attribution_url: Option<String>,
    pub sentence: Option<String>,
    pub game_title: Option<String>,
    pub speaker: Option<String>,
    pub media_relative_path: Option<String>,
}

pub struct SqliteCardRepository;

impl SqliteCardRepository {
    pub fn set_primary_example_if_missing(
        transaction: &Transaction<'_>,
        card_id: CardId,
        example_id: gla_domain::ExampleId,
        media_asset_id: Option<gla_domain::MediaAssetId>,
    ) -> Result<(), StorageError> {
        let matching_note: bool = transaction.query_row(
            "SELECT EXISTS(
                 SELECT 1
                 FROM cards c
                 JOIN lexeme_senses s ON s.id=c.lexeme_sense_id
                 JOIN examples e ON e.lexeme_note_id=s.lexeme_note_id
                 WHERE c.id=?1 AND e.id=?2
             )",
            params![card_id.to_string(), example_id.to_string()],
            |row| row.get(0),
        )?;
        if !matching_note {
            return Err(StorageError::Conflict);
        }
        transaction.execute(
            "UPDATE cards
             SET media_asset_id=CASE
                     WHEN primary_example_id IS NULL THEN COALESCE(media_asset_id, ?3)
                     ELSE media_asset_id
                 END,
                 primary_example_id=COALESCE(primary_example_id, ?2)
             WHERE id=?1",
            params![
                card_id.to_string(),
                example_id.to_string(),
                media_asset_id.map(|id| id.to_string()),
            ],
        )?;
        Ok(())
    }

    pub fn collect(
        transaction: &Transaction<'_>,
        lexeme_sense_id: LexemeSenseId,
        card_type: CardType,
        definition_snapshot: &str,
        created_at: Timestamp,
    ) -> Result<Card, StorageError> {
        let existing: Option<String> = transaction
            .query_row(
                "SELECT id FROM cards WHERE lexeme_sense_id=?1 AND card_type=?2",
                params![lexeme_sense_id.to_string(), card_type.as_str()],
                |row| row.get(0),
            )
            .optional()?;
        let card_id = if let Some(id) = existing {
            transaction.execute(
                "UPDATE cards SET deleted_at=NULL WHERE id=?1",
                [id.as_str()],
            )?;
            parse_id(&id, "cards.id", CardId::from_uuid)?
        } else {
            let id = CardId::new();
            transaction.execute(
                "INSERT INTO cards(id,lexeme_sense_id,card_type,definition_snapshot,media_asset_id,created_at,deleted_at) VALUES (?1,?2,?3,?4,NULL,?5,NULL)",
                params![id.to_string(), lexeme_sense_id.to_string(), card_type.as_str(), definition_snapshot, created_at.to_storage_string()],
            )?;
            id
        };
        transaction.execute(
            "INSERT INTO review_states(
                 id,card_id,scheduler_config_id,state_revision,last_reviewed_at,
                 due_at,stability,difficulty,elapsed_days,scheduled_days,
                 review_count,lapse_count,updated_at
             )
             SELECT ?1,?2,active_scheduler_config_id,0,NULL,?3,NULL,NULL,0,0,0,0,?3
             FROM review_settings
             WHERE id=1
               AND NOT EXISTS (SELECT 1 FROM review_states WHERE card_id=?2)",
            params![
                ReviewStateId::new().to_string(),
                card_id.to_string(),
                created_at.to_storage_string(),
            ],
        )?;
        Self::get_by_id(transaction, card_id, true)?.ok_or(StorageError::Conflict)
    }

    pub fn soft_delete(
        transaction: &Transaction<'_>,
        card_id: CardId,
        deleted_at: Timestamp,
    ) -> Result<(), StorageError> {
        let changed = transaction.execute(
            "UPDATE cards SET deleted_at=?2 WHERE id=?1",
            params![card_id.to_string(), deleted_at.to_storage_string()],
        )?;
        if changed == 1 {
            Ok(())
        } else {
            Err(StorageError::Conflict)
        }
    }

    pub fn get_active(
        connection: &Connection,
        card_id: CardId,
    ) -> Result<Option<Card>, StorageError> {
        Self::get_by_id(connection, card_id, false)
    }

    /// Loads everything the review UI shows for one active card. Snapshot
    /// columns keep the card reviewable after a dictionary removal or upgrade;
    /// the example sentence, game, speaker and media are optional because
    /// legacy cards may lack a primary example or crop.
    pub fn presentation(
        connection: &Connection,
        card_id: CardId,
    ) -> Result<Option<CardPresentation>, StorageError> {
        connection
            .query_row(
                "SELECT n.lemma,n.reading,c.definition_snapshot,s.user_modified,
                        s.source_title,s.source_license,s.attribution_url,
                        r.corrected_text,g.title,u.speaker,m.relative_path
                 FROM cards c
                 JOIN lexeme_senses s ON s.id = c.lexeme_sense_id
                 JOIN lexeme_notes n ON n.id = s.lexeme_note_id
                 LEFT JOIN examples e ON e.id = c.primary_example_id
                 LEFT JOIN utterance_revisions r ON r.id = e.revision_id
                 LEFT JOIN utterances u ON u.id = r.utterance_id
                 LEFT JOIN capture_sessions cs ON cs.id = u.capture_session_id
                 LEFT JOIN games g ON g.id = cs.game_id
                 LEFT JOIN media_assets m ON m.id = c.media_asset_id
                 WHERE c.id = ?1 AND c.deleted_at IS NULL",
                [card_id.to_string()],
                |row| {
                    Ok(CardPresentation {
                        lemma: row.get(0)?,
                        reading: row.get(1)?,
                        definition: row.get(2)?,
                        user_modified: row.get(3)?,
                        source_title: row.get(4)?,
                        source_license: row.get(5)?,
                        attribution_url: row.get(6)?,
                        sentence: row.get(7)?,
                        game_title: row.get(8)?,
                        speaker: row.get(9)?,
                        media_relative_path: row.get(10)?,
                    })
                },
            )
            .optional()
            .map_err(Into::into)
    }

    fn get_by_id(
        connection: &Connection,
        card_id: CardId,
        include_deleted: bool,
    ) -> Result<Option<Card>, StorageError> {
        let sql = if include_deleted {
            "SELECT lexeme_sense_id,card_type,definition_snapshot,media_asset_id,created_at,deleted_at FROM cards WHERE id=?1"
        } else {
            "SELECT lexeme_sense_id,card_type,definition_snapshot,media_asset_id,created_at,deleted_at FROM cards WHERE id=?1 AND deleted_at IS NULL"
        };
        let row = connection
            .query_row(sql, [card_id.to_string()], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, Option<String>>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, Option<String>>(5)?,
                ))
            })
            .optional()?;
        row.map(|row| {
            let card_type = match row.1.as_str() {
                "recognition" => CardType::Recognition,
                _ => {
                    return Err(StorageError::InvalidStoredValue {
                        field: "cards.card_type",
                        value: row.1,
                    });
                }
            };
            let media = row
                .3
                .as_deref()
                .map(|value| {
                    parse_id(
                        value,
                        "cards.media_asset_id",
                        gla_domain::MediaAssetId::from_uuid,
                    )
                })
                .transpose()?;
            let deleted = row
                .5
                .as_deref()
                .map(|value| parse_timestamp(value, "cards.deleted_at"))
                .transpose()?;
            Card::new(
                card_id,
                parse_id(&row.0, "cards.lexeme_sense_id", LexemeSenseId::from_uuid)?,
                card_type,
                row.2,
                media,
                parse_timestamp(&row.4, "cards.created_at")?,
                deleted,
            )
            .map_err(Into::into)
        })
        .transpose()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CollectedCardOutcome {
    Created,
    Restored,
    ExampleAdded,
    AlreadyCollected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UserSenseWrite<'a> {
    pub sense_key: &'a str,
    pub definition: &'a str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollectionWrite<'a> {
    pub token_id: TokenId,
    pub revision_id: UtteranceRevisionId,
    pub lemma: &'a str,
    pub reading: &'a str,
    pub snapshot: &'a DictionarySenseSnapshot,
    pub user_sense: Option<UserSenseWrite<'a>>,
    pub card_definition: &'a str,
    pub media_content_hash: Option<&'a str>,
    pub created_at: Timestamp,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersistedCollection {
    pub outcome: CollectedCardOutcome,
    pub note_id: LexemeNoteId,
    pub sense_id: LexemeSenseId,
    pub card_id: CardId,
    pub example_id: ExampleId,
    pub media_asset_id: Option<MediaAssetId>,
}

pub struct SqliteVocabularyCollectionRepository;

impl SqliteVocabularyCollectionRepository {
    pub fn persist(
        connection: &mut Connection,
        write: &CollectionWrite<'_>,
    ) -> Result<PersistedCollection, StorageError> {
        let transaction = begin_write_transaction(connection)?;
        let note = SqliteLexemeRepository::find_or_create_note(
            &transaction,
            write.lemma,
            write.reading,
            write.created_at,
        )?;
        let sense = match write.user_sense {
            Some(user_sense) => SqliteLexemeRepository::find_or_create_user_sense(
                &transaction,
                note.id(),
                user_sense.sense_key,
                user_sense.definition,
                write.snapshot,
                write.created_at,
            )?,
            None => SqliteLexemeRepository::find_or_create_source_sense(
                &transaction,
                note.id(),
                write.snapshot,
                write.created_at,
            )?,
        };
        let card_before: Option<Option<String>> = transaction
            .query_row(
                "SELECT deleted_at FROM cards WHERE lexeme_sense_id=?1 AND card_type=?2",
                params![sense.id().to_string(), CardType::Recognition.as_str()],
                |row| row.get(0),
            )
            .optional()?;
        let card = SqliteCardRepository::collect(
            &transaction,
            sense.id(),
            CardType::Recognition,
            write.card_definition,
            write.created_at,
        )?;
        let existing_example: Option<String> = transaction
            .query_row(
                "SELECT id FROM examples WHERE lexeme_note_id=?1 AND revision_id=?2",
                params![note.id().to_string(), write.revision_id.to_string()],
                |row| row.get(0),
            )
            .optional()?;
        let (example_id, example_created, media_asset_id) = if let Some(id) = existing_example {
            (
                parse_id(&id, "examples.id", ExampleId::from_uuid)?,
                false,
                None,
            )
        } else {
            let media_asset_id = write
                .media_content_hash
                .map(|hash| Self::find_or_create_media(&transaction, hash, write.created_at))
                .transpose()?;
            let example = Example::new(
                ExampleId::new(),
                note.id(),
                write.revision_id,
                write.created_at,
            );
            crate::SqliteExampleRepository::add_collected(
                &transaction,
                &example,
                Some(write.token_id),
                media_asset_id,
            )?;
            (example.id(), true, media_asset_id)
        };
        SqliteCardRepository::set_primary_example_if_missing(
            &transaction,
            card.id(),
            example_id,
            media_asset_id,
        )?;
        let outcome = match card_before {
            None => CollectedCardOutcome::Created,
            Some(Some(_)) => CollectedCardOutcome::Restored,
            Some(None) if example_created => CollectedCardOutcome::ExampleAdded,
            Some(None) => CollectedCardOutcome::AlreadyCollected,
        };
        transaction.commit().map_err(StorageError::from_sqlite)?;
        Ok(PersistedCollection {
            outcome,
            note_id: note.id(),
            sense_id: sense.id(),
            card_id: card.id(),
            example_id,
            media_asset_id,
        })
    }

    pub fn uncollect(
        connection: &mut Connection,
        card_id: CardId,
        deleted_at: Timestamp,
    ) -> Result<(), StorageError> {
        let transaction = begin_write_transaction(connection)?;
        SqliteCardRepository::soft_delete(&transaction, card_id, deleted_at)?;
        transaction.commit().map_err(StorageError::from_sqlite)
    }

    /// Returns the oldest active recognition card under the note identity
    /// `lemma + reading`, so the reader can show collected state and target an
    /// uncollect without trusting Flutter-held card ids.
    pub fn find_active_card(
        connection: &Connection,
        lemma: &str,
        reading: &str,
    ) -> Result<Option<CardId>, StorageError> {
        connection
            .query_row(
                "SELECT c.id
                 FROM cards c
                 JOIN lexeme_senses s ON s.id = c.lexeme_sense_id
                 JOIN lexeme_notes n ON n.id = s.lexeme_note_id
                 WHERE n.lemma = ?1 AND n.reading = ?2 AND c.deleted_at IS NULL
                 ORDER BY c.created_at, c.id
                 LIMIT 1",
                params![lemma, reading],
                |row| row.get::<_, String>(0),
            )
            .optional()?
            .map(|id| parse_id(&id, "cards.id", CardId::from_uuid))
            .transpose()
    }

    fn find_or_create_media(
        transaction: &Transaction<'_>,
        content_hash: &str,
        created_at: Timestamp,
    ) -> Result<MediaAssetId, StorageError> {
        if let Some(id) = transaction
            .query_row(
                "SELECT id FROM media_assets WHERE content_hash=?1",
                [content_hash],
                |row| row.get::<_, String>(0),
            )
            .optional()?
        {
            return parse_id(&id, "media_assets.id", MediaAssetId::from_uuid);
        }
        let asset = MediaAsset::new(
            MediaAssetId::new(),
            content_hash.to_owned(),
            format!("media/sha256/{content_hash}.png"),
            "image/png".to_owned(),
            created_at,
        )?;
        crate::SqliteMediaRepository::create(transaction, &asset)?;
        Ok(asset.id())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TokenTotals {
    pub input_tokens: u64,
    pub output_tokens: u64,
}

pub struct SqliteAiRepository;

impl SqliteAiRepository {
    pub fn record_usage(
        transaction: &Transaction<'_>,
        usage: &AiUsage,
    ) -> Result<(), StorageError> {
        let source = match usage.usage_source() {
            UsageSource::Reported => "reported",
            UsageSource::Estimated => "estimated",
        };
        transaction.execute(
            "INSERT INTO ai_usage_ledger(id,ai_request_id,provider_id,model_name,attempt_number,input_tokens,output_tokens,usage_source,estimator_version,created_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
            params![usage.id().to_string(), usage.ai_request_id().to_string(), usage.provider_id().to_string(), usage.model_name(),
                i64::from(usage.attempt_number()), i64_from_u64(usage.input_tokens())?, i64_from_u64(usage.output_tokens())?,
                source, usage.estimator_version(), usage.created_at().to_storage_string()],
        )?;
        Ok(())
    }

    fn totals(
        connection: &Connection,
        sql: &str,
        parameter: Option<String>,
    ) -> Result<TokenTotals, StorageError> {
        let values: (i64, i64) = if let Some(parameter) = parameter {
            connection.query_row(sql, [parameter], |row| Ok((row.get(0)?, row.get(1)?)))?
        } else {
            connection.query_row(sql, [], |row| Ok((row.get(0)?, row.get(1)?)))?
        };
        Ok(TokenTotals {
            input_tokens: values
                .0
                .try_into()
                .map_err(|_| StorageError::NumericOutOfRange)?,
            output_tokens: values
                .1
                .try_into()
                .map_err(|_| StorageError::NumericOutOfRange)?,
        })
    }

    pub fn lifetime_totals(connection: &Connection) -> Result<TokenTotals, StorageError> {
        Self::totals(
            connection,
            "SELECT COALESCE(SUM(input_tokens),0),COALESCE(SUM(output_tokens),0) FROM ai_usage_ledger",
            None,
        )
    }

    pub fn provider_totals(
        connection: &Connection,
        provider_id: AiProviderId,
    ) -> Result<TokenTotals, StorageError> {
        Self::totals(
            connection,
            "SELECT COALESCE(SUM(input_tokens),0),COALESCE(SUM(output_tokens),0) FROM ai_usage_ledger WHERE provider_id=?1",
            Some(provider_id.to_string()),
        )
    }

    pub fn model_totals(
        connection: &Connection,
        model_name: &str,
    ) -> Result<TokenTotals, StorageError> {
        Self::totals(
            connection,
            "SELECT COALESCE(SUM(input_tokens),0),COALESCE(SUM(output_tokens),0) FROM ai_usage_ledger WHERE model_name=?1",
            Some(model_name.to_owned()),
        )
    }

    pub fn session_totals(
        connection: &Connection,
        session_id: CaptureSessionId,
    ) -> Result<TokenTotals, StorageError> {
        Self::totals(connection,
            "SELECT COALESCE(SUM(l.input_tokens),0),COALESCE(SUM(l.output_tokens),0)
             FROM ai_usage_ledger l JOIN ai_requests r ON r.id=l.ai_request_id WHERE r.capture_session_id=?1",
            Some(session_id.to_string()))
    }
}
