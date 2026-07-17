use gla_application::validate_collection_token_revision;
use gla_domain::{
    AnalysisRun, AnalysisRunId, CaptureSessionId, GameId, TextRange, Timestamp, Token, TokenId,
    Utterance, UtteranceId,
};
use gla_storage_sqlite::{
    SqliteCompleteAnalysisRepository, SqliteUtteranceRepository, begin_write_transaction,
    open_connection, run_migrations,
};

#[test]
fn collection_input_accepts_a_persisted_token_for_its_exact_revision() {
    let directory = tempfile::tempdir().unwrap();
    let database_path = directory.path().join("gla.sqlite3");
    let mut connection = open_connection(&database_path).unwrap();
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
    let utterance = Utterance::new(UtteranceId::new(), session, "日本".into(), None, now).unwrap();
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

    assert!(validate_collection_token_revision(&database_path, token.id(), revision.id()).is_ok());
}
