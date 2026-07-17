CREATE TABLE backup_runs (
    id TEXT PRIMARY KEY,
    trigger_kind TEXT NOT NULL CHECK (trigger_kind IN ('daily', 'manual')),
    outcome TEXT NOT NULL CHECK (outcome IN ('succeeded', 'failed', 'cancelled')),
    file_name TEXT CHECK (file_name IS NULL OR file_name <> ''),
    size_bytes INTEGER CHECK (size_bytes IS NULL OR size_bytes >= 0),
    started_at TEXT NOT NULL,
    finished_at TEXT NOT NULL,
    failure_reason TEXT,
    CHECK (
        (outcome = 'succeeded' AND file_name IS NOT NULL AND size_bytes IS NOT NULL
            AND failure_reason IS NULL)
        OR (outcome = 'failed' AND file_name IS NULL AND size_bytes IS NULL
            AND failure_reason IS NOT NULL)
        OR (outcome = 'cancelled' AND file_name IS NULL AND size_bytes IS NULL)
    )
);

CREATE TRIGGER trg_backup_runs_no_update
BEFORE UPDATE ON backup_runs
BEGIN
    SELECT RAISE(ABORT, 'backup_runs is append-only');
END;

CREATE TRIGGER trg_backup_runs_no_delete
BEFORE DELETE ON backup_runs
BEGIN
    SELECT RAISE(ABORT, 'backup_runs is append-only');
END;

CREATE INDEX idx_backup_runs_success_time
    ON backup_runs(outcome, finished_at, id);
