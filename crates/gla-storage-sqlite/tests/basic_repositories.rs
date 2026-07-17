use gla_domain::{
    AiProvider, AiProviderId, AiRequest, AiRequestId, AnalysisRun, AnalysisRunId, CaptureSession,
    CaptureSessionId, Dictionary, DictionaryEntry, DictionaryEntryId, DictionaryId, Example,
    ExampleId, Game, GameId, GameProfile, GameProfileId, LexemeNoteId, MediaAsset, MediaAssetId,
    NormalizedRegion, ResourcePackage, ResourcePackageId, ResourceState, ReviewState,
    ReviewStateId, TextRange, Timestamp, Token, TokenId, UserReadingOverride,
    UserReadingOverrideId, UtteranceId, UtteranceRevisionId,
};
use gla_storage_sqlite::{
    SqliteAiProviderRepository, SqliteAiRequestRepository, SqliteAnalysisRepository,
    SqliteCaptureSessionRepository, SqliteCardRepository, SqliteDictionaryEntryRepository,
    SqliteDictionaryRepository, SqliteExampleRepository, SqliteGameProfileRepository,
    SqliteGameRepository, SqliteMediaRepository, SqliteReadingOverrideRepository,
    SqliteResourceRepository, SqliteReviewStateRepository, SqliteTokenRepository, StorageError,
    begin_write_transaction, open_connection, run_migrations,
};

fn database() -> (tempfile::TempDir, rusqlite::Connection) {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("basic.db");
    let mut connection = open_connection(&path).unwrap();
    run_migrations(&mut connection).unwrap();
    (directory, connection)
}

#[test]
fn repository_rejects_a_parseable_but_non_canonical_stored_timestamp() {
    let (_directory, connection) = database();
    let id = GameId::new();
    connection
        .execute(
            "INSERT INTO games(id,title,platform_identifier,created_at) VALUES (?1,'game',NULL,'2026-07-15T00:00:00Z')",
            [id.to_string()],
        )
        .unwrap();
    assert!(matches!(
        SqliteGameRepository::get_by_id(&connection, id),
        Err(StorageError::InvalidStoredValue { .. })
    ));
}

#[test]
fn game_profile_dictionary_and_entry_repositories_round_trip_json_fields() {
    let (_directory, mut connection) = database();
    let now = Timestamp::now();
    let game = Game::new(GameId::new(), "game".into(), None, now).unwrap();
    let profile = GameProfile::new(
        GameProfileId::new(),
        game.id(),
        "dialogue".into(),
        NormalizedRegion::new(0.1, 0.2, 0.8, 0.3).unwrap(),
        now,
    )
    .unwrap();
    let dictionary = Dictionary::new(
        DictionaryId::new(),
        "dict".into(),
        "1".into(),
        "https://example.test".into(),
        "ja".into(),
        vec!["zh-CN".into()],
        "MIT".into(),
        "attr".into(),
        "json".into(),
        "hash".into(),
        true,
        1,
        now,
    )
    .unwrap();
    let entry = DictionaryEntry::new(
        DictionaryEntryId::new(),
        dictionary.id(),
        "猫".into(),
        vec!["猫".into()],
        vec!["ねこ".into()],
        vec!["猫".into()],
        Some("{\"v\":1}".into()),
    )
    .unwrap();
    let transaction = begin_write_transaction(&mut connection).unwrap();
    SqliteGameRepository::create(&transaction, &game).unwrap();
    SqliteGameProfileRepository::create(&transaction, &profile).unwrap();
    SqliteDictionaryRepository::create(&transaction, &dictionary).unwrap();
    SqliteDictionaryEntryRepository::create(&transaction, &entry).unwrap();
    transaction.commit().unwrap();
    assert_eq!(
        SqliteGameProfileRepository::get_by_id(&connection, profile.id()).unwrap(),
        Some(profile)
    );
    assert_eq!(
        SqliteDictionaryRepository::get_by_id(&connection, dictionary.id()).unwrap(),
        Some(dictionary)
    );
    assert_eq!(
        SqliteDictionaryEntryRepository::get_by_id(&connection, entry.id()).unwrap(),
        Some(entry)
    );
}

