CREATE TABLE games (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL CHECK (title <> ''),
    platform_identifier TEXT,
    created_at TEXT NOT NULL
);

CREATE TABLE game_profiles (
    id TEXT PRIMARY KEY,
    game_id TEXT NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    name TEXT NOT NULL CHECK (name <> ''),
    region_x REAL NOT NULL,
    region_y REAL NOT NULL,
    region_width REAL NOT NULL,
    region_height REAL NOT NULL,
    created_at TEXT NOT NULL,
    CHECK (region_x >= 0.0 AND region_y >= 0.0),
    CHECK (region_width > 0.0 AND region_height > 0.0),
    CHECK (region_x <= 1.0 - region_width AND region_y <= 1.0 - region_height)
);

CREATE TABLE capture_sessions (
    id TEXT PRIMARY KEY,
    game_id TEXT NOT NULL REFERENCES games(id) ON DELETE RESTRICT,
    started_at TEXT NOT NULL,
    ended_at TEXT,
    CHECK (ended_at IS NULL OR ended_at >= started_at)
);

CREATE TABLE utterances (
    id TEXT PRIMARY KEY,
    capture_session_id TEXT NOT NULL REFERENCES capture_sessions(id) ON DELETE RESTRICT,
    original_text TEXT NOT NULL CHECK (original_text <> ''),
    speaker TEXT,
    captured_at TEXT NOT NULL
);

CREATE TABLE utterance_revisions (
    id TEXT PRIMARY KEY,
    utterance_id TEXT NOT NULL REFERENCES utterances(id) ON DELETE CASCADE,
    revision_number INTEGER NOT NULL CHECK (revision_number >= 0),
    corrected_text TEXT NOT NULL CHECK (corrected_text <> ''),
    reason TEXT NOT NULL CHECK (reason <> ''),
    created_at TEXT NOT NULL,
    UNIQUE (utterance_id, revision_number)
);

CREATE TABLE analysis_runs (
    id TEXT PRIMARY KEY,
    revision_id TEXT NOT NULL REFERENCES utterance_revisions(id) ON DELETE RESTRICT,
    engine_name TEXT NOT NULL CHECK (engine_name <> ''),
    model_version TEXT NOT NULL CHECK (model_version <> ''),
    config_hash TEXT NOT NULL CHECK (config_hash <> ''),
    created_at TEXT NOT NULL
);

CREATE TABLE tokens (
    id TEXT PRIMARY KEY,
    analysis_run_id TEXT NOT NULL REFERENCES analysis_runs(id) ON DELETE CASCADE,
    surface TEXT NOT NULL CHECK (surface <> ''),
    lemma TEXT NOT NULL CHECK (lemma <> ''),
    reading_katakana TEXT,
    reading_hiragana TEXT,
    part_of_speech TEXT NOT NULL CHECK (json_valid(part_of_speech) AND json_type(part_of_speech) = 'array'),
    conjugation TEXT,
    source_range_start INTEGER NOT NULL CHECK (source_range_start >= 0),
    source_range_end INTEGER NOT NULL CHECK (source_range_end >= source_range_start),
    furigana_segments TEXT NOT NULL CHECK (json_valid(furigana_segments) AND json_type(furigana_segments) = 'array')
);

CREATE TABLE dictionaries (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL CHECK (title <> ''),
    revision TEXT NOT NULL CHECK (revision <> ''),
    source_url TEXT NOT NULL CHECK (source_url <> ''),
    source_language TEXT NOT NULL CHECK (source_language <> ''),
    target_languages TEXT NOT NULL CHECK (json_valid(target_languages) AND json_type(target_languages) = 'array'),
    license_id TEXT NOT NULL CHECK (license_id <> ''),
    attribution TEXT NOT NULL,
    format TEXT NOT NULL CHECK (format <> ''),
    checksum TEXT NOT NULL CHECK (checksum <> ''),
    enabled INTEGER NOT NULL CHECK (enabled IN (0, 1)),
    priority INTEGER NOT NULL,
    created_at TEXT NOT NULL
);

