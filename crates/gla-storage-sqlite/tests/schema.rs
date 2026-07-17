use gla_storage_sqlite::{open_connection, run_migrations};
use rusqlite::Connection;

fn migrated_database() -> (tempfile::TempDir, Connection) {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("schema.db");
    let mut connection = open_connection(&path).unwrap();
    run_migrations(&mut connection).unwrap();
    (directory, connection)
}

fn names(connection: &Connection, kind: &str) -> Vec<String> {
    connection
        .prepare("SELECT name FROM sqlite_master WHERE type=?1 AND name NOT LIKE 'sqlite_%' ORDER BY name")
        .unwrap()
        .query_map([kind], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

#[test]
fn migrations_create_exactly_the_planned_tables_and_triggers() {
    let (_directory, connection) = migrated_database();
    assert_eq!(
        names(&connection, "table"),
        vec![
            "ai_cache",
            "ai_providers",
            "ai_requests",
            "ai_usage_ledger",
            "analysis_runs",
            "backup_runs",
            "capture_sessions",
            "cards",
            "dictionaries",
            "dictionary_entries",
            "dictionary_versions",
            "examples",
            "game_profiles",
            "games",
            "lexeme_notes",
            "lexeme_senses",
            "media_assets",
            "ocr_runs",
            "resource_packages",
            "review_logs",
            "review_settings",
            "review_states",
            "scheduler_configs",
            "schema_migrations",
            "tokens",
            "user_reading_overrides",
            "utterance_revisions",
            "utterances",
        ]
    );
    assert_eq!(
        names(&connection, "trigger"),
        vec![
            "trg_ai_usage_no_delete",
            "trg_ai_usage_no_update",
            "trg_backup_runs_no_delete",
            "trg_backup_runs_no_update",
            "trg_lexeme_senses_validate_source_insert",
            "trg_lexeme_senses_validate_source_update",
            "trg_media_assets_validate_insert",
            "trg_media_assets_validate_update",
            "trg_review_logs_no_delete",
            "trg_review_logs_no_update",
            "trg_scheduler_configs_no_delete",
            "trg_scheduler_configs_no_update",
            "trg_tokens_no_overlap_insert",
            "trg_tokens_no_overlap_update",
            "trg_utterances_immutable_original",
        ]
    );
}

#[test]
fn phase5_schema_enforces_token_order_override_and_resource_states() {
    let (_directory, connection) = migrated_database();
    let now = "2026-07-15T00:00:00.000Z";
    seed_append_only_graph(&connection);
    connection
        .execute(
            "INSERT INTO analysis_runs(id,revision_id,engine_name,model_version,config_hash,created_at,resource_revision)
             VALUES (?1,?2,'engine','resource','config',?3,'resource')",
            [
                "20000000-0000-4000-8000-000000000001",
                "10000000-0000-4000-8000-000000000004",
                now,
            ],
        )
        .unwrap();
    connection
        .execute(
            "INSERT INTO tokens(id,analysis_run_id,surface,lemma,reading_katakana,reading_hiragana,
             part_of_speech,conjugation,source_range_start,source_range_end,furigana_segments,ordinal,alignment_uncertain)
             VALUES (?1,?2,'日','日',NULL,NULL,'[]',NULL,0,3,'[]',0,0)",
            [
                "20000000-0000-4000-8000-000000000002",
                "20000000-0000-4000-8000-000000000001",
            ],
        )
        .unwrap();
    assert!(
        connection
            .execute(
                "INSERT INTO tokens(id,analysis_run_id,surface,lemma,reading_katakana,reading_hiragana,
                 part_of_speech,conjugation,source_range_start,source_range_end,furigana_segments,ordinal,alignment_uncertain)
                 VALUES (?1,?2,'本','本',NULL,NULL,'[]',NULL,2,6,'[]',1,0)",
                [
                    "20000000-0000-4000-8000-000000000003",
                    "20000000-0000-4000-8000-000000000001",
                ],
            )
            .is_err()
    );

    connection
        .execute(
            "INSERT INTO user_reading_overrides(id,surface,lemma,reading,active,created_at)
             VALUES (?1,'今日',NULL,'きょう',1,?2)",
            ["20000000-0000-4000-8000-000000000004", now],
        )
        .unwrap();
    assert!(
        connection
            .execute(
                "INSERT INTO user_reading_overrides(id,surface,lemma,reading,active,created_at)
                 VALUES (?1,'今日',NULL,'こんにち',1,?2)",
                ["20000000-0000-4000-8000-000000000005", now],
            )
            .is_err()
    );
    assert!(
        connection
            .execute(
                "INSERT INTO resource_packages(id,kind,version,source_url,license_id,checksum,installed,created_at,state)
                 VALUES (?1,'dict','v1','https://example.test','MIT','abc',0,?2,'partial')",
                ["20000000-0000-4000-8000-000000000006", now],
            )
            .is_err()
    );
}

