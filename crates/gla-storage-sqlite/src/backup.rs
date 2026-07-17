use std::{
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

use gla_domain::Timestamp;
use rusqlite::{Connection, OpenFlags, backup::Backup, backup::StepResult};
use thiserror::Error;

use crate::StorageError;

pub const BACKUP_FILE_PREFIX: &str = "gla-backup-";
pub const BACKUP_FILE_SUFFIX: &str = ".sqlite3";
const TEMP_FILE_SUFFIX: &str = ".tmp";
const BACKUP_STEP_PAGES: i32 = 16;
const BUSY_RETRY_LIMIT: u32 = 200;
const BUSY_RETRY_PAUSE: Duration = Duration::from_millis(5);

#[derive(Debug, Error)]
pub enum BackupError {
    #[error("backup storage error: {0}")]
    Storage(#[from] StorageError),
    #[error("backup I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("the backup was cancelled")]
    Cancelled,
    #[error("a backup named {0} already exists")]
    AlreadyExists(String),
    #[error("the backup snapshot failed validation: {0}")]
    ValidationFailed(String),
}

impl From<rusqlite::Error> for BackupError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Storage(StorageError::from(error))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreatedBackup {
    pub file_name: String,
    pub path: PathBuf,
    pub size_bytes: u64,
}

/// UTC-timestamped final name for a backup file. The fixed-width format sorts
/// lexicographically in creation order, which rotation relies on.
pub fn backup_file_name(now: Timestamp) -> String {
    format!(
        "{BACKUP_FILE_PREFIX}{}{BACKUP_FILE_SUFFIX}",
        now.as_datetime().format("%Y%m%dT%H%M%S%.3fZ")
    )
}

/// Online SQLite snapshot primitive kept from Phase 2. Callers that need
/// progress, cancellation or validation should use [`create_rotating_backup`].
pub fn backup_database(source: &Connection, destination: &Path) -> Result<(), StorageError> {
    let mut target = Connection::open(destination)?;
    let backup = Backup::new(source, &mut target)?;
    backup.run_to_completion(16, Duration::from_millis(1), None)?;
    drop(backup);
    target
        .close()
        .map_err(|(_, error)| StorageError::from(error))?;
    Ok(())
}

/// Creates one validated rotating backup of `source` inside `backup_dir`:
/// copy into a private temporary file, validate the closed copy, then
/// fsync + atomically rename it to its UTC-timestamped final name.
///
/// Cancellation is checked between copy steps; a cancelled or failed run
/// removes its temporary file and never touches existing backups.
pub fn create_rotating_backup(
    source: &Connection,
    backup_dir: &Path,
    now: Timestamp,
    cancel: Option<&AtomicBool>,
) -> Result<CreatedBackup, BackupError> {
    std::fs::create_dir_all(backup_dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(backup_dir, std::fs::Permissions::from_mode(0o700))?;
    }

    let file_name = backup_file_name(now);
    let final_path = backup_dir.join(&file_name);
    if final_path.exists() {
        return Err(BackupError::AlreadyExists(file_name));
    }
    let temp_path = backup_dir.join(format!(".{file_name}{TEMP_FILE_SUFFIX}"));

    let result = copy_validate_and_publish(source, &temp_path, &final_path, cancel);
    if result.is_err() {
        let _ = std::fs::remove_file(&temp_path);
    }
    result.map(|size_bytes| CreatedBackup {
        file_name,
        path: final_path,
        size_bytes,
    })
}

fn copy_validate_and_publish(
    source: &Connection,
    temp_path: &Path,
    final_path: &Path,
    cancel: Option<&AtomicBool>,
) -> Result<u64, BackupError> {
    let mut target = Connection::open(temp_path)?;
    copy_database(source, &mut target, cancel)?;
    target
        .close()
        .map_err(|(_, error)| StorageError::from(error))?;

    validate_backup_file(temp_path)?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(temp_path, std::fs::Permissions::from_mode(0o600))?;
    }
    std::fs::File::open(temp_path)?.sync_all()?;
    if final_path.exists() {
        return Err(BackupError::AlreadyExists(
            final_path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default(),
        ));
    }
    std::fs::rename(temp_path, final_path)?;
    // Persist the rename itself so a crash cannot lose the published backup.
    std::fs::File::open(
        final_path
            .parent()
            .expect("a file path always has a parent directory"),
    )?
    .sync_all()?;

    Ok(std::fs::metadata(final_path)?.len())
}

/// Writes one validated online snapshot of `source` to exactly
/// `destination`: private temporary file in the same directory, step-based
/// copy with cancellation, integrity/foreign-key validation, mode 0600,
/// fsync and atomic rename. Used by archive export, which needs a snapshot
/// at a staging path rather than a rotated backup name.
pub fn snapshot_database_to(
    source: &Connection,
    destination: &Path,
    cancel: Option<&AtomicBool>,
) -> Result<u64, BackupError> {
    let file_name = destination
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "snapshot.sqlite3".to_owned());
    let temp_path = destination.with_file_name(format!(".{file_name}{TEMP_FILE_SUFFIX}"));
    let result = copy_validate_and_publish(source, &temp_path, destination, cancel);
    if result.is_err() {
        let _ = std::fs::remove_file(&temp_path);
    }
    result
}