CREATE TABLE dictionary_entries (
    id TEXT PRIMARY KEY,
    dictionary_id TEXT NOT NULL REFERENCES dictionaries(id) ON DELETE CASCADE,
    entry_key TEXT NOT NULL CHECK (entry_key <> ''),
    headwords TEXT NOT NULL CHECK (json_valid(headwords) AND json_type(headwords) = 'array'),
    readings TEXT NOT NULL CHECK (json_valid(readings) AND json_type(readings) = 'array'),
    senses TEXT NOT NULL CHECK (json_valid(senses) AND json_type(senses) = 'array'),
    raw_payload TEXT CHECK (raw_payload IS NULL OR (json_valid(raw_payload) AND json_type(raw_payload) = 'object')),
    UNIQUE (dictionary_id, entry_key)
);

CREATE TABLE lexeme_notes (
    id TEXT PRIMARY KEY,
    lemma TEXT NOT NULL CHECK (lemma <> ''),
    reading TEXT NOT NULL,
    created_at TEXT NOT NULL,
    UNIQUE (lemma, reading)
);

CREATE TABLE lexeme_senses (
    id TEXT PRIMARY KEY,
    lexeme_note_id TEXT NOT NULL REFERENCES lexeme_notes(id) ON DELETE CASCADE,
    sense_label TEXT NOT NULL,
    dictionary_entry_id TEXT REFERENCES dictionary_entries(id) ON DELETE SET NULL,
    definition_snapshot TEXT NOT NULL CHECK (definition_snapshot <> ''),
    created_at TEXT NOT NULL,
    UNIQUE (lexeme_note_id, sense_label)
);

CREATE TABLE examples (
    id TEXT PRIMARY KEY,
    lexeme_note_id TEXT NOT NULL REFERENCES lexeme_notes(id) ON DELETE CASCADE,
    revision_id TEXT NOT NULL REFERENCES utterance_revisions(id) ON DELETE RESTRICT,
    created_at TEXT NOT NULL,
    UNIQUE (lexeme_note_id, revision_id)
);

CREATE TABLE media_assets (
    id TEXT PRIMARY KEY,
    content_hash TEXT NOT NULL UNIQUE CHECK (content_hash <> ''),
    relative_path TEXT NOT NULL CHECK (relative_path <> ''),
    media_type TEXT NOT NULL CHECK (media_type <> ''),
    created_at TEXT NOT NULL
);

CREATE TABLE cards (
    id TEXT PRIMARY KEY,
    lexeme_sense_id TEXT NOT NULL REFERENCES lexeme_senses(id) ON DELETE CASCADE,
    card_type TEXT NOT NULL CHECK (card_type IN ('recognition')),
    definition_snapshot TEXT NOT NULL CHECK (definition_snapshot <> ''),
    media_asset_id TEXT REFERENCES media_assets(id) ON DELETE SET NULL,
    created_at TEXT NOT NULL,
    deleted_at TEXT,
    UNIQUE (lexeme_sense_id, card_type)
);

CREATE TABLE review_states (
    id TEXT PRIMARY KEY,
    card_id TEXT NOT NULL UNIQUE REFERENCES cards(id) ON DELETE CASCADE,
    due_at TEXT NOT NULL,
    stability REAL NOT NULL CHECK (stability >= 0.0),
    difficulty REAL NOT NULL CHECK (difficulty >= 0.0),
    elapsed_days INTEGER NOT NULL CHECK (elapsed_days >= 0),
    scheduled_days INTEGER NOT NULL CHECK (scheduled_days >= 0),
    review_count INTEGER NOT NULL CHECK (review_count >= 0),
    lapse_count INTEGER NOT NULL CHECK (lapse_count >= 0),
    updated_at TEXT NOT NULL
);

CREATE TABLE review_logs (
    id TEXT PRIMARY KEY,
    card_id TEXT NOT NULL REFERENCES cards(id) ON DELETE RESTRICT,
    rating TEXT NOT NULL CHECK (rating IN ('again', 'hard', 'good', 'easy')),
    reviewed_at TEXT NOT NULL,
    elapsed_days INTEGER NOT NULL CHECK (elapsed_days >= 0),
    scheduled_days INTEGER NOT NULL CHECK (scheduled_days >= 0),
    stability REAL NOT NULL CHECK (stability >= 0.0),
    difficulty REAL NOT NULL CHECK (difficulty >= 0.0)
);

