//! Rotating daily-backup scheduling wired into app lifecycle events.
//!
//! Backups are triggered by successful user write actions (collecting a word,
//! submitting a review rating) and run on a detached background thread. The
//! triggering action is already committed at that point, so a backup failure
//! is logged and surfaced through `backup_runs` metadata — never by rolling
//! the action back.

use gla_application::{AppPaths, BackupRunOutcome, BackupService, BackupTrigger};
use gla_domain::Timestamp;

fn backup_service(paths: &AppPaths) -> BackupService {
    BackupService::new(paths.data.join("gla.sqlite3"), paths.state.join("backups"))
}

/// Startup hook: drops temporary files abandoned by interrupted backup runs.
/// Best effort — cleanup failure must not block app startup.
pub(crate) fn cleanup_stale_backup_temps(paths: &AppPaths) {
    match backup_service(paths).cleanup_stale_temp_files() {
        Ok(0) => {}
        Ok(removed) => eprintln!("gla: removed {removed} stale backup temporary files"),
        Err(error) => eprintln!("gla: backup temporary-file cleanup failed: {error}"),
    }
}

/// Startup hook: finishes or rolls back an interrupted archive restore
/// according to its journal. Must run before any database connection is
/// opened; best effort beyond that guarantee.
pub(crate) fn recover_interrupted_restore(paths: &AppPaths) {
    match gla_application::recover_interrupted_restore(paths) {
        Ok(gla_application::RestoreRecovery::Clean) => {}
        Ok(recovery) => eprintln!("gla: restore recovery finished: {recovery:?}"),
        Err(error) => eprintln!("gla: restore recovery failed: {error}"),
    }
}

/// Fires one daily backup on a background thread. Concurrent or repeated
/// triggers are harmless: the service serializes runs and skips a day that
/// already has a successful backup.
pub(crate) fn spawn_daily_backup(paths: &AppPaths) {
    let paths = paths.clone();
    std::thread::spawn(move || {
        match backup_service(&paths).run(Timestamp::now(), BackupTrigger::Daily) {
            Ok(BackupRunOutcome::Completed(backup)) => {
                eprintln!("gla: daily backup completed: {}", backup.file_name);
            }
            Ok(BackupRunOutcome::SkippedUpToDate | BackupRunOutcome::SkippedBusy) => {}
            Err(error) => eprintln!("gla: daily backup failed: {error}"),
        }
    });
}
