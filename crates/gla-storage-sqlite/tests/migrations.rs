use gla_storage_sqlite::{LATEST_SCHEMA_VERSION, StorageError, open_connection, run_migrations};

#[test]
fn migration_runner_is_idempotent_and_records_latest_version() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("gla.db");
    let mut connection = open_connection(&path).unwrap();

    run_migrations(&mut connection).unwrap();
    run_migrations(&mut connection).unwrap();

    let versions: Vec<i64> = connection
        .prepare("SELECT version FROM schema_migrations ORDER BY version")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(versions, (1..=LATEST_SCHEMA_VERSION).collect::<Vec<_>>());
}

#[test]
fn migration_runner_rejects_a_database_from_a_newer_application() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("future.db");
    let mut connection = open_connection(&path).unwrap();
    run_migrations(&mut connection).unwrap();
    connection
        .execute(
            "INSERT INTO schema_migrations(version, description, applied_at) VALUES (?1, 'future', '2026-07-15T00:00:00.000Z')",
            [LATEST_SCHEMA_VERSION + 1],
        )
        .unwrap();

    assert!(matches!(
        run_migrations(&mut connection),
        Err(StorageError::DatabaseVersionTooNew { .. })
    ));
}

#[test]
fn phase4_migration_adds_ocr_provenance_without_changing_original_text() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("phase4.db");
    let mut connection = open_connection(&path).unwrap();

    run_migrations(&mut connection).unwrap();

    let columns: Vec<String> = connection
        .prepare("SELECT name FROM pragma_table_info('ocr_runs') ORDER BY cid")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(
        columns,
        vec![
            "id",
            "utterance_id",
            "generation_id",
            "engine_name",
            "model_version",
            "confidence",
            "elapsed_ms",
            "created_at",
        ]
    );
    assert_eq!(LATEST_SCHEMA_VERSION, 5);
}

