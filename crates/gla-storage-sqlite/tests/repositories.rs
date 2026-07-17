use gla_domain::{
    AiProviderId, AiRequestId, AiUsage, AiUsageId, AnalysisRun, AnalysisRunId, CaptureSessionId,
    CardId, CardType, DictionarySenseSnapshot, GameId, LexemeNoteId, LexemeSenseId, TextRange,
    Timestamp, Token, TokenId, UsageSource, Utterance, UtteranceId, UtteranceRevisionId,
};
use gla_storage_sqlite::{
    CollectionWrite, SqliteAiRepository, SqliteCardRepository, SqliteCompleteAnalysisRepository,
    SqliteLexemeRepository, SqliteTokenRepository, SqliteUtteranceRepository,
    SqliteVocabularyCollectionRepository, StorageError, TokenTotals, begin_write_transaction,
    open_connection, run_migrations,
};
use rusqlite::Connection;

fn database() -> (tempfile::TempDir, Connection) {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("repos.db");
    let mut connection = open_connection(&path).unwrap();
    run_migrations(&mut connection).unwrap();
    (directory, connection)
}

fn seed_session(connection: &Connection) -> CaptureSessionId {
    let game = GameId::new();
    let session = CaptureSessionId::new();
    connection
        .execute(
            "INSERT INTO games VALUES (?1,'game',NULL,?2)",
            [game.to_string(), Timestamp::now().to_storage_string()],
        )
        .unwrap();
    connection
        .execute(
            "INSERT INTO capture_sessions VALUES (?1,?2,?3,NULL)",
            [
                session.to_string(),
                game.to_string(),
                Timestamp::now().to_storage_string(),
            ],
        )
        .unwrap();
    session
}

#[test]
fn creating_an_utterance_also_creates_revision_zero() {
    let (_directory, mut connection) = database();
    let session = seed_session(&connection);
    let utterance = Utterance::new(
        UtteranceId::new(),
        session,
        "原文".into(),
        None,
        Timestamp::now(),
    )
    .unwrap();
    let transaction = begin_write_transaction(&mut connection).unwrap();
    let revision = SqliteUtteranceRepository::create(&transaction, &utterance).unwrap();
    transaction.commit().unwrap();

    assert_eq!(revision.revision_number(), 0);
    assert_eq!(revision.corrected_text(), "原文");
    assert_eq!(revision.reason(), "initial_ocr");
}

#[test]
fn current_revision_returns_the_latest_correction() {
    let (_directory, mut connection) = database();
    let session = seed_session(&connection);
    let utterance = Utterance::new(
        UtteranceId::new(),
        session,
        "原文".into(),
        None,
        Timestamp::now(),
    )
    .unwrap();
    let transaction = begin_write_transaction(&mut connection).unwrap();
    SqliteUtteranceRepository::create(&transaction, &utterance).unwrap();
    transaction.commit().unwrap();
    let correction = SqliteUtteranceRepository::append_revision(
        &mut connection,
        utterance.id(),
        "修正文".into(),
        "user_correction".into(),
        Timestamp::now(),
    )
    .unwrap();

    assert_eq!(
        SqliteUtteranceRepository::current_revision(&connection, utterance.id()).unwrap(),
        Some(correction)
    );
    assert_eq!(
        SqliteUtteranceRepository::current_revision(&connection, UtteranceId::new()).unwrap(),
        None
    );
}

#[test]
fn same_lemma_and_reading_reuses_note_but_senses_split() {
    let (_directory, mut connection) = database();
    let transaction = begin_write_transaction(&mut connection).unwrap();
    let first =
        SqliteLexemeRepository::find_or_create_note(&transaction, "猫", "ねこ", Timestamp::now())
            .unwrap();
    let again =
        SqliteLexemeRepository::find_or_create_note(&transaction, "猫", "ねこ", Timestamp::now())
            .unwrap();
    let default_sense = SqliteLexemeRepository::find_or_create_sense(
        &transaction,
        first.id(),
        "",
        "cat",
        Timestamp::now(),
    )
    .unwrap();
    let figurative = SqliteLexemeRepository::find_or_create_sense(
        &transaction,
        first.id(),
        "figurative",
        "catlike",
        Timestamp::now(),
    )
    .unwrap();
    transaction.commit().unwrap();

    assert_eq!(first.id(), again.id());
    assert_ne!(default_sense.id(), figurative.id());
}