/// Step-based copy with bounded progress and cancellation: every step copies
/// a bounded number of pages, busy/locked destinations are retried for a
/// bounded time, and the cancel flag is polled between steps.
fn copy_database(
    source: &Connection,
    target: &mut Connection,
    cancel: Option<&AtomicBool>,
) -> Result<(), BackupError> {
    let backup = Backup::new(source, target)?;
    let mut busy_retries = 0_u32;
    loop {
        if cancel.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
            return Err(BackupError::Cancelled);
        }
        match backup.step(BACKUP_STEP_PAGES)? {
            StepResult::More => busy_retries = 0,
            StepResult::Done => break,
            StepResult::Busy | StepResult::Locked => {
                busy_retries += 1;
                if busy_retries >= BUSY_RETRY_LIMIT {
                    return Err(StorageError::Busy.into());
                }
                std::thread::sleep(BUSY_RETRY_PAUSE);
            }
            // StepResult is non-exhaustive; treat any future variant as
            // retryable busy-like progress rather than panicking.
            _ => {
                busy_retries += 1;
                if busy_retries >= BUSY_RETRY_LIMIT {
                    return Err(StorageError::Busy.into());
                }
                std::thread::sleep(BUSY_RETRY_PAUSE);
            }
        }
    }
    drop(backup);
    Ok(())
}

/// Runs `integrity_check` and `foreign_key_check` on a closed backup file.
pub fn validate_backup_file(path: &Path) -> Result<(), BackupError> {
    let result = validate_backup_file_inner(path);
    remove_empty_wal_sidecars(path);
    result
}

fn validate_backup_file_inner(path: &Path) -> Result<(), BackupError> {
    let connection = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let integrity: String = connection.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
    if integrity != "ok" {
        return Err(BackupError::ValidationFailed(integrity));
    }
    let violations: i64 =
        connection.query_row("SELECT COUNT(*) FROM pragma_foreign_key_check", [], |row| {
            row.get(0)
        })?;
    if violations != 0 {
        return Err(BackupError::ValidationFailed(format!(
            "{violations} foreign key violations"
        )));
    }
    Ok(())
}

/// Reads the schema version of a closed database file from the project's
/// `schema_migrations` table (0 when absent) without modifying the file.
pub fn database_file_schema_version(path: &Path) -> Result<i64, BackupError> {
    let connection = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let version = (|| -> rusqlite::Result<i64> {
        let has_table: bool = connection.query_row(
            "SELECT COUNT(*) > 0 FROM sqlite_master WHERE type='table' AND name='schema_migrations'",
            [],
            |row| row.get(0),
        )?;
        if !has_table {
            return Ok(0);
        }
        connection.query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
            [],
            |row| row.get(0),
        )
    })();
    let version = version?;
    drop(connection);
    remove_empty_wal_sidecars(path);
    Ok(version)
}

