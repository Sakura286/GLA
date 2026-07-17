use std::{
    path::{Path, PathBuf},
    sync::Mutex,
};

use gla_domain::Timestamp;
use gla_storage_sqlite::{
    BackupError, BackupOutcome, CreatedBackup, NewBackupRun, StorageError, create_rotating_backup,
    latest_successful_backup_finished_at, open_connection, record_backup_run, rotate_backups,
};
use thiserror::Error;

pub use gla_storage_sqlite::BackupTrigger;

/// Number of valid timestamped backups retained after each successful run.
pub const RETAINED_BACKUP_COUNT: usize = 7;

#[derive(Debug, Error)]
pub enum BackupServiceError {
    #[error("cannot access backup storage: {0}")]
    Storage(#[from] StorageError),
    #[error("backup failed: {0}")]
    Backup(#[from] BackupError),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BackupRunOutcome {
    /// A new snapshot was validated, published and recorded.
    Completed(CreatedBackup),
    /// A successful daily backup already exists for this UTC day.
    SkippedUpToDate,
    /// Another backup job is already running in this process.
    SkippedBusy,
}

/// Serializes backup jobs for one database: at most one runs at a time, and
/// contenders skip instead of queueing. Failures are recorded and returned to
/// the caller; they never roll back the user action that triggered the run.
pub struct BackupService {
    database_path: PathBuf,
    backup_dir: PathBuf,
    guard: Mutex<()>,
}

impl BackupService {
    pub fn new(database_path: PathBuf, backup_dir: PathBuf) -> Self {
        Self {
            database_path,
            backup_dir,
            guard: Mutex::new(()),
        }
    }

    pub fn database_path(&self) -> &Path {
        &self.database_path
    }

    /// Runs one backup if due: daily triggers fire at most once per UTC day,
    /// manual triggers always run. `now` is injected so tests control the
    /// schedule exactly; the same instant is recorded as start and finish.
    pub fn run(
        &self,
        now: Timestamp,
        trigger: BackupTrigger,
    ) -> Result<BackupRunOutcome, BackupServiceError> {
        let Ok(_guard) = self.guard.try_lock() else {
            return Ok(BackupRunOutcome::SkippedBusy);
        };
        let connection = open_connection(&self.database_path)?;
        if trigger == BackupTrigger::Daily
            && let Some(finished) = latest_successful_backup_finished_at(&connection)?
            && finished.as_datetime().date_naive() == now.as_datetime().date_naive()
        {
            return Ok(BackupRunOutcome::SkippedUpToDate);
        }

        match create_rotating_backup(&connection, &self.backup_dir, now, None) {
            Ok(created) => {
                record_backup_run(
                    &connection,
                    &NewBackupRun {
                        trigger,
                        outcome: BackupOutcome::Succeeded,
                        file_name: Some(created.file_name.clone()),
                        size_bytes: Some(created.size_bytes),
                        started_at: now,
                        finished_at: now,
                        failure_reason: None,
                    },
                )?;
                // The backup is already valid and recorded; a rotation
                // failure is surfaced without discarding the new snapshot.
                rotate_backups(&self.backup_dir, RETAINED_BACKUP_COUNT)?;
                Ok(BackupRunOutcome::Completed(created))
            }
            Err(error) => {
                let outcome = if matches!(error, BackupError::Cancelled) {
                    BackupOutcome::Cancelled
                } else {
                    BackupOutcome::Failed
                };
                // Best effort: when the database itself is the failure cause
                // this record fails too, and the original error still wins.
                let _ = record_backup_run(
                    &connection,
                    &NewBackupRun {
                        trigger,
                        outcome,
                        file_name: None,
                        size_bytes: None,
                        started_at: now,
                        finished_at: now,
                        failure_reason: Some(error.to_string()),
                    },
                );
                Err(BackupServiceError::Backup(error))
            }
        }
    }

    /// Removes temporary files abandoned by interrupted runs. Call once at
    /// startup before any scheduled backup.
    pub fn cleanup_stale_temp_files(&self) -> Result<usize, BackupServiceError> {
        Ok(gla_storage_sqlite::cleanup_stale_temp_files(
            &self.backup_dir,
        )?)
    }
}