#[test]
fn phase5_migration_preserves_phase4_rows_and_normalizes_new_state() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("phase4-to-phase5.db");
    let mut connection = open_connection(&path).unwrap();
    connection
        .execute_batch(include_str!("../src/sql/migration_v1.sql"))
        .unwrap();
    connection
        .execute_batch(include_str!("../src/sql/migration_v2.sql"))
        .unwrap();
    connection
        .execute_batch(
            "CREATE TABLE schema_migrations (
                 version INTEGER PRIMARY KEY,
                 description TEXT NOT NULL,
                 applied_at TEXT NOT NULL
             );
             INSERT INTO schema_migrations VALUES
                 (1, 'initial domain schema', '2026-07-15T00:00:00.000Z'),
                 (2, 'reader OCR provenance and history index', '2026-07-15T00:00:01.000Z');
             INSERT INTO games VALUES
                 ('10000000-0000-4000-8000-000000000001','game',NULL,'2026-07-15T00:00:00.000Z');
             INSERT INTO capture_sessions VALUES
                 ('10000000-0000-4000-8000-000000000002','10000000-0000-4000-8000-000000000001','2026-07-15T00:00:00.000Z',NULL);
             INSERT INTO utterances VALUES
                 ('10000000-0000-4000-8000-000000000003','10000000-0000-4000-8000-000000000002','日本',NULL,'2026-07-15T00:00:00.000Z');
             INSERT INTO utterance_revisions VALUES
                 ('10000000-0000-4000-8000-000000000004','10000000-0000-4000-8000-000000000003',0,'日本','initial_ocr','2026-07-15T00:00:00.000Z');
             INSERT INTO analysis_runs VALUES
                 ('10000000-0000-4000-8000-000000000005','10000000-0000-4000-8000-000000000004','engine','resource-v1','config','2026-07-15T00:00:00.000Z');
             INSERT INTO tokens VALUES
                 ('10000000-0000-4000-8000-000000000006','10000000-0000-4000-8000-000000000005','日','日',NULL,NULL,'[]',NULL,0,3,'[]'),
                 ('10000000-0000-4000-8000-000000000007','10000000-0000-4000-8000-000000000005','本','本',NULL,NULL,'[]',NULL,3,6,'[]');
             INSERT INTO dictionaries VALUES
                 ('10000000-0000-4000-8000-000000000008','dict','v1','https://example.test','ja','[\"zh\"]','MIT','credit','json','abc',1,5,'2026-07-15T00:00:00.000Z');
             INSERT INTO dictionary_entries VALUES
                 ('10000000-0000-4000-8000-000000000009','10000000-0000-4000-8000-000000000008','entry','[\"日本\"]','[]','[\"Japan\"]',NULL);
             INSERT INTO resource_packages VALUES
                 ('10000000-0000-4000-8000-000000000010','analyzer','v1','https://example.test','MIT','abc',1,'2026-07-15T00:00:00.000Z');
             INSERT INTO user_reading_overrides VALUES
                 ('10000000-0000-4000-8000-000000000011','今日','きょう','2026-07-15T00:00:00.000Z'),
                 ('10000000-0000-4000-8000-000000000012','今日','こんにち','2026-07-15T00:00:01.000Z');
             INSERT INTO lexeme_notes VALUES
                 ('10000000-0000-4000-8000-000000000013','学ぶ','まなぶ','2026-07-15T00:00:00.000Z');
             INSERT INTO lexeme_senses VALUES
                 ('10000000-0000-4000-8000-000000000014','10000000-0000-4000-8000-000000000013','legacy-sense',NULL,'学习','2026-07-15T00:00:00.000Z');
             INSERT INTO cards VALUES
                 ('10000000-0000-4000-8000-000000000015','10000000-0000-4000-8000-000000000014','recognition','学习',NULL,'2026-07-15T00:00:00.000Z',NULL);
             INSERT INTO review_states VALUES
                 ('10000000-0000-4000-8000-000000000016','10000000-0000-4000-8000-000000000015','2026-07-15T00:00:00.000Z',0.0,0.0,0,0,0,0,'2026-07-15T00:00:00.000Z');
             INSERT INTO review_logs VALUES
                 ('10000000-0000-4000-8000-000000000017','10000000-0000-4000-8000-000000000015','good','2026-07-15T00:00:00.000Z',0,1,2.0,3.0);",
        )
        .unwrap();

    run_migrations(&mut connection).unwrap();

    let analysis: (String, String) = connection
        .query_row(
            "SELECT resource_revision, config_hash FROM analysis_runs",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(analysis, ("resource-v1".into(), "config".into()));
    let tokens: Vec<(i64, i64)> = connection
        .prepare("SELECT ordinal, alignment_uncertain FROM tokens ORDER BY ordinal")
        .unwrap()
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(tokens, vec![(0, 0), (1, 0)]);
    let dictionary_version: (String, String) = connection
        .query_row(
            "SELECT version, state FROM dictionary_versions",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(dictionary_version, ("v1".into(), "active".into()));
    let entry_count: i64 = connection
        .query_row("SELECT COUNT(*) FROM dictionary_entries", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(entry_count, 1);
    let resource_state: String = connection
        .query_row("SELECT state FROM resource_packages", [], |row| row.get(0))
        .unwrap();
    assert_eq!(resource_state, "installed");
    let overrides: Vec<(String, i64)> = connection
        .prepare("SELECT reading, active FROM user_reading_overrides ORDER BY created_at")
        .unwrap()
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(
        overrides,
        vec![("きょう".into(), 0), ("こんにち".into(), 1)]
    );
    let legacy_sense: (String, i64) = connection
        .query_row(
            "SELECT sense_key, user_modified FROM lexeme_senses",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(
        legacy_sense,
        ("legacy:10000000-0000-4000-8000-000000000014".into(), 1)
    );
    let legacy_state: (String, Option<f64>, Option<String>) = connection
        .query_row(
            "SELECT scheduler_config_id, stability, last_reviewed_at FROM review_states",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .unwrap();
    assert_eq!(
        legacy_state,
        ("00000000-0000-4000-8000-000000000004".into(), None, None)
    );
    let legacy_log: (String, String, String) = connection
        .query_row(
            "SELECT prompt_id, parameters_hash, quota_class FROM review_logs",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .unwrap();
    assert_eq!(
        legacy_log,
        (
            "legacy:10000000-0000-4000-8000-000000000017".into(),
            "legacy_unversioned".into(),
            "legacy_unclassified".into()
        )
    );
}

#[test]
fn phase6_migration_adds_versioned_scheduler_settings() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("phase6.db");
    let mut connection = open_connection(&path).unwrap();

    run_migrations(&mut connection).unwrap();

    let versions: Vec<i64> = connection
        .prepare("SELECT version FROM schema_migrations ORDER BY version")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(versions, vec![1, 2, 3, 4, 5]);

    let legacy_config: (String, String, String) = connection
        .query_row(
            "SELECT algorithm, wrapper_policy_version, upstream_crate_version
             FROM scheduler_configs",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .unwrap();
    assert_eq!(
        legacy_config,
        (
            "legacy_unversioned".into(),
            "legacy_unversioned".into(),
            "legacy_unversioned".into()
        )
    );

    let settings: (i64, i64) = connection
        .query_row(
            "SELECT new_limit, review_limit FROM review_settings WHERE id = 1",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(settings, (20, 200));
}

#[test]
fn phase6_migration_adds_exact_collection_identity_columns() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("phase6-collection.db");
    let mut connection = open_connection(&path).unwrap();

    run_migrations(&mut connection).unwrap();

    let columns = |table: &str| -> Vec<String> {
        connection
            .prepare(&format!(
                "SELECT name FROM pragma_table_info('{table}') ORDER BY cid"
            ))
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    };

    let sense_columns = columns("lexeme_senses");
    for expected in [
        "sense_key",
        "source_dictionary_id",
        "source_dictionary_version",
        "source_entry_key",
        "source_sense_ordinal",
        "original_definition_snapshot",
        "displayed_definition_snapshot",
        "source_title",
        "source_license",
        "attribution_url",
        "transform_metadata_json",
        "user_modified",
    ] {
        assert!(sense_columns.iter().any(|column| column == expected));
    }
    assert!(
        columns("examples")
            .iter()
            .any(|column| column == "token_id")
    );
    assert!(
        columns("examples")
            .iter()
            .any(|column| column == "media_asset_id")
    );
    assert!(
        columns("cards")
            .iter()
            .any(|column| column == "primary_example_id")
    );
    assert!(
        columns("resource_packages")
            .iter()
            .any(|column| column == "origin")
    );
}

#[test]
fn phase6_migration_versions_review_state_and_log_rows() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("phase6-review.db");
    let mut connection = open_connection(&path).unwrap();

    run_migrations(&mut connection).unwrap();

    let columns = |table: &str| -> Vec<String> {
        connection
            .prepare(&format!(
                "SELECT name FROM pragma_table_info('{table}') ORDER BY cid"
            ))
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    };
    let state_columns = columns("review_states");
    for expected in ["scheduler_config_id", "state_revision", "last_reviewed_at"] {
        assert!(state_columns.iter().any(|column| column == expected));
    }
    let log_columns = columns("review_logs");
    for expected in [
        "prompt_id",
        "scheduler_config_id",
        "parameters_hash",
        "state_revision_before",
        "state_revision_after",
        "due_at_before",
        "due_at_after",
        "study_day",
        "utc_offset_minutes",
        "quota_class",
    ] {
        assert!(log_columns.iter().any(|column| column == expected));
    }
}

#[test]
fn backup_metadata_migration_adds_append_only_backup_runs() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("backup-metadata.db");
    let mut connection = open_connection(&path).unwrap();

    run_migrations(&mut connection).unwrap();

    let columns: Vec<String> = connection
        .prepare("SELECT name FROM pragma_table_info('backup_runs') ORDER BY cid")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(
        columns,
        vec![
            "id",
            "trigger_kind",
            "outcome",
            "file_name",
            "size_bytes",
            "started_at",
            "finished_at",
            "failure_reason",
        ]
    );

    connection
        .execute(
            "INSERT INTO backup_runs(
                 id, trigger_kind, outcome, file_name, size_bytes,
                 started_at, finished_at, failure_reason
             ) VALUES (
                 '10000000-0000-4000-8000-000000000001', 'daily', 'succeeded',
                 'gla-backup-20260717T000000.000Z.sqlite3', 4096,
                 '2026-07-17T00:00:00.000Z', '2026-07-17T00:00:01.000Z', NULL
             )",
            [],
        )
        .unwrap();

    assert!(
        connection
            .execute(
                "UPDATE backup_runs SET outcome = 'failed'
                 WHERE id = '10000000-0000-4000-8000-000000000001'",
                [],
            )
            .is_err(),
        "backup_runs must reject updates"
    );
    assert!(
        connection
            .execute(
                "DELETE FROM backup_runs
                 WHERE id = '10000000-0000-4000-8000-000000000001'",
                [],
            )
            .is_err(),
        "backup_runs must reject deletes"
    );
    assert!(
        connection
            .execute(
                "INSERT INTO backup_runs(
                     id, trigger_kind, outcome, file_name, size_bytes,
                     started_at, finished_at, failure_reason
                 ) VALUES (
                     '10000000-0000-4000-8000-000000000002', 'daily', 'unknown',
                     NULL, NULL,
                     '2026-07-17T00:00:00.000Z', '2026-07-17T00:00:01.000Z', NULL
                 )",
                [],
            )
            .is_err(),
        "backup_runs must reject unknown outcomes"
    );
}
