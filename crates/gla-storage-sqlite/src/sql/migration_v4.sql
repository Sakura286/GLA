CREATE TABLE scheduler_configs (
    id TEXT PRIMARY KEY,
    algorithm TEXT NOT NULL CHECK (algorithm <> ''),
    wrapper_policy_version TEXT NOT NULL CHECK (wrapper_policy_version <> ''),
    upstream_crate_version TEXT NOT NULL CHECK (upstream_crate_version <> ''),
    parameters_json TEXT NOT NULL
        CHECK (json_valid(parameters_json) AND json_type(parameters_json) = 'object'),
    parameters_hash TEXT NOT NULL CHECK (parameters_hash <> ''),
    desired_retention REAL NOT NULL
        CHECK (desired_retention > 0.0 AND desired_retention < 1.0),
    maximum_interval_days INTEGER NOT NULL
        CHECK (maximum_interval_days >= 1 AND maximum_interval_days <= 36500),
    created_at TEXT NOT NULL,
    UNIQUE (algorithm, wrapper_policy_version, parameters_hash,
            desired_retention, maximum_interval_days)
);

INSERT INTO scheduler_configs(
    id, algorithm, wrapper_policy_version, upstream_crate_version,
    parameters_json, parameters_hash, desired_retention,
    maximum_interval_days, created_at
) VALUES (
    '00000000-0000-4000-8000-000000000004',
    'legacy_unversioned',
    'legacy_unversioned',
    'legacy_unversioned',
    '{}',
    'legacy_unversioned',
    0.9,
    36500,
    '1970-01-01T00:00:00.000Z'
);

CREATE TRIGGER trg_scheduler_configs_no_update
BEFORE UPDATE ON scheduler_configs
BEGIN
    SELECT RAISE(ABORT, 'scheduler_configs is immutable');
END;

CREATE TRIGGER trg_scheduler_configs_no_delete
BEFORE DELETE ON scheduler_configs
BEGIN
    SELECT RAISE(ABORT, 'scheduler_configs is immutable');
END;

CREATE TABLE review_settings (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    new_limit INTEGER NOT NULL CHECK (new_limit BETWEEN 0 AND 9999),
    review_limit INTEGER NOT NULL CHECK (review_limit BETWEEN 0 AND 9999),
    active_scheduler_config_id TEXT NOT NULL
        REFERENCES scheduler_configs(id) ON DELETE RESTRICT,
    updated_at TEXT NOT NULL
);

INSERT INTO review_settings(
    id, new_limit, review_limit, active_scheduler_config_id, updated_at
) VALUES (
    1,
    20,
    200,
    '00000000-0000-4000-8000-000000000004',
    '1970-01-01T00:00:00.000Z'
);

ALTER TABLE lexeme_senses ADD COLUMN sense_key TEXT;
ALTER TABLE lexeme_senses ADD COLUMN source_dictionary_id TEXT;
ALTER TABLE lexeme_senses ADD COLUMN source_dictionary_version TEXT;
ALTER TABLE lexeme_senses ADD COLUMN source_entry_key TEXT;
ALTER TABLE lexeme_senses ADD COLUMN source_sense_ordinal INTEGER
    CHECK (source_sense_ordinal IS NULL OR source_sense_ordinal >= 0);
ALTER TABLE lexeme_senses ADD COLUMN original_definition_snapshot TEXT;
ALTER TABLE lexeme_senses ADD COLUMN displayed_definition_snapshot TEXT;
ALTER TABLE lexeme_senses ADD COLUMN source_title TEXT;
ALTER TABLE lexeme_senses ADD COLUMN source_license TEXT;
ALTER TABLE lexeme_senses ADD COLUMN attribution_url TEXT;
ALTER TABLE lexeme_senses ADD COLUMN transform_metadata_json TEXT
    CHECK (
        transform_metadata_json IS NULL
        OR (json_valid(transform_metadata_json)
            AND json_type(transform_metadata_json) = 'object')
    );
ALTER TABLE lexeme_senses ADD COLUMN user_modified INTEGER NOT NULL DEFAULT 1
    CHECK (user_modified IN (0, 1));

UPDATE lexeme_senses SET sense_key = 'legacy:' || id;

CREATE UNIQUE INDEX idx_lexeme_senses_note_key
    ON lexeme_senses(lexeme_note_id, sense_key)
    WHERE sense_key IS NOT NULL;