#[test]
fn source_sense_identity_reuses_versions_but_splits_ordinals() {
    let (_directory, mut connection) = database();
    let now = Timestamp::now();
    let source = |version: &str, ordinal: u32| {
        DictionarySenseSnapshot::new(
            "dict-ja-zh-wiktionary".into(),
            version.into(),
            "entry-key".into(),
            ordinal,
            "學習".into(),
            "学习".into(),
            "Chinese Wiktionary".into(),
            "CC-BY-SA-4.0".into(),
            "https://example.invalid/entry".into(),
            "{}".into(),
        )
        .unwrap()
    };
    let transaction = begin_write_transaction(&mut connection).unwrap();
    let note =
        SqliteLexemeRepository::find_or_create_note(&transaction, "学ぶ", "まなぶ", now).unwrap();
    let original = SqliteLexemeRepository::find_or_create_source_sense(
        &transaction,
        note.id(),
        &source("v1", 0),
        now,
    )
    .unwrap();
    let upgraded = SqliteLexemeRepository::find_or_create_source_sense(
        &transaction,
        note.id(),
        &source("v2", 0),
        now,
    )
    .unwrap();
    let distinct = SqliteLexemeRepository::find_or_create_source_sense(
        &transaction,
        note.id(),
        &source("v1", 1),
        now,
    )
    .unwrap();
    transaction.commit().unwrap();

    assert_eq!(original.id(), upgraded.id());
    assert_ne!(original.id(), distinct.id());
    assert_eq!(original.definition_snapshot(), "学习");
}

fn seed_card_graph(connection: &Connection) -> (LexemeSenseId, CardId) {
    let note = LexemeNoteId::new();
    let sense = LexemeSenseId::new();
    let card = CardId::new();
    let now = Timestamp::now().to_storage_string();
    connection
        .execute(
            "INSERT INTO lexeme_notes VALUES (?1,'猫','ねこ',?2)",
            [note.to_string(), now.clone()],
        )
        .unwrap();
    connection
        .execute(
            "INSERT INTO lexeme_senses(
                 id,lexeme_note_id,sense_label,dictionary_entry_id,
                 definition_snapshot,created_at
             ) VALUES (?1,?2,'',NULL,'cat',?3)",
            [sense.to_string(), note.to_string(), now.clone()],
        )
        .unwrap();
    connection
        .execute(
            "INSERT INTO cards(
                 id,lexeme_sense_id,card_type,definition_snapshot,media_asset_id,
                 created_at,deleted_at
             ) VALUES (?1,?2,'recognition','cat',NULL,?3,NULL)",
            [card.to_string(), sense.to_string(), now],
        )
        .unwrap();
    (sense, card)
}

#[test]
fn collecting_a_soft_deleted_card_restores_the_original_id() {
    let (_directory, mut connection) = database();
    let (sense, card_id) = seed_card_graph(&connection);
    let transaction = begin_write_transaction(&mut connection).unwrap();
    SqliteCardRepository::soft_delete(&transaction, card_id, Timestamp::now()).unwrap();
    transaction.commit().unwrap();
    assert!(
        SqliteCardRepository::get_active(&connection, card_id)
            .unwrap()
            .is_none()
    );

    let transaction = begin_write_transaction(&mut connection).unwrap();
    let restored = SqliteCardRepository::collect(
        &transaction,
        sense,
        CardType::Recognition,
        "cat",
        Timestamp::now(),
    )
    .unwrap();
    transaction.commit().unwrap();
    assert_eq!(restored.id(), card_id);
    assert!(
        SqliteCardRepository::get_active(&connection, card_id)
            .unwrap()
            .is_some()
    );
    let states: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM review_states WHERE card_id=?1",
            [card_id.to_string()],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(states, 1);
}