/// A read-only open of a WAL-mode database leaves `-shm`/`-wal` sidecars
/// behind; rotation would ignore them, leaving stale files next to every
/// validated backup. Removes them when the WAL is empty (a clean close
/// checkpoints everything, so an empty WAL holds no data); a non-empty WAL
/// is an operator-visible anomaly and is left alone.
fn remove_empty_wal_sidecars(path: &Path) {
    let wal = sidecar_path(path, "-wal");
    let empty = std::fs::metadata(&wal)
        .map(|metadata| metadata.len() == 0)
        .unwrap_or(true);
    if empty {
        let _ = std::fs::remove_file(&wal);
        let _ = std::fs::remove_file(sidecar_path(path, "-shm"));
    }
}

fn sidecar_path(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path
        .file_name()
        .map(std::ffi::OsString::from)
        .unwrap_or_default();
    name.push(suffix);
    path.with_file_name(name)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RotationReport {
    /// Valid backups that survive, newest first.
    pub kept: Vec<String>,
    /// Files removed during rotation, in the order they were visited
    /// (newest first): corrupt backups plus valid ones beyond the keep count.
    pub removed: Vec<String>,
}

/// Retains the newest `keep` valid backups inside `backup_dir` and removes
/// everything else matching the backup naming scheme, including corrupt
/// files. Timestamped names sort lexicographically in creation order, so the
/// outcome is deterministic regardless of filesystem metadata.
pub fn rotate_backups(backup_dir: &Path, keep: usize) -> Result<RotationReport, BackupError> {
    let mut names = list_backup_file_names(backup_dir)?;
    names.sort_by(|a, b| b.cmp(a));
    let mut report = RotationReport {
        kept: Vec::new(),
        removed: Vec::new(),
    };
    for name in names {
        let path = backup_dir.join(&name);
        if report.kept.len() < keep && validate_backup_file(&path).is_ok() {
            report.kept.push(name);
        } else {
            std::fs::remove_file(&path)?;
            report.removed.push(name);
        }
    }
    Ok(report)
}

/// Removes abandoned temporary files left behind by interrupted backup runs.
/// Returns the number of files removed. A missing directory is a no-op.
pub fn cleanup_stale_temp_files(backup_dir: &Path) -> Result<usize, BackupError> {
    let hidden_temp_prefix = format!(".{BACKUP_FILE_PREFIX}");
    let entries = match std::fs::read_dir(backup_dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(0),
        Err(error) => return Err(error.into()),
    };
    let mut removed = 0_usize;
    for entry in entries.filter_map(|entry| entry.ok()) {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with(&hidden_temp_prefix) && name.ends_with(TEMP_FILE_SUFFIX) {
            std::fs::remove_file(entry.path())?;
            removed += 1;
        }
    }
    Ok(removed)
}

fn list_backup_file_names(backup_dir: &Path) -> Result<Vec<String>, BackupError> {
    let entries = match std::fs::read_dir(backup_dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.into()),
    };
    Ok(entries
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with(BACKUP_FILE_PREFIX) && name.ends_with(BACKUP_FILE_SUFFIX))
        .collect())
}

/// What initiated a backup run, stored in `backup_runs.trigger_kind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackupTrigger {
    Daily,
    Manual,
}

impl BackupTrigger {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Daily => "daily",
            Self::Manual => "manual",
        }
    }
}

/// Final state of a backup run, stored in `backup_runs.outcome`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackupOutcome {
    Succeeded,
    Failed,
    Cancelled,
}

impl BackupOutcome {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Succeeded => "succeeded",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
        }
    }
}