#[test]
fn analysis_examples_review_state_and_ai_request_round_trip() {
    let (_directory, mut connection) = database();
    let now = Timestamp::now();
    let game_id = GameId::new();
    let session_id = CaptureSessionId::new();
    let utterance_id = UtteranceId::new();
    let revision_id = UtteranceRevisionId::new();
    let note_id = LexemeNoteId::new();
    let card_id = gla_domain::CardId::new();
    connection.execute_batch(&format!(
        "INSERT INTO games VALUES ('{game_id}','game',NULL,'{}');
         INSERT INTO capture_sessions VALUES ('{session_id}','{game_id}','{}',NULL);
         INSERT INTO utterances VALUES ('{utterance_id}','{session_id}','原文',NULL,'{}');
         INSERT INTO utterance_revisions VALUES ('{revision_id}','{utterance_id}',0,'原文','initial_ocr','{}');
         INSERT INTO lexeme_notes VALUES ('{note_id}','猫','ねこ','{}');
         INSERT INTO lexeme_senses(
             id,lexeme_note_id,sense_label,dictionary_entry_id,
             definition_snapshot,created_at
         ) VALUES ('20000000-0000-4000-8000-000000000001','{note_id}','',NULL,'cat','{}');
         INSERT INTO cards(
             id,lexeme_sense_id,card_type,definition_snapshot,media_asset_id,
             created_at,deleted_at
         ) VALUES ('{card_id}','20000000-0000-4000-8000-000000000001','recognition','cat',NULL,'{}',NULL);",
        now.to_storage_string(), now.to_storage_string(), now.to_storage_string(),
        now.to_storage_string(), now.to_storage_string(), now.to_storage_string(), now.to_storage_string()
    )).unwrap();
    let analysis = AnalysisRun::new(
        AnalysisRunId::new(),
        revision_id,
        "engine".into(),
        "model".into(),
        "hash".into(),
        now,
    )
    .unwrap();
    let example = Example::new(ExampleId::new(), note_id, revision_id, now);
    let token = Token::new(
        TokenId::new(),
        analysis.id(),
        0,
        "原".into(),
        "原".into(),
        None,
        None,
        vec![],
        None,
        TextRange::new(0, 3).unwrap(),
        vec![],
        false,
    )
    .unwrap();
    let state = ReviewState::new(
        ReviewStateId::new(),
        card_id,
        now,
        1.0,
        2.0,
        0,
        1,
        1,
        0,
        now,
    )
    .unwrap();
    let provider = AiProvider::new(
        AiProviderId::new(),
        "p".into(),
        "https://example.test".into(),
        "model".into(),
        now,
    )
    .unwrap();
    let request = AiRequest::new(
        AiRequestId::new(),
        provider.id(),
        session_id,
        Some(revision_id),
        "zh-CN".into(),
        "p1".into(),
        "s1".into(),
        now,
    )
    .unwrap();
    let transaction = begin_write_transaction(&mut connection).unwrap();
    SqliteAnalysisRepository::create(&transaction, &analysis).unwrap();
    SqliteTokenRepository::create(&transaction, &token).unwrap();
    SqliteExampleRepository::add_collected(&transaction, &example, Some(token.id()), None).unwrap();
    SqliteCardRepository::set_primary_example_if_missing(&transaction, card_id, example.id(), None)
        .unwrap();
    SqliteReviewStateRepository::upsert(&transaction, &state).unwrap();
    SqliteAiProviderRepository::create(&transaction, &provider).unwrap();
    SqliteAiRequestRepository::create(&transaction, &request).unwrap();
    transaction.commit().unwrap();
    assert_eq!(
        SqliteAnalysisRepository::get_by_id(&connection, analysis.id()).unwrap(),
        Some(analysis)
    );
    assert_eq!(
        SqliteExampleRepository::list_for_note(&connection, note_id).unwrap(),
        vec![example.clone()]
    );
    assert_eq!(
        connection
            .query_row(
                "SELECT token_id FROM examples WHERE id=?1",
                [example.id().to_string()],
                |row| row.get::<_, Option<String>>(0),
            )
            .unwrap(),
        Some(token.id().to_string())
    );
    assert_eq!(
        connection
            .query_row(
                "SELECT primary_example_id FROM cards WHERE id=?1",
                [card_id.to_string()],
                |row| row.get::<_, Option<String>>(0),
            )
            .unwrap(),
        Some(example.id().to_string())
    );
    assert_eq!(
        SqliteReviewStateRepository::get_for_card(&connection, card_id).unwrap(),
        Some(state)
    );
    assert_eq!(
        SqliteAiProviderRepository::get_by_id(&connection, provider.id()).unwrap(),
        Some(provider)
    );
    assert_eq!(
        SqliteAiRequestRepository::get_by_id(&connection, request.id()).unwrap(),
        Some(request)
    );
}