#[test]
fn collecting_a_new_card_creates_an_immediately_due_unreviewed_state() {
    let (_directory, mut connection) = database();
    let note = LexemeNoteId::new();
    let sense = LexemeSenseId::new();
    let now = Timestamp::now();
    connection
        .execute(
            "INSERT INTO lexeme_notes VALUES (?1,'猫','ねこ',?2)",
            [note.to_string(), now.to_storage_string()],
        )
        .unwrap();
    connection
        .execute(
            "INSERT INTO lexeme_senses(
                 id,lexeme_note_id,sense_label,dictionary_entry_id,
                 definition_snapshot,created_at
             ) VALUES (?1,?2,'',NULL,'cat',?3)",
            [sense.to_string(), note.to_string(), now.to_storage_string()],
        )
        .unwrap();

    let transaction = begin_write_transaction(&mut connection).unwrap();
    let card =
        SqliteCardRepository::collect(&transaction, sense, CardType::Recognition, "cat", now)
            .unwrap();
    transaction.commit().unwrap();

    let state: (String, Option<String>, i64, String) = connection
        .query_row(
            "SELECT due_at,last_reviewed_at,review_count,scheduler_config_id
             FROM review_states WHERE card_id=?1",
            [card.id().to_string()],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .unwrap();
    assert_eq!(state.0, now.to_storage_string());
    assert_eq!(state.1, None);
    assert_eq!(state.2, 0);
    let active_config: String = connection
        .query_row(
            "SELECT active_scheduler_config_id FROM review_settings WHERE id=1",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(state.3, active_config);
}

#[test]
fn token_repository_validates_range_against_its_revision_text() {
    let (_directory, mut connection) = database();
    let session = seed_session(&connection);
    let utterance_id = UtteranceId::new();
    let revision_id = UtteranceRevisionId::new();
    let analysis_id = AnalysisRunId::new();
    let now = Timestamp::now().to_storage_string();
    connection
        .execute(
            "INSERT INTO utterances VALUES (?1,?2,'日本',NULL,?3)",
            [utterance_id.to_string(), session.to_string(), now.clone()],
        )
        .unwrap();
    connection
        .execute(
            "INSERT INTO utterance_revisions VALUES (?1,?2,0,'日本','initial_ocr',?3)",
            [
                revision_id.to_string(),
                utterance_id.to_string(),
                now.clone(),
            ],
        )
        .unwrap();
    connection
        .execute(
            "INSERT INTO analysis_runs(
                 id,revision_id,engine_name,model_version,config_hash,created_at,resource_revision
             ) VALUES (?1,?2,'engine','model','hash',?3,'model')",
            [analysis_id.to_string(), revision_id.to_string(), now],
        )
        .unwrap();
    let token = Token::new(
        TokenId::new(),
        analysis_id,
        0,
        "日".into(),
        "日".into(),
        None,
        None,
        vec![],
        None,
        TextRange::new(1, 3).unwrap(),
        vec![],
        false,
    )
    .unwrap();
    let transaction = begin_write_transaction(&mut connection).unwrap();
    assert!(matches!(
        SqliteTokenRepository::create(&transaction, &token),
        Err(StorageError::Domain(_))
    ));
}

#[test]
fn persisted_token_resolves_only_its_own_analysis_revision() {
    let (_directory, mut connection) = database();
    let session = seed_session(&connection);
    let utterance = Utterance::new(
        UtteranceId::new(),
        session,
        "日本".into(),
        None,
        Timestamp::now(),
    )
    .unwrap();
    let transaction = begin_write_transaction(&mut connection).unwrap();
    let revision = SqliteUtteranceRepository::create(&transaction, &utterance).unwrap();
    transaction.commit().unwrap();
    let analysis = AnalysisRun::new(
        AnalysisRunId::new(),
        revision.id(),
        "engine".into(),
        "resource".into(),
        "config".into(),
        Timestamp::now(),
    )
    .unwrap();
    let token = Token::new(
        TokenId::new(),
        analysis.id(),
        0,
        "日".into(),
        "日".into(),
        None,
        None,
        vec![],
        None,
        TextRange::new(0, 3).unwrap(),
        vec![],
        false,
    )
    .unwrap();
    SqliteCompleteAnalysisRepository::record(
        &mut connection,
        &analysis,
        std::slice::from_ref(&token),
    )
    .unwrap();

    assert_eq!(
        SqliteTokenRepository::revision_id_for(&connection, token.id()).unwrap(),
        Some(revision.id())
    );
    assert_eq!(
        SqliteTokenRepository::revision_id_for(&connection, TokenId::new()).unwrap(),
        None
    );
}