#[test]
fn schema_enforces_shapes_ranges_and_identity_uniqueness() {
    let (_directory, connection) = migrated_database();
    let now = "2026-07-15T00:00:00.000Z";
    connection
        .execute(
            "INSERT INTO games(id,title,platform_identifier,created_at) VALUES (?1,'game',NULL,?2)",
            ["00000000-0000-4000-8000-000000000001", now],
        )
        .unwrap();

    assert!(connection.execute(
        "INSERT INTO game_profiles(id,game_id,name,region_x,region_y,region_width,region_height,created_at)
         VALUES (?1,?2,'bad',0.8,0.1,0.3,0.2,?3)",
        ["00000000-0000-4000-8000-000000000002", "00000000-0000-4000-8000-000000000001", now],
    ).is_err());

    assert!(connection.execute(
        "INSERT INTO dictionaries(id,title,revision,source_url,source_language,target_languages,
         license_id,attribution,format,checksum,enabled,priority,created_at)
         VALUES (?1,'d','1','https://example.test','ja','{}','MIT','','json','abc',2,0,?2)",
        ["00000000-0000-4000-8000-000000000003", now],
    ).is_err());

    connection
        .execute(
            "INSERT INTO lexeme_notes(id,lemma,reading,created_at) VALUES (?1,'猫','',?2)",
            ["00000000-0000-4000-8000-000000000004", now],
        )
        .unwrap();
    assert!(
        connection
            .execute(
                "INSERT INTO lexeme_notes(id,lemma,reading,created_at) VALUES (?1,'猫','',?2)",
                ["00000000-0000-4000-8000-000000000005", now],
            )
            .is_err()
    );
}

#[test]
fn phase6_schema_rejects_non_content_addressed_media() {
    let (_directory, connection) = migrated_database();
    let now = "2026-07-17T00:00:00.000Z";

    assert!(
        connection
            .execute(
                "INSERT INTO media_assets(
                     id,content_hash,relative_path,media_type,created_at
                 ) VALUES (?1,'short','media/sha256/short.png','image/png',?2)",
                ["30000000-0000-4000-8000-000000000001", now],
            )
            .is_err()
    );

    let hash = "a".repeat(64);
    connection
        .execute(
            "INSERT INTO media_assets(
                 id,content_hash,relative_path,media_type,created_at
             ) VALUES (?1,?2,?3,'image/png',?4)",
            [
                "30000000-0000-4000-8000-000000000002",
                hash.as_str(),
                format!("media/sha256/{hash}.png").as_str(),
                now,
            ],
        )
        .unwrap();
}

#[test]
fn phase6_schema_rejects_source_senses_without_complete_provenance_snapshots() {
    let (_directory, connection) = migrated_database();
    let now = "2026-07-17T00:00:00.000Z";
    let note_id = "40000000-0000-4000-8000-000000000001";
    connection
        .execute(
            "INSERT INTO lexeme_notes(id,lemma,reading,created_at) VALUES (?1,'猫','ねこ',?2)",
            [note_id, now],
        )
        .unwrap();

    assert!(
        connection
            .execute(
                "INSERT INTO lexeme_senses(
                 id,lexeme_note_id,sense_label,dictionary_entry_id,definition_snapshot,
                 created_at,sense_key,source_dictionary_id,source_dictionary_version,
                 source_entry_key,source_sense_ordinal,original_definition_snapshot,
                 displayed_definition_snapshot,source_title,source_license,attribution_url,
                 transform_metadata_json,user_modified
             ) VALUES (
                 ?1,?2,'',NULL,'猫',?3,'source:dictionary:3:猫:0',
                 'dictionary','2026.07','猫',0,'貓','猫','',
                 'CC-BY-SA-4.0','https://example.invalid/猫','{}',0
             )",
                ["40000000-0000-4000-8000-000000000002", note_id, now],
            )
            .is_err()
    );
}

