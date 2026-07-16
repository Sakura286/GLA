use gla_application::{
    AnalysisLimits, AppPaths, Phase5ResourceInstaller, ResourceInstallStage, analyze_revision,
    build_lookup_candidates, load_phase5_analyzer, open_phase5_dictionary,
};
use gla_dictionary::CancellationToken;
use gla_domain::{
    CaptureSession, CaptureSessionId, Game, GameId, Timestamp, Utterance, UtteranceId,
};
use gla_storage_sqlite::{
    SqliteCaptureSessionRepository, SqliteCompleteAnalysisRepository, SqliteGameRepository,
    SqliteUtteranceRepository, begin_write_transaction, open_connection, run_migrations,
};
use tempfile::tempdir;

#[test]
#[ignore = "requires all manifest-pinned Phase 5 production resources"]
fn real_offline_install_builds_and_activates_complete_resource_set() {
    let root = tempdir().unwrap();
    let paths = AppPaths {
        config: root.path().join("config"),
        data: root.path().join("data"),
        state: root.path().join("state"),
        cache: root.path().join("cache"),
        runtime: Some(root.path().join("runtime")),
    };
    let analyzer = std::env::var_os("GLA_ANALYZER_ARCHIVE").expect("set GLA_ANALYZER_ARCHIVE");
    let simplified =
        std::env::var_os("GLA_WIKTIONARY_SIMPLIFIED").expect("set GLA_WIKTIONARY_SIMPLIFIED");
    let traditional =
        std::env::var_os("GLA_WIKTIONARY_TRADITIONAL").expect("set GLA_WIKTIONARY_TRADITIONAL");
    let mut last_stage = None;
    let result = Phase5ResourceInstaller::new(&paths)
        .unwrap()
        .install_offline(
            analyzer,
            simplified,
            traditional,
            &CancellationToken::new(),
            |event| last_stage = Some(event.stage),
        )
        .unwrap();

    assert_eq!(result.dictionary_entries(), 119_292);
    assert_eq!(last_stage, Some(ResourceInstallStage::Activate));
    assert!(paths.data.join("resources/phase5-active").is_file());
    let analyzer = load_phase5_analyzer(&paths).unwrap();
    assert_eq!(analyzer.descriptor().engine_name(), "vibrato-0.5.2");
    let dictionary = open_phase5_dictionary(&paths).unwrap();
    assert_eq!(dictionary.entry_count(), 119_292);

    let mut connection = open_connection(&paths.data.join("gla.sqlite3")).unwrap();
    run_migrations(&mut connection).unwrap();
    let now = Timestamp::now();
    let game = Game::new(GameId::new(), "synthetic".into(), None, now).unwrap();
    let session = CaptureSession::new(CaptureSessionId::new(), game.id(), now, None);
    let utterance = Utterance::new(
        UtteranceId::new(),
        session.id(),
        "今日は猫です".into(),
        None,
        now,
    )
    .unwrap();
    let transaction = begin_write_transaction(&mut connection).unwrap();
    SqliteGameRepository::create(&transaction, &game).unwrap();
    SqliteCaptureSessionRepository::create(&transaction, &session).unwrap();
    let revision = SqliteUtteranceRepository::create(&transaction, &utterance).unwrap();
    transaction.commit().unwrap();
    let completed = analyze_revision(
        &analyzer,
        &revision,
        &[],
        AnalysisLimits::default(),
        Timestamp::now(),
    )
    .unwrap();
    SqliteCompleteAnalysisRepository::record(&mut connection, completed.run(), completed.tokens())
        .unwrap();
    let token = completed
        .tokens()
        .iter()
        .find(|token| token.surface() == "猫")
        .unwrap();
    let candidates = build_lookup_candidates(token, false, &[]).unwrap();
    let results = dictionary.lookup(&candidates, 20).unwrap();
    assert!(!results.is_empty());
    assert!(results.iter().any(|result| !result.glosses().is_empty()));
    assert!(
        results
            .iter()
            .any(|result| result.attribution_url().is_some())
    );
}