#[test]
fn complete_analysis_is_all_or_nothing() {
    let (_directory, mut connection) = database();
    let session = seed_session(&connection);
    let utterance = Utterance::new(
        UtteranceId::new(),
        session,
        "日本".into(),
        None,
        Timestamp::now(),
    )
    .unwrap();
    let transaction = begin_write_transaction(&mut connection).unwrap();
    let revision = SqliteUtteranceRepository::create(&transaction, &utterance).unwrap();
    transaction.commit().unwrap();

    let analysis = AnalysisRun::new(
        AnalysisRunId::new(),
        revision.id(),
        "vibrato-0.5.2".into(),
        "sha256-resource".into(),
        "config-v1".into(),
        Timestamp::now(),
    )
    .unwrap();
    let first = Token::new(
        TokenId::new(),
        analysis.id(),
        0,
        "日".into(),
        "日".into(),
        None,
        None,
        vec![],
        None,
        TextRange::new(0, 3).unwrap(),
        vec![],
        false,
    )
    .unwrap();
    let invalid = Token::new(
        TokenId::new(),
        analysis.id(),
        1,
        "日".into(),
        "日".into(),
        None,
        None,
        vec![],
        None,
        TextRange::new(3, 6).unwrap(),
        vec![],
        false,
    )
    .unwrap();
    assert!(
        SqliteCompleteAnalysisRepository::record(&mut connection, &analysis, &[first, invalid])
            .is_err()
    );
    let counts: (i64, i64) = connection
        .query_row(
            "SELECT (SELECT COUNT(*) FROM analysis_runs), (SELECT COUNT(*) FROM tokens)",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(counts, (0, 0));

    let second = Token::new(
        TokenId::new(),
        analysis.id(),
        1,
        "本".into(),
        "本".into(),
        None,
        None,
        vec![],
        None,
        TextRange::new(3, 6).unwrap(),
        vec![],
        false,
    )
    .unwrap();
    let first = Token::new(
        TokenId::new(),
        analysis.id(),
        0,
        "日".into(),
        "日".into(),
        None,
        None,
        vec![],
        None,
        TextRange::new(0, 3).unwrap(),
        vec![],
        false,
    )
    .unwrap();
    SqliteCompleteAnalysisRepository::record(&mut connection, &analysis, &[first, second]).unwrap();
    let counts: (i64, i64) = connection
        .query_row(
            "SELECT (SELECT COUNT(*) FROM analysis_runs), (SELECT COUNT(*) FROM tokens)",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(counts, (1, 2));
}

#[test]
fn ai_usage_totals_come_only_from_the_append_only_ledger() {
    let (_directory, mut connection) = database();
    let session = seed_session(&connection);
    let provider = AiProviderId::new();
    let request = AiRequestId::new();
    let now = Timestamp::now();
    connection
        .execute(
            "INSERT INTO ai_providers VALUES (?1,'p','https://example.test','new-default',?2)",
            [provider.to_string(), now.to_storage_string()],
        )
        .unwrap();
    connection
        .execute(
            "INSERT INTO ai_requests VALUES (?1,?2,?3,NULL,'zh-CN','p1','s1',?4)",
            [
                request.to_string(),
                provider.to_string(),
                session.to_string(),
                now.to_storage_string(),
            ],
        )
        .unwrap();
    let usage = AiUsage::new(
        AiUsageId::new(),
        request,
        provider,
        "historical-model".into(),
        1,
        10,
        5,
        UsageSource::Reported,
        None,
        now,
    )
    .unwrap();
    let transaction = begin_write_transaction(&mut connection).unwrap();
    SqliteAiRepository::record_usage(&transaction, &usage).unwrap();
    transaction.commit().unwrap();
    assert_eq!(
        SqliteAiRepository::lifetime_totals(&connection).unwrap(),
        TokenTotals {
            input_tokens: 10,
            output_tokens: 5
        }
    );
    assert_eq!(
        SqliteAiRepository::provider_totals(&connection, provider).unwrap(),
        TokenTotals {
            input_tokens: 10,
            output_tokens: 5
        }
    );
    assert_eq!(
        SqliteAiRepository::model_totals(&connection, "historical-model").unwrap(),
        TokenTotals {
            input_tokens: 10,
            output_tokens: 5
        }
    );
    assert_eq!(
        SqliteAiRepository::session_totals(&connection, session).unwrap(),
        TokenTotals {
            input_tokens: 10,
            output_tokens: 5
        }
    );
}

#[test]
fn revision_append_returns_typed_busy_while_an_immediate_writer_is_active() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("concurrency.db");
    let mut first = open_connection(&path).unwrap();
    run_migrations(&mut first).unwrap();
    let session = seed_session(&first);
    let utterance = Utterance::new(
        UtteranceId::new(),
        session,
        "原文".into(),
        None,
        Timestamp::now(),
    )
    .unwrap();
    let transaction = begin_write_transaction(&mut first).unwrap();
    SqliteUtteranceRepository::create(&transaction, &utterance).unwrap();
    transaction.commit().unwrap();

    let held_writer = begin_write_transaction(&mut first).unwrap();
    let mut second = open_connection(&path).unwrap();
    second
        .busy_timeout(std::time::Duration::from_millis(10))
        .unwrap();
    assert!(matches!(
        SqliteUtteranceRepository::append_revision(
            &mut second,
            utterance.id(),
            "修正".into(),
            "user_correction".into(),
            Timestamp::now()
        ),
        Err(StorageError::Busy)
    ));
    drop(held_writer);

    let revision = SqliteUtteranceRepository::append_revision(
        &mut second,
        utterance.id(),
        "修正".into(),
        "user_correction".into(),
        Timestamp::now(),
    )
    .unwrap();
    assert_eq!(revision.revision_number(), 1);
}

fn seed_analyzed_token(
    connection: &mut Connection,
    session: CaptureSessionId,
    text: &str,
) -> (UtteranceRevisionId, TokenId) {
    let utterance = Utterance::new(
        UtteranceId::new(),
        session,
        text.to_owned(),
        None,
        Timestamp::now(),
    )
    .unwrap();
    let transaction = begin_write_transaction(connection).unwrap();
    let revision = SqliteUtteranceRepository::create(&transaction, &utterance).unwrap();
    transaction.commit().unwrap();
    let analysis = AnalysisRun::new(
        AnalysisRunId::new(),
        revision.id(),
        "engine".into(),
        "resource".into(),
        "config".into(),
        Timestamp::now(),
    )
    .unwrap();
    let token = Token::new(
        TokenId::new(),
        analysis.id(),
        0,
        text.to_owned(),
        text.to_owned(),
        None,
        None,
        vec![],
        None,
        TextRange::new(0, text.len()).unwrap(),
        vec![],
        false,
    )
    .unwrap();
    SqliteCompleteAnalysisRepository::record(connection, &analysis, std::slice::from_ref(&token))
        .unwrap();
    (revision.id(), token.id())
}

fn collection_snapshot() -> DictionarySenseSnapshot {
    DictionarySenseSnapshot::new(
        "dict-ja-zh-wiktionary".into(),
        "v1".into(),
        "entry-key".into(),
        0,
        "學習".into(),
        "学习".into(),
        "Chinese Wiktionary".into(),
        "CC-BY-SA-4.0".into(),
        "https://example.invalid/entry".into(),
        "{}".into(),
    )
    .unwrap()
}

fn vocabulary_graph_row_count(connection: &Connection) -> i64 {
    connection
        .query_row(
            "SELECT (SELECT COUNT(*) FROM lexeme_notes)
                  + (SELECT COUNT(*) FROM lexeme_senses)
                  + (SELECT COUNT(*) FROM examples)
                  + (SELECT COUNT(*) FROM cards)
                  + (SELECT COUNT(*) FROM review_states)
                  + (SELECT COUNT(*) FROM media_assets)",
            [],
            |row| row.get(0),
        )
        .unwrap()
}

#[test]
fn collection_persist_returns_typed_busy_without_leaking_a_partial_graph() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("collection-busy.db");
    let mut first = open_connection(&path).unwrap();
    run_migrations(&mut first).unwrap();
    let session = seed_session(&first);
    let (revision_id, token_id) = seed_analyzed_token(&mut first, session, "学ぶ");
    let snapshot = collection_snapshot();

    let held_writer = begin_write_transaction(&mut first).unwrap();
    let mut second = open_connection(&path).unwrap();
    second
        .busy_timeout(std::time::Duration::from_millis(10))
        .unwrap();
    let result = SqliteVocabularyCollectionRepository::persist(
        &mut second,
        &CollectionWrite {
            token_id,
            revision_id,
            lemma: "学ぶ",
            reading: "まなぶ",
            snapshot: &snapshot,
            user_sense: None,
            card_definition: "学习",
            media_content_hash: None,
            created_at: Timestamp::now(),
        },
    );
    assert!(matches!(result, Err(StorageError::Busy)));
    drop(held_writer);

    assert_eq!(vocabulary_graph_row_count(&second), 0);
}