CREATE TRIGGER trg_lexeme_senses_validate_source_insert
BEFORE INSERT ON lexeme_senses
WHEN NEW.user_modified = 0 AND NOT (
    NEW.sense_key IS NOT NULL AND NEW.sense_key <> ''
    AND NEW.source_dictionary_id IS NOT NULL AND NEW.source_dictionary_id <> ''
    AND NEW.source_dictionary_version IS NOT NULL AND NEW.source_dictionary_version <> ''
    AND NEW.source_entry_key IS NOT NULL AND NEW.source_entry_key <> ''
    AND NEW.source_sense_ordinal IS NOT NULL
    AND NEW.original_definition_snapshot IS NOT NULL
        AND NEW.original_definition_snapshot <> ''
    AND NEW.displayed_definition_snapshot IS NOT NULL
        AND NEW.displayed_definition_snapshot <> ''
    AND NEW.source_title IS NOT NULL AND NEW.source_title <> ''
    AND NEW.source_license IS NOT NULL AND NEW.source_license <> ''
    AND NEW.attribution_url IS NOT NULL AND NEW.attribution_url <> ''
    AND NEW.transform_metadata_json IS NOT NULL
        AND json_valid(NEW.transform_metadata_json)
        AND json_type(NEW.transform_metadata_json) = 'object'
)
BEGIN
    SELECT RAISE(ABORT, 'source-backed sense requires complete provenance snapshots');
END;

CREATE TRIGGER trg_lexeme_senses_validate_source_update
BEFORE UPDATE OF sense_key, source_dictionary_id, source_dictionary_version,
    source_entry_key, source_sense_ordinal, original_definition_snapshot,
    displayed_definition_snapshot, source_title, source_license, attribution_url,
    transform_metadata_json, user_modified ON lexeme_senses
WHEN NEW.user_modified = 0 AND NOT (
    NEW.sense_key IS NOT NULL AND NEW.sense_key <> ''
    AND NEW.source_dictionary_id IS NOT NULL AND NEW.source_dictionary_id <> ''
    AND NEW.source_dictionary_version IS NOT NULL AND NEW.source_dictionary_version <> ''
    AND NEW.source_entry_key IS NOT NULL AND NEW.source_entry_key <> ''
    AND NEW.source_sense_ordinal IS NOT NULL
    AND NEW.original_definition_snapshot IS NOT NULL
        AND NEW.original_definition_snapshot <> ''
    AND NEW.displayed_definition_snapshot IS NOT NULL
        AND NEW.displayed_definition_snapshot <> ''
    AND NEW.source_title IS NOT NULL AND NEW.source_title <> ''
    AND NEW.source_license IS NOT NULL AND NEW.source_license <> ''
    AND NEW.attribution_url IS NOT NULL AND NEW.attribution_url <> ''
    AND NEW.transform_metadata_json IS NOT NULL
        AND json_valid(NEW.transform_metadata_json)
        AND json_type(NEW.transform_metadata_json) = 'object'
)
BEGIN
    SELECT RAISE(ABORT, 'source-backed sense requires complete provenance snapshots');
END;

ALTER TABLE examples ADD COLUMN token_id TEXT
    REFERENCES tokens(id) ON DELETE RESTRICT;
ALTER TABLE examples ADD COLUMN media_asset_id TEXT
    REFERENCES media_assets(id) ON DELETE SET NULL;

CREATE INDEX idx_examples_note_time
    ON examples(lexeme_note_id, created_at, id);

ALTER TABLE cards ADD COLUMN primary_example_id TEXT
    REFERENCES examples(id) ON DELETE SET NULL;

ALTER TABLE resource_packages ADD COLUMN origin TEXT NOT NULL
    DEFAULT 'built_in_rebuildable'
    CHECK (origin IN ('built_in_rebuildable', 'user_imported_personal'));

CREATE TABLE review_states_v4 (
    id TEXT PRIMARY KEY,
    card_id TEXT NOT NULL UNIQUE REFERENCES cards(id) ON DELETE CASCADE,
    scheduler_config_id TEXT NOT NULL
        DEFAULT '00000000-0000-4000-8000-000000000004'
        REFERENCES scheduler_configs(id) ON DELETE RESTRICT,
    state_revision INTEGER NOT NULL DEFAULT 0 CHECK (state_revision >= 0),
    last_reviewed_at TEXT,
    due_at TEXT NOT NULL,
    stability REAL CHECK (stability IS NULL OR stability >= 0.0),
    difficulty REAL CHECK (difficulty IS NULL OR difficulty >= 0.0),
    elapsed_days INTEGER NOT NULL CHECK (elapsed_days >= 0),
    scheduled_days INTEGER NOT NULL CHECK (scheduled_days >= 0),
    review_count INTEGER NOT NULL CHECK (review_count >= 0),
    lapse_count INTEGER NOT NULL CHECK (lapse_count >= 0),
    updated_at TEXT NOT NULL,
    CHECK ((stability IS NULL) = (difficulty IS NULL))
);

INSERT INTO review_states_v4(
    id, card_id, scheduler_config_id, state_revision, last_reviewed_at,
    due_at, stability, difficulty, elapsed_days, scheduled_days,
    review_count, lapse_count, updated_at
)
SELECT
    id,
    card_id,
    '00000000-0000-4000-8000-000000000004',
    0,
    CASE WHEN review_count > 0 THEN updated_at ELSE NULL END,
    due_at,
    CASE WHEN review_count > 0 THEN stability ELSE NULL END,
    CASE WHEN review_count > 0 THEN difficulty ELSE NULL END,
    elapsed_days,
    scheduled_days,
    review_count,
    lapse_count,
    updated_at
