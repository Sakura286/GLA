use std::fs;
use std::path::{Path, PathBuf};

use gla_application::{
    CollectionOutcome, CollectionRequest, DictionarySourceInfo, RetainedCropCache,
    collect_vocabulary, uncollect_vocabulary,
};
use gla_dictionary::{
    DictionaryIndex, DictionaryIndexBuilder, DictionaryIndexSpec, LookupCandidate, MatchKind,
    SimplifiedChineseConverter, WiktionaryImporter, WiktionaryLimits, WiktionarySource,
};
use gla_domain::{
    AnalysisRun, AnalysisRunId, CaptureSessionId, GameId, TextRange, Timestamp, Token, TokenId,
    Utterance, UtteranceId, UtteranceRevisionId,
};
use gla_storage_sqlite::{
    SqliteCompleteAnalysisRepository, SqliteUtteranceRepository, begin_write_transaction,
    open_connection, run_migrations,
};
use sha2::{Digest, Sha256};

const DICTIONARY_ID: &str = "fixture-ja-zh";
const DICTIONARY_VERSION: &str = "2026-01-01";

fn build_dictionary_index(directory: &Path) -> (DictionaryIndex, String) {
    let jsonl = concat!(
        r#"{"word":"学ぶ","lang_code":"ja","lang":"日語","pos":"verb","senses":[{"id":"学ぶ-ja-verb-1","glosses":["學習"]},{"id":"学ぶ-ja-verb-2","glosses":["模仿"]}],"forms":[{"form":"まなぶ","tags":["hiragana"]}]}"#,
        "\n",
    );
    let source_path = directory.join("wiktionary.jsonl");
    fs::write(&source_path, jsonl).unwrap();
    let checksum: String = Sha256::digest(jsonl.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let sources = [WiktionarySource::new(&source_path, &checksum, "日語")];
    let converter = SimplifiedChineseConverter::new().unwrap();
    let imported = WiktionaryImporter::new(WiktionaryLimits::for_tests())
        .inspect(&sources, &converter)
        .unwrap();
    let spec = DictionaryIndexSpec::new(
        DICTIONARY_ID.into(),
        DICTIONARY_VERSION.into(),
        checksum,
        "transform-v1".into(),
    )
    .unwrap();
    let index_path = directory.join("dictionary.sqlite3");
    DictionaryIndexBuilder::build_normalized(&index_path, &spec, imported.dictionary()).unwrap();
    let index = DictionaryIndex::open(index_path, &spec).unwrap();
    let results = index
        .lookup(
            &[LookupCandidate::new("学ぶ".into(), MatchKind::Lemma).unwrap()],
            10,
        )
        .unwrap();
    let entry_key = results[0].entry_key().to_owned();
    (index, entry_key)
}

fn seed_capture_session(database_path: &Path) -> CaptureSessionId {
    let mut connection = open_connection(database_path).unwrap();
    run_migrations(&mut connection).unwrap();
    let game = GameId::new();
    let session = CaptureSessionId::new();
    let now = Timestamp::now();
    connection
        .execute(
            "INSERT INTO games VALUES (?1,'game',NULL,?2)",
            [game.to_string(), now.to_storage_string()],
        )
        .unwrap();
    connection
        .execute(
            "INSERT INTO capture_sessions VALUES (?1,?2,?3,NULL)",
            [
                session.to_string(),
                game.to_string(),
                now.to_storage_string(),
            ],
        )
        .unwrap();
    session
}

fn add_analyzed_utterance(
    database_path: &Path,
    session: CaptureSessionId,
    text: &str,
) -> (UtteranceRevisionId, TokenId) {
    let (revision_id, token_id, _) = add_analyzed_utterance_with_id(database_path, session, text);
    (revision_id, token_id)
}

fn add_analyzed_utterance_with_id(
    database_path: &Path,
    session: CaptureSessionId,
    text: &str,
) -> (UtteranceRevisionId, TokenId, UtteranceId) {
    let mut connection = open_connection(database_path).unwrap();
    let now = Timestamp::now();
    let utterance =
        Utterance::new(UtteranceId::new(), session, text.to_owned(), None, now).unwrap();
    let transaction = begin_write_transaction(&mut connection).unwrap();
    let revision = SqliteUtteranceRepository::create(&transaction, &utterance).unwrap();
    transaction.commit().unwrap();
    let analysis = AnalysisRun::new(
        AnalysisRunId::new(),
        revision.id(),
        "engine".into(),
        "resource".into(),
        "config".into(),
        now,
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
    SqliteCompleteAnalysisRepository::record(
        &mut connection,
        &analysis,
        std::slice::from_ref(&token),
    )
    .unwrap();
    (revision.id(), token.id(), utterance.id())
}

fn count_rows(database_path: &Path, sql: &str) -> i64 {
    let connection = open_connection(database_path).unwrap();
    connection.query_row(sql, [], |row| row.get(0)).unwrap()
}

fn scalar_for_id(database_path: &Path, sql: &str, id: &str) -> Option<String> {
    let connection = open_connection(database_path).unwrap();
    connection
        .query_row(sql, [id], |row| row.get::<_, Option<String>>(0))
        .unwrap()
}

fn source_info() -> DictionarySourceInfo {
    DictionarySourceInfo {
        source_license: "CC-BY-SA-4.0".into(),
        fallback_attribution_url: "https://example.invalid/fixture-ja-zh".into(),
        transform_metadata_json: r#"{"transform":"transform-v1"}"#.into(),
    }
}

fn request(
    token_id: TokenId,
    revision_id: UtteranceRevisionId,
    entry_key: &str,
    sense_ordinal: u32,
) -> CollectionRequest {
    CollectionRequest {
        token_id,
        revision_id,
        dictionary_id: DICTIONARY_ID.into(),
        dictionary_version: DICTIONARY_VERSION.into(),
        entry_key: entry_key.to_owned(),
        sense_ordinal,
        confirmed_lemma: "学ぶ".into(),
        confirmed_reading: "まなぶ".into(),
        user_definition: None,
    }
}

struct Setup {
    _directory: tempfile::TempDir,
    database_path: PathBuf,
    index: DictionaryIndex,
    entry_key: String,
    session: CaptureSessionId,
}

fn setup() -> Setup {
    let directory = tempfile::tempdir().unwrap();
    let database_path = directory.path().join("gla.sqlite3");
    let (index, entry_key) = build_dictionary_index(directory.path());
    let session = seed_capture_session(&database_path);
    Setup {
        _directory: directory,
        database_path,
        index,
        entry_key,
        session,
    }
}

#[test]
fn repeating_the_exact_same_collection_is_idempotent_and_reports_already_collected() {
    let setup = setup();
    let (revision_id, token_id) =
        add_analyzed_utterance(&setup.database_path, setup.session, "学ぶ");
    let now = Timestamp::now();
    let request = request(token_id, revision_id, &setup.entry_key, 0);
    let first = collect_vocabulary(
        &setup.database_path,
        &setup.index,
        &source_info(),
        &request,
        None,
        now,
    )
    .unwrap();

    let second = collect_vocabulary(
        &setup.database_path,
        &setup.index,
        &source_info(),
        &request,
        None,
        Timestamp::now(),
    )
    .unwrap();

    assert_eq!(second.outcome, CollectionOutcome::AlreadyCollected);
    assert_eq!(second.card_id, first.card_id);
    assert_eq!(second.example_id, first.example_id);
    for (table, expected) in [
        ("lexeme_notes", 1),
        ("lexeme_senses", 1),
        ("cards", 1),
        ("examples", 1),
        ("review_states", 1),
    ] {
        assert_eq!(
            count_rows(
                &setup.database_path,
                &format!("SELECT COUNT(*) FROM {table}")
            ),
            expected,
            "unexpected {table} count"
        );
    }
}

#[test]
fn collecting_the_same_sense_from_another_utterance_appends_an_example_to_one_card() {
    let setup = setup();
    let (first_revision, first_token) =
        add_analyzed_utterance(&setup.database_path, setup.session, "学ぶ");
    let (second_revision, second_token) =
        add_analyzed_utterance(&setup.database_path, setup.session, "学ぶ");
    let first = collect_vocabulary(
        &setup.database_path,
        &setup.index,
        &source_info(),
        &request(first_token, first_revision, &setup.entry_key, 0),
        None,
        Timestamp::now(),
    )
    .unwrap();

    let second = collect_vocabulary(
        &setup.database_path,
        &setup.index,
        &source_info(),
        &request(second_token, second_revision, &setup.entry_key, 0),
        None,
        Timestamp::now(),
    )
    .unwrap();

    assert_eq!(second.outcome, CollectionOutcome::ExampleAdded);
    assert_eq!(second.card_id, first.card_id);
    assert_ne!(second.example_id, first.example_id);
    for (table, expected) in [
        ("lexeme_notes", 1),
        ("lexeme_senses", 1),
        ("cards", 1),
        ("examples", 2),
    ] {
        assert_eq!(
            count_rows(
                &setup.database_path,
                &format!("SELECT COUNT(*) FROM {table}")
            ),
            expected,
            "unexpected {table} count"
        );
    }
    assert_eq!(
        scalar_for_id(
            &setup.database_path,
            "SELECT primary_example_id FROM cards WHERE id=?1",
            &first.card_id.to_string(),
        ),
        Some(first.example_id.to_string()),
        "the first collected example stays primary"
    );
}

#[test]
fn recollecting_an_uncollected_sense_restores_the_original_card_and_schedule() {
    let setup = setup();
    let (revision_id, token_id) =
        add_analyzed_utterance(&setup.database_path, setup.session, "学ぶ");
    let request = request(token_id, revision_id, &setup.entry_key, 0);
    let created_at = Timestamp::now();
    let first = collect_vocabulary(
        &setup.database_path,
        &setup.index,
        &source_info(),
        &request,
        None,
        created_at,
    )
    .unwrap();

    uncollect_vocabulary(&setup.database_path, first.card_id, Timestamp::now()).unwrap();
    let card_id = first.card_id.to_string();
    assert!(
        scalar_for_id(
            &setup.database_path,
            "SELECT deleted_at FROM cards WHERE id=?1",
            &card_id,
        )
        .is_some(),
        "uncollect soft-deletes the card"
    );

    let restored = collect_vocabulary(
        &setup.database_path,
        &setup.index,
        &source_info(),
        &request,
        None,
        Timestamp::now(),
    )
    .unwrap();

    assert_eq!(restored.outcome, CollectionOutcome::Restored);
    assert_eq!(restored.card_id, first.card_id);
    assert_eq!(
        scalar_for_id(
            &setup.database_path,
            "SELECT deleted_at FROM cards WHERE id=?1",
            &card_id,
        ),
        None
    );
    assert_eq!(
        count_rows(&setup.database_path, "SELECT COUNT(*) FROM review_states"),
        1
    );
    assert_eq!(
        scalar_for_id(
            &setup.database_path,
            "SELECT due_at FROM review_states WHERE card_id=?1",
            &card_id,
        ),
        Some(created_at.to_storage_string()),
        "restore preserves the original review schedule"
    );
}

#[test]
fn a_different_confirmed_reading_creates_a_separate_note_sense_and_card() {
    let setup = setup();
    let (revision_id, token_id) =
        add_analyzed_utterance(&setup.database_path, setup.session, "学ぶ");
    let first = collect_vocabulary(
        &setup.database_path,
        &setup.index,
        &source_info(),
        &request(token_id, revision_id, &setup.entry_key, 0),
        None,
        Timestamp::now(),
    )
    .unwrap();

    let mut variant = request(token_id, revision_id, &setup.entry_key, 0);
    variant.confirmed_reading = "まねぶ".into();
    let second = collect_vocabulary(
        &setup.database_path,
        &setup.index,
        &source_info(),
        &variant,
        None,
        Timestamp::now(),
    )
    .unwrap();

    assert_eq!(second.outcome, CollectionOutcome::Created);
    assert_ne!(second.note_id, first.note_id);
    for (table, expected) in [("lexeme_notes", 2), ("lexeme_senses", 2), ("cards", 2)] {
        assert_eq!(
            count_rows(
                &setup.database_path,
                &format!("SELECT COUNT(*) FROM {table}")
            ),
            expected,
            "unexpected {table} count"
        );
    }
}

#[test]
fn a_different_sense_ordinal_creates_a_second_sense_and_card_on_one_note() {
    let setup = setup();
    let (revision_id, token_id) =
        add_analyzed_utterance(&setup.database_path, setup.session, "学ぶ");
    let first = collect_vocabulary(
        &setup.database_path,
        &setup.index,
        &source_info(),
        &request(token_id, revision_id, &setup.entry_key, 0),
        None,
        Timestamp::now(),
    )
    .unwrap();

    let second = collect_vocabulary(
        &setup.database_path,
        &setup.index,
        &source_info(),
        &request(token_id, revision_id, &setup.entry_key, 1),
        None,
        Timestamp::now(),
    )
    .unwrap();

    assert_eq!(second.outcome, CollectionOutcome::Created);
    assert_eq!(second.note_id, first.note_id);
    assert_ne!(second.sense_id, first.sense_id);
    assert_ne!(second.card_id, first.card_id);
    for (table, expected) in [
        ("lexeme_notes", 1),
        ("lexeme_senses", 2),
        ("cards", 2),
        ("examples", 1),
    ] {
        assert_eq!(
            count_rows(
                &setup.database_path,
                &format!("SELECT COUNT(*) FROM {table}")
            ),
            expected,
            "unexpected {table} count"
        );
    }
}

#[test]
fn a_stale_sense_or_dictionary_fails_with_an_actionable_error_and_writes_nothing() {
    let setup = setup();
    let (revision_id, token_id) =
        add_analyzed_utterance(&setup.database_path, setup.session, "学ぶ");

    let missing_sense = collect_vocabulary(
        &setup.database_path,
        &setup.index,
        &source_info(),
        &request(token_id, revision_id, &setup.entry_key, 9),
        None,
        Timestamp::now(),
    );
    assert!(matches!(
        missing_sense,
        Err(gla_application::CollectionError::StaleSense)
    ));

    let missing_entry = collect_vocabulary(
        &setup.database_path,
        &setup.index,
        &source_info(),
        &request(token_id, revision_id, "no-such-entry", 0),
        None,
        Timestamp::now(),
    );
    assert!(matches!(
        missing_entry,
        Err(gla_application::CollectionError::StaleSense)
    ));

    let mut stale_version = request(token_id, revision_id, &setup.entry_key, 0);
    stale_version.dictionary_version = "2025-12-31".into();
    let stale_dictionary = collect_vocabulary(
        &setup.database_path,
        &setup.index,
        &source_info(),
        &stale_version,
        None,
        Timestamp::now(),
    );
    assert!(matches!(
        stale_dictionary,
        Err(gla_application::CollectionError::StaleDictionary)
    ));

    for table in ["lexeme_notes", "lexeme_senses", "cards", "examples"] {
        assert_eq!(
            count_rows(
                &setup.database_path,
                &format!("SELECT COUNT(*) FROM {table}")
            ),
            0,
            "{table} must stay empty after failed collection"
        );
    }
}

#[test]
fn a_user_edited_definition_creates_a_user_modified_sense_with_retained_provenance() {
    let setup = setup();
    let (revision_id, token_id) =
        add_analyzed_utterance(&setup.database_path, setup.session, "学ぶ");
    let mut edited = request(token_id, revision_id, &setup.entry_key, 0);
    edited.user_definition = Some("用户编写的学习提示".into());

    let first = collect_vocabulary(
        &setup.database_path,
        &setup.index,
        &source_info(),
        &edited,
        None,
        Timestamp::now(),
    )
    .unwrap();

    assert_eq!(first.outcome, CollectionOutcome::Created);
    let sense_id = first.sense_id.to_string();
    let sense_key = scalar_for_id(
        &setup.database_path,
        "SELECT sense_key FROM lexeme_senses WHERE id=?1",
        &sense_id,
    )
    .unwrap();
    assert!(
        sense_key.starts_with("user:"),
        "user-modified sense gets a project-owned key, got {sense_key}"
    );
    assert_eq!(
        scalar_for_id(
            &setup.database_path,
            "SELECT user_modified || '/' || definition_snapshot FROM lexeme_senses WHERE id=?1",
            &sense_id,
        ),
        Some("1/用户编写的学习提示".into())
    );
    assert_eq!(
        scalar_for_id(
            &setup.database_path,
            "SELECT original_definition_snapshot || '/' || displayed_definition_snapshot
                 || '/' || source_entry_key
             FROM lexeme_senses WHERE id=?1",
            &sense_id,
        ),
        Some(format!("學習/学习/{}", setup.entry_key)),
        "the verbatim source snapshot is retained separately from the user text"
    );
    assert_eq!(
        scalar_for_id(
            &setup.database_path,
            "SELECT definition_snapshot FROM cards WHERE id=?1",
            &first.card_id.to_string(),
        ),
        Some("用户编写的学习提示".into())
    );

    let repeat = collect_vocabulary(
        &setup.database_path,
        &setup.index,
        &source_info(),
        &edited,
        None,
        Timestamp::now(),
    )
    .unwrap();
    assert_eq!(repeat.outcome, CollectionOutcome::AlreadyCollected);
    assert_eq!(repeat.card_id, first.card_id);

    let unedited = collect_vocabulary(
        &setup.database_path,
        &setup.index,
        &source_info(),
        &request(token_id, revision_id, &setup.entry_key, 0),
        None,
        Timestamp::now(),
    )
    .unwrap();
    assert_eq!(unedited.outcome, CollectionOutcome::Created);
    assert_ne!(unedited.sense_id, first.sense_id);
    assert_ne!(unedited.card_id, first.card_id);
    assert_eq!(
        count_rows(&setup.database_path, "SELECT COUNT(*) FROM lexeme_senses"),
        2,
        "the user-modified sense stays distinct from the verbatim source sense"
    );
}

#[test]
fn a_promoted_crop_attaches_content_addressed_media_and_deduplicates_equal_content() {
    let setup = setup();
    let data_root = setup.database_path.parent().unwrap().join("data");
    let cache = RetainedCropCache::new(&setup.database_path.parent().unwrap().join("cache"));
    let (first_revision, first_token, first_utterance) =
        add_analyzed_utterance_with_id(&setup.database_path, setup.session, "学ぶ");
    let (second_revision, second_token, second_utterance) =
        add_analyzed_utterance_with_id(&setup.database_path, setup.session, "学ぶ");
    let png_bytes = b"\x89PNG\r\n\x1a\nsynthetic-crop-payload";
    cache.store(first_utterance, png_bytes).unwrap();
    cache.store(second_utterance, png_bytes).unwrap();
    let first_crop = cache.promote(first_utterance, &data_root).unwrap();
    let second_crop = cache.promote(second_utterance, &data_root).unwrap();

    let first = collect_vocabulary(
        &setup.database_path,
        &setup.index,
        &source_info(),
        &request(first_token, first_revision, &setup.entry_key, 0),
        Some(&first_crop),
        Timestamp::now(),
    )
    .unwrap();
    let second = collect_vocabulary(
        &setup.database_path,
        &setup.index,
        &source_info(),
        &request(second_token, second_revision, &setup.entry_key, 0),
        Some(&second_crop),
        Timestamp::now(),
    )
    .unwrap();

    assert!(first.media_attached);
    assert_eq!(second.outcome, CollectionOutcome::ExampleAdded);
    assert!(second.media_attached);
    assert_eq!(
        count_rows(&setup.database_path, "SELECT COUNT(*) FROM media_assets"),
        1,
        "identical crop content reuses one media asset"
    );
    assert_eq!(
        scalar_for_id(
            &setup.database_path,
            "SELECT content_hash || '/' || relative_path || '/' || media_type
             FROM media_assets WHERE content_hash=?1",
            &first_crop.content_hash,
        ),
        Some(format!(
            "{hash}/media/sha256/{hash}.png/image/png",
            hash = first_crop.content_hash
        ))
    );
    let media_id = scalar_for_id(
        &setup.database_path,
        "SELECT id FROM media_assets WHERE content_hash=?1",
        &first_crop.content_hash,
    )
    .unwrap();
    for example in [&first.example_id, &second.example_id] {
        assert_eq!(
            scalar_for_id(
                &setup.database_path,
                "SELECT media_asset_id FROM examples WHERE id=?1",
                &example.to_string(),
            ),
            Some(media_id.clone()),
            "each collected example references the shared media asset"
        );
    }
    assert_eq!(
        scalar_for_id(
            &setup.database_path,
            "SELECT media_asset_id FROM cards WHERE id=?1",
            &first.card_id.to_string(),
        ),
        Some(media_id),
        "the card keeps the primary example's media"
    );
}

#[test]
fn reconciliation_removes_orphans_from_failed_collections_but_keeps_shared_media() {
    let setup = setup();
    let data_root = setup.database_path.parent().unwrap().join("data");
    let cache = RetainedCropCache::new(&setup.database_path.parent().unwrap().join("cache"));
    let (first_revision, first_token, first_utterance) =
        add_analyzed_utterance_with_id(&setup.database_path, setup.session, "学ぶ");
    let (second_revision, second_token, second_utterance) =
        add_analyzed_utterance_with_id(&setup.database_path, setup.session, "学ぶ");
    let png_bytes = b"\x89PNG\r\n\x1a\nsynthetic-crop-payload";
    cache.store(first_utterance, png_bytes).unwrap();
    cache.store(second_utterance, png_bytes).unwrap();
    let first_crop = cache.promote(first_utterance, &data_root).unwrap();
    let second_crop = cache.promote(second_utterance, &data_root).unwrap();
    let first = collect_vocabulary(
        &setup.database_path,
        &setup.index,
        &source_info(),
        &request(first_token, first_revision, &setup.entry_key, 0),
        Some(&first_crop),
        Timestamp::now(),
    )
    .unwrap();
    collect_vocabulary(
        &setup.database_path,
        &setup.index,
        &source_info(),
        &request(second_token, second_revision, &setup.entry_key, 0),
        Some(&second_crop),
        Timestamp::now(),
    )
    .unwrap();
    // A failure after promotion (here: the persisted token/revision check
    // rejects the attempt) orphans the already-promoted third file.
    let (_third_revision, _third_token, third_utterance) =
        add_analyzed_utterance_with_id(&setup.database_path, setup.session, "学ぶ");
    cache
        .store(third_utterance, b"\x89PNG\r\n\x1a\nother-crop")
        .unwrap();
    let orphan_crop = cache.promote(third_utterance, &data_root).unwrap();
    let failed = collect_vocabulary(
        &setup.database_path,
        &setup.index,
        &source_info(),
        &request(first_token, second_revision, &setup.entry_key, 0),
        Some(&orphan_crop),
        Timestamp::now(),
    );
    assert!(matches!(
        failed,
        Err(gla_application::CollectionError::RevisionMismatch)
    ));
    assert!(orphan_crop.absolute_path.exists());

    let report = gla_application::reconcile_orphan_media(&data_root, &setup.database_path).unwrap();

    assert_eq!(report.removed_orphans, 1);
    assert!(
        !orphan_crop.absolute_path.exists(),
        "the orphan left by the failed collection is removed"
    );
    assert!(
        first_crop.absolute_path.exists(),
        "media shared by two examples is never removed"
    );
    assert_eq!(first_crop.content_hash, second_crop.content_hash);

    // Uncollect soft-deletes the card but keeps its media references, so
    // reconciliation still must not delete the shared file.
    uncollect_vocabulary(&setup.database_path, first.card_id, Timestamp::now()).unwrap();
    let report = gla_application::reconcile_orphan_media(&data_root, &setup.database_path).unwrap();
    assert_eq!(report.removed_orphans, 0);
    assert!(first_crop.absolute_path.exists());
}

#[test]
fn a_missing_or_reanalyzed_token_fails_with_an_actionable_error_and_writes_nothing() {
    let setup = setup();
    let (revision_id, _token_id) =
        add_analyzed_utterance(&setup.database_path, setup.session, "学ぶ");
    let (_other_revision, token_id) =
        add_analyzed_utterance(&setup.database_path, setup.session, "学ぶ");

    let unknown_token = collect_vocabulary(
        &setup.database_path,
        &setup.index,
        &source_info(),
        &request(TokenId::new(), revision_id, &setup.entry_key, 0),
        None,
        Timestamp::now(),
    );
    assert!(matches!(
        unknown_token,
        Err(gla_application::CollectionError::TokenNotFound)
    ));

    let mismatched = collect_vocabulary(
        &setup.database_path,
        &setup.index,
        &source_info(),
        &request(token_id, revision_id, &setup.entry_key, 0),
        None,
        Timestamp::now(),
    );
    assert!(matches!(
        mismatched,
        Err(gla_application::CollectionError::RevisionMismatch)
    ));

    for table in ["lexeme_notes", "lexeme_senses", "cards", "examples"] {
        assert_eq!(
            count_rows(
                &setup.database_path,
                &format!("SELECT COUNT(*) FROM {table}")
            ),
            0,
            "{table} must stay empty after failed collection"
        );
    }
}

#[test]
fn first_collection_creates_the_full_card_graph_and_reports_created() {
    let setup = setup();
    let (revision_id, token_id) =
        add_analyzed_utterance(&setup.database_path, setup.session, "学ぶ");
    let now = Timestamp::now();

    let result = collect_vocabulary(
        &setup.database_path,
        &setup.index,
        &source_info(),
        &request(token_id, revision_id, &setup.entry_key, 0),
        None,
        now,
    )
    .unwrap();

    assert_eq!(result.outcome, CollectionOutcome::Created);
    assert!(!result.media_attached);
    assert_eq!(
        count_rows(&setup.database_path, "SELECT COUNT(*) FROM lexeme_notes"),
        1
    );
    assert_eq!(
        count_rows(&setup.database_path, "SELECT COUNT(*) FROM lexeme_senses"),
        1
    );
    assert_eq!(
        count_rows(&setup.database_path, "SELECT COUNT(*) FROM examples"),
        1
    );
    assert_eq!(
        count_rows(
            &setup.database_path,
            "SELECT COUNT(*) FROM cards WHERE deleted_at IS NULL"
        ),
        1
    );
    let note_id = result.note_id.to_string();
    assert_eq!(
        scalar_for_id(
            &setup.database_path,
            "SELECT lemma || '/' || reading FROM lexeme_notes WHERE id=?1",
            &note_id,
        ),
        Some("学ぶ/まなぶ".into())
    );
    let sense_id = result.sense_id.to_string();
    let expected_sense_key = format!(
        "source:{}:{}:{}:0",
        DICTIONARY_ID,
        setup.entry_key.len(),
        setup.entry_key
    );
    assert_eq!(
        scalar_for_id(
            &setup.database_path,
            "SELECT sense_key FROM lexeme_senses WHERE id=?1",
            &sense_id,
        ),
        Some(expected_sense_key)
    );
    assert_eq!(
        scalar_for_id(
            &setup.database_path,
            "SELECT source_dictionary_id || '/' || source_dictionary_version
                 || '/' || source_entry_key || '/' || source_sense_ordinal
                 || '/' || user_modified
             FROM lexeme_senses WHERE id=?1",
            &sense_id,
        ),
        Some(format!(
            "{DICTIONARY_ID}/{DICTIONARY_VERSION}/{}/0/0",
            setup.entry_key
        ))
    );
    assert_eq!(
        scalar_for_id(
            &setup.database_path,
            "SELECT original_definition_snapshot || '/' || displayed_definition_snapshot
             FROM lexeme_senses WHERE id=?1",
            &sense_id,
        ),
        Some("學習/学习".into())
    );
    let resolved = setup
        .index
        .resolve_sense(&setup.entry_key, 0)
        .unwrap()
        .unwrap();
    assert_eq!(
        scalar_for_id(
            &setup.database_path,
            "SELECT source_title || '\n' || source_license || '\n' || attribution_url
             FROM lexeme_senses WHERE id=?1",
            &sense_id,
        ),
        Some(format!(
            "{}\nCC-BY-SA-4.0\n{}",
            setup.index.title(),
            resolved.attribution_url().unwrap()
        ))
    );
    let card_id = result.card_id.to_string();
    assert_eq!(
        scalar_for_id(
            &setup.database_path,
            "SELECT definition_snapshot FROM cards WHERE id=?1",
            &card_id,
        ),
        Some("学习".into())
    );
    assert_eq!(
        scalar_for_id(
            &setup.database_path,
            "SELECT primary_example_id FROM cards WHERE id=?1",
            &card_id,
        ),
        Some(result.example_id.to_string())
    );
    let example_id = result.example_id.to_string();
    assert_eq!(
        scalar_for_id(
            &setup.database_path,
            "SELECT token_id || '/' || revision_id FROM examples WHERE id=?1",
            &example_id,
        ),
        Some(format!("{token_id}/{revision_id}"))
    );
    assert_eq!(
        scalar_for_id(
            &setup.database_path,
            "SELECT due_at || '/' || review_count || '/' || state_revision
                 || '/' || COALESCE(last_reviewed_at, 'never')
             FROM review_states WHERE card_id=?1",
            &card_id,
        ),
        Some(format!("{}/0/0/never", now.to_storage_string()))
    );
}