#[test]
fn collection_persist_rolls_back_the_whole_graph_on_a_token_revision_conflict() {
    let (_directory, mut connection) = database();
    let session = seed_session(&connection);
    let (_first_revision, token_id) = seed_analyzed_token(&mut connection, session, "学ぶ");
    let (other_revision, _other_token) = seed_analyzed_token(&mut connection, session, "読む");
    let snapshot = collection_snapshot();

    let result = SqliteVocabularyCollectionRepository::persist(
        &mut connection,
        &CollectionWrite {
            token_id,
            revision_id: other_revision,
            lemma: "学ぶ",
            reading: "まなぶ",
            snapshot: &snapshot,
            user_sense: None,
            card_definition: "学习",
            media_content_hash: Some(
                "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
            ),
            created_at: Timestamp::now(),
        },
    );

    assert!(matches!(result, Err(StorageError::Conflict)));
    assert_eq!(vocabulary_graph_row_count(&connection), 0);
}

#[test]
fn presentation_returns_the_collected_card_content() {
    let (_directory, mut connection) = database();
    let session = seed_session(&connection);
    let (revision_id, token_id) = seed_analyzed_token(&mut connection, session, "学ぶ");
    let snapshot = collection_snapshot();
    let media_hash = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    let persisted = SqliteVocabularyCollectionRepository::persist(
        &mut connection,
        &CollectionWrite {
            token_id,
            revision_id,
            lemma: "学ぶ",
            reading: "まなぶ",
            snapshot: &snapshot,
            user_sense: None,
            card_definition: "学习",
            media_content_hash: Some(media_hash),
            created_at: Timestamp::now(),
        },
    )
    .unwrap();

    let presentation = SqliteCardRepository::presentation(&connection, persisted.card_id)
        .unwrap()
        .expect("an active collected card has a presentation");

    assert_eq!(presentation.lemma, "学ぶ");
    assert_eq!(presentation.reading, "まなぶ");
    assert_eq!(presentation.definition, "学习");
    assert!(!presentation.user_modified);
    assert_eq!(
        presentation.source_title.as_deref(),
        Some("Chinese Wiktionary")
    );
    assert_eq!(presentation.source_license.as_deref(), Some("CC-BY-SA-4.0"));
    assert_eq!(
        presentation.attribution_url.as_deref(),
        Some("https://example.invalid/entry")
    );
    assert_eq!(presentation.sentence.as_deref(), Some("学ぶ"));
    assert_eq!(presentation.game_title.as_deref(), Some("game"));
    assert_eq!(presentation.speaker, None);
    assert_eq!(
        presentation.media_relative_path.as_deref(),
        Some("media/sha256/0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef.png")
    );
}

