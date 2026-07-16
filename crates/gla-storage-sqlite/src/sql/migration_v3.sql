ALTER TABLE analysis_runs
    ADD COLUMN resource_revision TEXT NOT NULL DEFAULT 'legacy-unknown'
    CHECK (resource_revision <> '');

UPDATE analysis_runs
SET resource_revision = model_version;

ALTER TABLE tokens
    ADD COLUMN ordinal INTEGER NOT NULL DEFAULT 0 CHECK (ordinal >= 0);

ALTER TABLE tokens
    ADD COLUMN alignment_uncertain INTEGER NOT NULL DEFAULT 0
    CHECK (alignment_uncertain IN (0, 1));

UPDATE tokens AS current
SET ordinal = (
    SELECT COUNT(*)
    FROM tokens AS preceding
    WHERE preceding.analysis_run_id = current.analysis_run_id
      AND (
          preceding.source_range_start < current.source_range_start
          OR (
              preceding.source_range_start = current.source_range_start
              AND preceding.source_range_end < current.source_range_end
          )
          OR (
              preceding.source_range_start = current.source_range_start
              AND preceding.source_range_end = current.source_range_end
              AND preceding.id < current.id
          )
      )
);

CREATE UNIQUE INDEX idx_tokens_run_ordinal
    ON tokens(analysis_run_id, ordinal);

CREATE TRIGGER trg_tokens_no_overlap_insert
BEFORE INSERT ON tokens
WHEN EXISTS (
    SELECT 1
    FROM tokens AS existing
    WHERE existing.analysis_run_id = NEW.analysis_run_id
      AND (
          (NEW.source_range_start < existing.source_range_end
              AND NEW.source_range_end > existing.source_range_start)
          OR (existing.ordinal < NEW.ordinal
              AND existing.source_range_start > NEW.source_range_start)
          OR (existing.ordinal > NEW.ordinal
              AND existing.source_range_start < NEW.source_range_start)
      )
)
BEGIN
    SELECT RAISE(ABORT, 'token ranges must be ordered and non-overlapping');
END;

CREATE TRIGGER trg_tokens_no_overlap_update
BEFORE UPDATE OF analysis_run_id, ordinal, source_range_start, source_range_end
ON tokens
WHEN EXISTS (
    SELECT 1
    FROM tokens AS existing
    WHERE existing.analysis_run_id = NEW.analysis_run_id
      AND existing.id <> NEW.id
      AND (
          (NEW.source_range_start < existing.source_range_end
              AND NEW.source_range_end > existing.source_range_start)
          OR (existing.ordinal < NEW.ordinal
              AND existing.source_range_start > NEW.source_range_start)
          OR (existing.ordinal > NEW.ordinal
              AND existing.source_range_start < NEW.source_range_start)
      )
)
BEGIN
    SELECT RAISE(ABORT, 'token ranges must be ordered and non-overlapping');
END;

ALTER TABLE dictionaries
    ADD COLUMN active_version_id TEXT;

CREATE TABLE dictionary_versions (
    id TEXT PRIMARY KEY,
    dictionary_id TEXT NOT NULL REFERENCES dictionaries(id) ON DELETE CASCADE,
    version TEXT NOT NULL CHECK (version <> ''),
    source_url TEXT NOT NULL CHECK (source_url <> ''),
    license_id TEXT NOT NULL CHECK (license_id <> ''),
    attribution TEXT NOT NULL CHECK (attribution <> ''),
    format TEXT NOT NULL CHECK (format <> ''),
    checksum TEXT NOT NULL CHECK (checksum <> ''),
    state TEXT NOT NULL CHECK (state IN ('staging', 'installed', 'active', 'failed', 'removed')),
    transform_config_hash TEXT NOT NULL CHECK (transform_config_hash <> ''),
    created_at TEXT NOT NULL,
    UNIQUE (dictionary_id, version)
);

INSERT INTO dictionary_versions(
    id, dictionary_id, version, source_url, license_id, attribution, format,
    checksum, state, transform_config_hash, created_at
)
SELECT
    id, id, revision, source_url, license_id, attribution, format, checksum,
    'active', 'legacy-v2', created_at
FROM dictionaries;

UPDATE dictionaries
SET active_version_id = id;

CREATE UNIQUE INDEX idx_dictionary_versions_one_active
    ON dictionary_versions(dictionary_id)
    WHERE state = 'active';

ALTER TABLE resource_packages
    ADD COLUMN state TEXT NOT NULL DEFAULT 'removed'
    CHECK (state IN ('staging', 'installed', 'active', 'failed', 'removed'));

UPDATE resource_packages
SET state = CASE installed WHEN 1 THEN 'installed' ELSE 'removed' END;

ALTER TABLE resource_packages
    ADD COLUMN failure_reason TEXT;

CREATE TABLE user_reading_overrides_v3 (
    id TEXT PRIMARY KEY,
    surface TEXT NOT NULL CHECK (surface <> ''),
    lemma TEXT CHECK (lemma IS NULL OR lemma <> ''),
    reading TEXT NOT NULL CHECK (reading <> ''),
    active INTEGER NOT NULL CHECK (active IN (0, 1)),
    created_at TEXT NOT NULL
);

INSERT INTO user_reading_overrides_v3(id, surface, lemma, reading, active, created_at)
SELECT
    current.id,
    current.surface,
    NULL,
    current.reading,
    CASE WHEN current.id = (
        SELECT candidate.id
        FROM user_reading_overrides AS candidate
        WHERE candidate.surface = current.surface
        ORDER BY candidate.created_at DESC, candidate.id DESC
        LIMIT 1
    ) THEN 1 ELSE 0 END,
    current.created_at
FROM user_reading_overrides AS current;

DROP TABLE user_reading_overrides;

ALTER TABLE user_reading_overrides_v3 RENAME TO user_reading_overrides;

CREATE UNIQUE INDEX idx_reading_overrides_one_active
    ON user_reading_overrides(surface, COALESCE(lemma, ''))
    WHERE active = 1;
