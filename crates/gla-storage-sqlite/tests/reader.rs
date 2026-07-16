use gla_domain::{CaptureSessionId, OcrRun, OcrRunId, Timestamp, Utterance, UtteranceId};
use gla_storage_sqlite::{
    SqliteReaderRepository, SqliteUtteranceRepository, open_connection, run_migrations,
};

#[test]
fn recording_recognition_atomically_preserves_original_revision_and_provenance() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("reader.db");
    let mut connection = open_connection(&path).unwrap();
    run_migrations(&mut connection).unwrap();
    let captured_at = Timestamp::now();
    let session_id = CaptureSessionId::new();
    connection
        .execute_batch(&format!(
            "INSERT INTO games VALUES ('00000000-0000-4000-8000-000000000001','Fate',NULL,'{}');
             INSERT INTO capture_sessions VALUES ('{}','00000000-0000-4000-8000-000000000001','{}',NULL);",
            captured_at.to_storage_string(),
            session_id,
            captured_at.to_storage_string(),
        ))
        .unwrap();
    let utterance_id = UtteranceId::new();
    let utterance = Utterance::new(
        utterance_id,
        session_id,
        "OCR original".into(),
        None,
        captured_at,
    )
    .unwrap();
    let run = OcrRun::new(
        OcrRunId::new(),
        utterance_id,
        7,
        "meikiocr-rust".into(),
        "pinned-model".into(),
        Some(0.81),
        123,
        captured_at,
    )
    .unwrap();

    SqliteReaderRepository::record_recognition(&mut connection, &utterance, &run).unwrap();

    let stored: (String, String, i64, String, f64, i64) = connection
        .query_row(
            "SELECT u.original_text,r.corrected_text,o.generation_id,o.model_version,o.confidence,o.elapsed_ms
             FROM utterances u
             JOIN utterance_revisions r ON r.utterance_id=u.id AND r.revision_number=0
             JOIN ocr_runs o ON o.utterance_id=u.id
             WHERE u.id=?1",
            [utterance_id.to_string()],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?, row.get(5)?)),
        )
        .unwrap();
    assert_eq!(stored.0, "OCR original");
    assert_eq!(stored.1, "OCR original");
    assert_eq!(stored.2, 7);
    assert_eq!(stored.3, "pinned-model");
    assert!((stored.4 - 0.81).abs() < f64::EPSILON);
    assert_eq!(stored.5, 123);
}

#[test]
fn session_history_uses_latest_revision_without_overwriting_original() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("history.db");
    let mut connection = open_connection(&path).unwrap();
    run_migrations(&mut connection).unwrap();
    let captured_at = Timestamp::now();
    let session_id = CaptureSessionId::new();
    connection
        .execute_batch(&format!(
            "INSERT INTO games VALUES ('00000000-0000-4000-8000-000000000001','Fate',NULL,'{}');
             INSERT INTO capture_sessions VALUES ('{}','00000000-0000-4000-8000-000000000001','{}',NULL);",
            captured_at.to_storage_string(),
            session_id,
            captured_at.to_storage_string(),
        ))
        .unwrap();
    let utterance_id = UtteranceId::new();
    let utterance = Utterance::new(
        utterance_id,
        session_id,
        "OCR original".into(),
        None,
        captured_at,
    )
    .unwrap();
    let run = OcrRun::new(
        OcrRunId::new(),
        utterance_id,
        3,
        "meikiocr-rust".into(),
        "pinned-model".into(),
        Some(0.72),
        99,
        captured_at,
    )
    .unwrap();
    SqliteReaderRepository::record_recognition(&mut connection, &utterance, &run).unwrap();
    SqliteUtteranceRepository::append_revision(
        &mut connection,
        utterance_id,
        "user correction".into(),
        "user_edit".into(),
        Timestamp::now(),
    )
    .unwrap();

    let history = SqliteReaderRepository::list_session(&connection, session_id).unwrap();

    assert_eq!(history.len(), 1);
    assert_eq!(history[0].original_text, "OCR original");
    assert_eq!(history[0].current_text, "user correction");
    assert_eq!(history[0].revision_number, 1);
    assert_eq!(history[0].generation_id, 3);
    assert_eq!(history[0].confidence, Some(0.72));
}