#[test]
fn presentation_tolerates_legacy_cards_without_examples_or_media() {
    let (_directory, connection) = database();
    let (_sense, card_id) = seed_card_graph(&connection);

    let presentation = SqliteCardRepository::presentation(&connection, card_id)
        .unwrap()
        .expect("a legacy card still has a presentation");

    assert_eq!(presentation.lemma, "猫");
    assert_eq!(presentation.reading, "ねこ");
    assert_eq!(presentation.definition, "cat");
    assert!(presentation.user_modified);
    assert_eq!(presentation.source_title, None);
    assert_eq!(presentation.source_license, None);
    assert_eq!(presentation.attribution_url, None);
    assert_eq!(presentation.sentence, None);
    assert_eq!(presentation.game_title, None);
    assert_eq!(presentation.speaker, None);
    assert_eq!(presentation.media_relative_path, None);
}

#[test]
fn presentation_hides_soft_deleted_and_missing_cards() {
    let (_directory, mut connection) = database();
    let (_sense, card_id) = seed_card_graph(&connection);
    let transaction = begin_write_transaction(&mut connection).unwrap();
    SqliteCardRepository::soft_delete(&transaction, card_id, Timestamp::now()).unwrap();
    transaction.commit().unwrap();

    assert!(
        SqliteCardRepository::presentation(&connection, card_id)
            .unwrap()
            .is_none()
    );
    assert!(
        SqliteCardRepository::presentation(&connection, CardId::new())
            .unwrap()
            .is_none()
    );
}