#[test]
fn game_and_capture_repositories_round_trip_validated_entities() {
    let (_directory, mut connection) = database();
    let game = Game::new(
        GameId::new(),
        "game".into(),
        Some("2396980".into()),
        Timestamp::now(),
    )
    .unwrap();
    let session = CaptureSession::new(CaptureSessionId::new(), game.id(), Timestamp::now(), None);
    let transaction = begin_write_transaction(&mut connection).unwrap();
    SqliteGameRepository::create(&transaction, &game).unwrap();
    SqliteCaptureSessionRepository::create(&transaction, &session).unwrap();
    transaction.commit().unwrap();

    assert_eq!(
        SqliteGameRepository::get_by_id(&connection, game.id()).unwrap(),
        Some(game)
    );
    assert_eq!(
        SqliteCaptureSessionRepository::get_by_id(&connection, session.id()).unwrap(),
        Some(session)
    );
}

#[test]
fn media_resource_and_reading_override_repositories_round_trip() {
    let (_directory, mut connection) = database();
    let now = Timestamp::now();
    let media_hash = "a".repeat(64);
    let media = MediaAsset::new(
        MediaAssetId::new(),
        media_hash.clone(),
        format!("media/sha256/{media_hash}.png"),
        "image/png".into(),
        now,
    )
    .unwrap();
    let resource = ResourcePackage::new(
        ResourcePackageId::new(),
        "ocr-model".into(),
        "1".into(),
        "https://example.test".into(),
        "Apache-2.0".into(),
        "hash".into(),
        ResourceState::Active,
        now,
    )
    .unwrap();
    let reading = UserReadingOverride::new(
        UserReadingOverrideId::new(),
        "今日".into(),
        Some("今日".into()),
        "きょう".into(),
        now,
    )
    .unwrap();
    let transaction = begin_write_transaction(&mut connection).unwrap();
    SqliteMediaRepository::create(&transaction, &media).unwrap();
    SqliteResourceRepository::create(&transaction, &resource).unwrap();
    SqliteReadingOverrideRepository::create(&transaction, &reading).unwrap();
    transaction.commit().unwrap();
    assert_eq!(
        SqliteMediaRepository::get_by_id(&connection, media.id()).unwrap(),
        Some(media)
    );
    assert_eq!(
        SqliteResourceRepository::get_by_id(&connection, resource.id()).unwrap(),
        Some(resource)
    );
    assert_eq!(
        SqliteReadingOverrideRepository::get_by_id(&connection, reading.id()).unwrap(),
        Some(reading)
    );
}

#[test]
fn reading_override_replace_remove_and_reload_use_one_active_key() {
    let (_directory, mut connection) = database();
    let now = Timestamp::now();
    let first = UserReadingOverride::new(
        UserReadingOverrideId::new(),
        "今日".into(),
        None,
        "きょう".into(),
        now,
    )
    .unwrap();
    let replacement = UserReadingOverride::new(
        UserReadingOverrideId::new(),
        "今日".into(),
        None,
        "こんにち".into(),
        now,
    )
    .unwrap();
    let lemma_specific = UserReadingOverride::new(
        UserReadingOverrideId::new(),
        "今日".into(),
        Some("今日".into()),
        "きょう".into(),
        now,
    )
    .unwrap();

    let transaction = begin_write_transaction(&mut connection).unwrap();
    SqliteReadingOverrideRepository::replace(&transaction, &first).unwrap();
    SqliteReadingOverrideRepository::replace(&transaction, &replacement).unwrap();
    SqliteReadingOverrideRepository::replace(&transaction, &lemma_specific).unwrap();
    transaction.commit().unwrap();

    assert_eq!(
        SqliteReadingOverrideRepository::get_active(&connection, "今日", None).unwrap(),
        Some(replacement.clone())
    );
    assert_eq!(
        SqliteReadingOverrideRepository::list_active(&connection).unwrap(),
        vec![replacement.clone(), lemma_specific]
    );

    let transaction = begin_write_transaction(&mut connection).unwrap();
    assert!(SqliteReadingOverrideRepository::remove_active(&transaction, "今日", None).unwrap());
    transaction.commit().unwrap();
    assert_eq!(
        SqliteReadingOverrideRepository::get_active(&connection, "今日", None).unwrap(),
        None
    );
    assert!(
        SqliteReadingOverrideRepository::get_by_id(&connection, first.id())
            .unwrap()
            .is_some()
    );
}