FROM review_states;

CREATE TABLE review_logs_v4 (
    id TEXT PRIMARY KEY,
    prompt_id TEXT UNIQUE,
    card_id TEXT NOT NULL REFERENCES cards(id) ON DELETE RESTRICT,
    rating TEXT NOT NULL CHECK (rating IN ('again', 'hard', 'good', 'easy')),
    scheduler_config_id TEXT NOT NULL
        DEFAULT '00000000-0000-4000-8000-000000000004'
        REFERENCES scheduler_configs(id) ON DELETE RESTRICT,
    parameters_hash TEXT NOT NULL DEFAULT 'legacy_unversioned'
        CHECK (parameters_hash <> ''),
    state_revision_before INTEGER NOT NULL DEFAULT 0
        CHECK (state_revision_before >= 0),
    state_revision_after INTEGER NOT NULL DEFAULT 0
        CHECK (state_revision_after >= state_revision_before),
    due_at_before TEXT,
    due_at_after TEXT,
    reviewed_at TEXT NOT NULL,
    study_day TEXT,
    utc_offset_minutes INTEGER NOT NULL DEFAULT 0
        CHECK (utc_offset_minutes BETWEEN -840 AND 840),
    elapsed_days INTEGER NOT NULL CHECK (elapsed_days >= 0),
    scheduled_days INTEGER NOT NULL CHECK (scheduled_days >= 0),
    stability REAL NOT NULL CHECK (stability >= 0.0),
    difficulty REAL NOT NULL CHECK (difficulty >= 0.0),
    quota_class TEXT NOT NULL DEFAULT 'legacy_unclassified'
        CHECK (quota_class IN ('new', 'due_review', 'legacy_unclassified')),
    CHECK (
        scheduler_config_id = '00000000-0000-4000-8000-000000000004'
        OR (
            prompt_id IS NOT NULL AND prompt_id <> ''
            AND state_revision_after = state_revision_before + 1
            AND due_at_before IS NOT NULL
            AND due_at_after IS NOT NULL
            AND study_day IS NOT NULL
            AND length(study_day) = 10
            AND quota_class <> 'legacy_unclassified'
        )
    )
);

INSERT INTO review_logs_v4(
    id, prompt_id, card_id, rating, scheduler_config_id, parameters_hash,
    state_revision_before, state_revision_after, due_at_before, due_at_after,
    reviewed_at, study_day, utc_offset_minutes, elapsed_days, scheduled_days,
    stability, difficulty, quota_class
)
SELECT
    id,
    'legacy:' || id,
    card_id,
    rating,
    '00000000-0000-4000-8000-000000000004',
    'legacy_unversioned',
    0,
    0,
    reviewed_at,
    reviewed_at,
    reviewed_at,
    substr(reviewed_at, 1, 10),
    0,
    elapsed_days,
    scheduled_days,
    stability,
    difficulty,
    'legacy_unclassified'
FROM review_logs;

DROP TRIGGER trg_review_logs_no_update;
DROP TRIGGER trg_review_logs_no_delete;
DROP TABLE review_logs;
DROP TABLE review_states;
ALTER TABLE review_states_v4 RENAME TO review_states;
ALTER TABLE review_logs_v4 RENAME TO review_logs;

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

CREATE INDEX idx_review_states_due
    ON review_states(due_at, card_id);
CREATE INDEX idx_cards_new_order
    ON cards(created_at, id)
    WHERE deleted_at IS NULL;
CREATE INDEX idx_review_logs_card_time
    ON review_logs(card_id, reviewed_at, id);
CREATE INDEX idx_review_logs_study_quota
    ON review_logs(study_day, quota_class, reviewed_at, id);

CREATE TRIGGER trg_media_assets_validate_insert
BEFORE INSERT ON media_assets
WHEN NOT (
    length(NEW.content_hash) = 64
    AND NEW.content_hash NOT GLOB '*[^0-9a-f]*'
    AND NEW.relative_path = 'media/sha256/' || NEW.content_hash || '.png'
    AND NEW.media_type = 'image/png'
)
BEGIN
    SELECT RAISE(ABORT, 'invalid content-addressed media asset');
END;

CREATE TRIGGER trg_media_assets_validate_update
BEFORE UPDATE OF content_hash, relative_path, media_type ON media_assets
WHEN NOT (
    length(NEW.content_hash) = 64
    AND NEW.content_hash NOT GLOB '*[^0-9a-f]*'
    AND NEW.relative_path = 'media/sha256/' || NEW.content_hash || '.png'
    AND NEW.media_type = 'image/png'
)
BEGIN
    SELECT RAISE(ABORT, 'invalid content-addressed media asset');
END;