fn seed_append_only_graph(connection: &Connection) {
    connection.execute_batch(
        "INSERT INTO games VALUES ('10000000-0000-4000-8000-000000000001','game',NULL,'2026-07-15T00:00:00.000Z');
         INSERT INTO capture_sessions VALUES ('10000000-0000-4000-8000-000000000002','10000000-0000-4000-8000-000000000001','2026-07-15T00:00:00.000Z',NULL);
         INSERT INTO utterances VALUES ('10000000-0000-4000-8000-000000000003','10000000-0000-4000-8000-000000000002','原文',NULL,'2026-07-15T00:00:00.000Z');
         INSERT INTO utterance_revisions VALUES ('10000000-0000-4000-8000-000000000004','10000000-0000-4000-8000-000000000003',0,'原文','initial_ocr','2026-07-15T00:00:00.000Z');
         INSERT INTO lexeme_notes VALUES ('10000000-0000-4000-8000-000000000005','猫','ねこ','2026-07-15T00:00:00.000Z');
         INSERT INTO lexeme_senses(
             id,lexeme_note_id,sense_label,dictionary_entry_id,
             definition_snapshot,created_at
         ) VALUES ('10000000-0000-4000-8000-000000000006','10000000-0000-4000-8000-000000000005','',NULL,'cat','2026-07-15T00:00:00.000Z');
         INSERT INTO cards(
             id,lexeme_sense_id,card_type,definition_snapshot,media_asset_id,
             created_at,deleted_at
         ) VALUES ('10000000-0000-4000-8000-000000000007','10000000-0000-4000-8000-000000000006','recognition','cat',NULL,'2026-07-15T00:00:00.000Z',NULL);
         INSERT INTO review_logs(
             id,card_id,rating,reviewed_at,elapsed_days,scheduled_days,
             stability,difficulty
         ) VALUES ('10000000-0000-4000-8000-000000000008','10000000-0000-4000-8000-000000000007','good','2026-07-15T00:00:00.000Z',0,1,1.0,1.0);
         INSERT INTO ai_providers VALUES ('10000000-0000-4000-8000-000000000009','provider','https://example.test','model','2026-07-15T00:00:00.000Z');
         INSERT INTO ai_requests VALUES ('10000000-0000-4000-8000-000000000010','10000000-0000-4000-8000-000000000009','10000000-0000-4000-8000-000000000002','10000000-0000-4000-8000-000000000004','zh-CN','p1','s1','2026-07-15T00:00:00.000Z');
         INSERT INTO ai_usage_ledger VALUES ('10000000-0000-4000-8000-000000000011','10000000-0000-4000-8000-000000000010','10000000-0000-4000-8000-000000000009','model',1,10,5,'reported',NULL,'2026-07-15T00:00:00.000Z');"
    ).unwrap();
}

#[test]
fn immutable_and_append_only_rows_are_protected_by_triggers_and_restrict_fks() {
    let (_directory, connection) = migrated_database();
    seed_append_only_graph(&connection);

    assert!(
        connection
            .execute("UPDATE utterances SET original_text='changed'", [])
            .is_err()
    );
    assert!(
        connection
            .execute("UPDATE review_logs SET rating='easy'", [])
            .is_err()
    );
    assert!(connection.execute("DELETE FROM review_logs", []).is_err());
    assert!(
        connection
            .execute("UPDATE ai_usage_ledger SET input_tokens=99", [])
            .is_err()
    );
    assert!(
        connection
            .execute("DELETE FROM ai_usage_ledger", [])
            .is_err()
    );
    assert!(connection.execute("DELETE FROM cards", []).is_err());
    assert!(connection.execute("DELETE FROM ai_requests", []).is_err());
    assert!(
        connection
            .execute("DELETE FROM capture_sessions", [])
            .is_err()
    );
}