/// One append-only `backup_runs` row. Success rows are recorded only after
/// the snapshot was validated and atomically renamed into place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewBackupRun {
    pub trigger: BackupTrigger,
    pub outcome: BackupOutcome,
    pub file_name: Option<String>,
    pub size_bytes: Option<u64>,
    pub started_at: Timestamp,
    pub finished_at: Timestamp,
    pub failure_reason: Option<String>,
}

pub fn record_backup_run(connection: &Connection, run: &NewBackupRun) -> Result<(), StorageError> {
    let size_bytes: Option<i64> = run
        .size_bytes
        .map(i64::try_from)
        .transpose()
        .map_err(|_| StorageError::NumericOutOfRange)?;
    connection.execute(
        "INSERT INTO backup_runs(
             id, trigger_kind, outcome, file_name, size_bytes,
             started_at, finished_at, failure_reason
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        rusqlite::params![
            gla_domain::BackupRunId::new().to_string(),
            run.trigger.as_str(),
            run.outcome.as_str(),
            run.file_name.as_deref(),
            size_bytes,
            run.started_at.to_storage_string(),
            run.finished_at.to_storage_string(),
            run.failure_reason.as_deref(),
        ],
    )?;
    Ok(())
}

/// Finish instant and reason of the newest failed backup run, surfaced by
/// the Data tab so a failed backup is visible.
pub fn latest_failed_backup(
    connection: &Connection,
) -> Result<Option<(Timestamp, String)>, StorageError> {
    let mut statement = connection.prepare(
        "SELECT finished_at, failure_reason FROM backup_runs
         WHERE outcome = 'failed'
         ORDER BY finished_at DESC, id DESC
         LIMIT 1",
    )?;
    let mut rows = statement.query([])?;
    match rows.next()? {
        Some(row) => {
            let finished_at: String = row.get(0)?;
            let reason: Option<String> = row.get(1)?;
            Ok(Some((
                crate::codec::parse_timestamp(&finished_at, "backup_runs.finished_at")?,
                reason.unwrap_or_default(),
            )))
        }
        None => Ok(None),
    }
}

/// Finish instant of the newest successful backup run, used to decide whether
/// a daily backup is still due. Timestamp strings are canonical RFC 3339 with
/// fixed milliseconds, so lexicographic order matches chronological order.
pub fn latest_successful_backup_finished_at(
    connection: &Connection,
) -> Result<Option<Timestamp>, StorageError> {
    let mut statement = connection.prepare(
        "SELECT finished_at FROM backup_runs
         WHERE outcome = 'succeeded'
         ORDER BY finished_at DESC, id DESC
         LIMIT 1",
    )?;
    let mut rows = statement.query([])?;
    match rows.next()? {
        Some(row) => {
            let value: String = row.get(0)?;
            Ok(Some(crate::codec::parse_timestamp(
                &value,
                "backup_runs.finished_at",
            )?))
        }
        None => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::{BackupError, copy_database};
    use rusqlite::Connection;

    #[test]
    fn copy_reports_a_busy_destination_after_bounded_retries() {
        let source = Connection::open_in_memory().unwrap();
        source
            .execute_batch("CREATE TABLE marker(id INTEGER); INSERT INTO marker VALUES (1);")
            .unwrap();
        let directory = tempfile::tempdir().unwrap();
        let target_path = directory.path().join("busy-target.db");
        let locker = Connection::open(&target_path).unwrap();
        locker
            .execute_batch("CREATE TABLE held(id INTEGER); BEGIN EXCLUSIVE;")
            .unwrap();
        let mut target = Connection::open(&target_path).unwrap();

        let started = std::time::Instant::now();
        let result = copy_database(&source, &mut target, None);

        assert!(
            matches!(result, Err(BackupError::Storage(crate::StorageError::Busy))),
            "expected a bounded busy error, got {result:?}"
        );
        assert!(
            started.elapsed() < std::time::Duration::from_secs(10),
            "busy retries must be bounded"
        );
        locker.execute_batch("ROLLBACK;").unwrap();
    }
}