CREATE TABLE ai_providers (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL CHECK (name <> ''),
    base_url TEXT NOT NULL CHECK (base_url <> ''),
    default_model TEXT NOT NULL CHECK (default_model <> ''),
    created_at TEXT NOT NULL
);

CREATE TABLE ai_requests (
    id TEXT PRIMARY KEY,
    provider_id TEXT NOT NULL REFERENCES ai_providers(id) ON DELETE RESTRICT,
    capture_session_id TEXT NOT NULL REFERENCES capture_sessions(id) ON DELETE RESTRICT,
    revision_id TEXT REFERENCES utterance_revisions(id) ON DELETE SET NULL,
    target_language TEXT NOT NULL CHECK (target_language <> ''),
    prompt_version TEXT NOT NULL CHECK (prompt_version <> ''),
    schema_version TEXT NOT NULL CHECK (schema_version <> ''),
    created_at TEXT NOT NULL,
    UNIQUE (id, provider_id)
);

CREATE TABLE ai_usage_ledger (
    id TEXT PRIMARY KEY,
    ai_request_id TEXT NOT NULL,
    provider_id TEXT NOT NULL,
    model_name TEXT NOT NULL CHECK (model_name <> ''),
    attempt_number INTEGER NOT NULL CHECK (attempt_number >= 1),
    input_tokens INTEGER NOT NULL CHECK (input_tokens >= 0),
    output_tokens INTEGER NOT NULL CHECK (output_tokens >= 0),
    usage_source TEXT NOT NULL CHECK (usage_source IN ('reported', 'estimated')),
    estimator_version TEXT,
    created_at TEXT NOT NULL,
    FOREIGN KEY (ai_request_id, provider_id) REFERENCES ai_requests(id, provider_id) ON DELETE RESTRICT,
    UNIQUE (ai_request_id, attempt_number),
    CHECK (
        (usage_source = 'reported' AND estimator_version IS NULL)
        OR (usage_source = 'estimated' AND estimator_version IS NOT NULL AND estimator_version <> '')
    )
);

CREATE TABLE ai_cache (
    id TEXT PRIMARY KEY,
    cache_key TEXT NOT NULL UNIQUE CHECK (cache_key <> ''),
    response_json TEXT NOT NULL CHECK (json_valid(response_json) AND json_type(response_json) = 'object'),
    created_at TEXT NOT NULL
);

CREATE TABLE resource_packages (
    id TEXT PRIMARY KEY,
    kind TEXT NOT NULL CHECK (kind <> ''),
    version TEXT NOT NULL CHECK (version <> ''),
    source_url TEXT NOT NULL CHECK (source_url <> ''),
    license_id TEXT NOT NULL CHECK (license_id <> ''),
    checksum TEXT NOT NULL CHECK (checksum <> ''),
    installed INTEGER NOT NULL CHECK (installed IN (0, 1)),
    created_at TEXT NOT NULL,
    UNIQUE (kind, version)
);

CREATE TABLE user_reading_overrides (
    id TEXT PRIMARY KEY,
    surface TEXT NOT NULL CHECK (surface <> ''),
    reading TEXT NOT NULL CHECK (reading <> ''),
    created_at TEXT NOT NULL,
    UNIQUE (surface, reading)
);

CREATE TRIGGER trg_utterances_immutable_original
BEFORE UPDATE OF original_text ON utterances
BEGIN
    SELECT RAISE(ABORT, 'utterances.original_text is immutable');
END;

CREATE TRIGGER trg_review_logs_no_update
BEFORE UPDATE ON review_logs
BEGIN
    SELECT RAISE(ABORT, 'review_logs is append-only');
END;

CREATE TRIGGER trg_review_logs_no_delete
BEFORE DELETE ON review_logs
BEGIN
    SELECT RAISE(ABORT, 'review_logs is append-only');
END;

CREATE TRIGGER trg_ai_usage_no_update
BEFORE UPDATE ON ai_usage_ledger
BEGIN
    SELECT RAISE(ABORT, 'ai_usage_ledger is append-only');
END;

CREATE TRIGGER trg_ai_usage_no_delete
BEFORE DELETE ON ai_usage_ledger
BEGIN
    SELECT RAISE(ABORT, 'ai_usage_ledger is append-only');
END;
