CREATE TABLE ocr_runs (
    id TEXT PRIMARY KEY,
    utterance_id TEXT NOT NULL UNIQUE REFERENCES utterances(id) ON DELETE CASCADE,
    generation_id INTEGER NOT NULL CHECK (generation_id > 0),
    engine_name TEXT NOT NULL CHECK (engine_name <> ''),
    model_version TEXT NOT NULL CHECK (model_version <> ''),
    confidence REAL CHECK (confidence IS NULL OR (confidence >= 0.0 AND confidence <= 1.0)),
    elapsed_ms INTEGER NOT NULL CHECK (elapsed_ms >= 0),
    created_at TEXT NOT NULL
);

CREATE INDEX idx_utterances_session_history
    ON utterances(capture_session_id, captured_at, id);