#[test]
fn find_active_card_matches_the_confirmed_note_identity() {
    let (_directory, mut connection) = database();
    let session = seed_session(&connection);
    let (revision_id, token_id) = seed_analyzed_token(&mut connection, session, "学ぶ");
    let snapshot = collection_snapshot();
    let persisted = SqliteVocabularyCollectionRepository::persist(
        &mut connection,
        &CollectionWrite {
            token_id,
            revision_id,
            lemma: "学ぶ",
            reading: "まなぶ",
            snapshot: &snapshot,
            user_sense: None,
            card_definition: "学习",
            media_content_hash: None,
            created_at: Timestamp::now(),
        },
    )
    .unwrap();

    assert_eq!(
        SqliteVocabularyCollectionRepository::find_active_card(&connection, "学ぶ", "まなぶ")
            .unwrap(),
        Some(persisted.card_id)
    );
    assert_eq!(
        SqliteVocabularyCollectionRepository::find_active_card(&connection, "学ぶ", "まなば")
            .unwrap(),
        None
    );
    assert_eq!(
        SqliteVocabularyCollectionRepository::find_active_card(&connection, "読む", "まなぶ")
            .unwrap(),
        None
    );
}

#[test]
fn find_active_card_ignores_soft_deleted_cards() {
    let (_directory, mut connection) = database();
    let session = seed_session(&connection);
    let (revision_id, token_id) = seed_analyzed_token(&mut connection, session, "学ぶ");
    let snapshot = collection_snapshot();
    let persisted = SqliteVocabularyCollectionRepository::persist(
        &mut connection,
        &CollectionWrite {
            token_id,
            revision_id,
            lemma: "学ぶ",
            reading: "まなぶ",
            snapshot: &snapshot,
            user_sense: None,
            card_definition: "学习",
            media_content_hash: None,
            created_at: Timestamp::now(),
        },
    )
    .unwrap();
    SqliteVocabularyCollectionRepository::uncollect(
        &mut connection,
        persisted.card_id,
        Timestamp::now(),
    )
    .unwrap();

    assert_eq!(
        SqliteVocabularyCollectionRepository::find_active_card(&connection, "学ぶ", "まなぶ")
            .unwrap(),
        None
    );
}
