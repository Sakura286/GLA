//! Archive v1 restore and crash recovery (Phase 6 Gate 10).
//!
//! Restore never mutates current data until the whole archive passes
//! [`validate_archive`]. A mandatory safety backup outside the daily
//! rotation is created first, members are extracted into private staging
//! (never via a generic unpack), and the switch across the XDG roots is
//! coordinated by a journaled `prepared`/`switching`/`committed` protocol so
//! a crash at any point can be finished or rolled back deterministically on
//! the next startup.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use gla_domain::Timestamp;
use gla_storage_sqlite::{create_rotating_backup, open_connection, rotate_backups, run_migrations};
use serde::{Deserialize, Serialize};
use sha2::Digest;
use thiserror::Error;

use crate::archive::{
    ArchiveError, ArchiveLimits, ArchiveMemberKind, MEDIA_MEMBER_PREFIX, ValidatedArchive,
    hex_encode, validate_archive,
};
use crate::paths::AppPaths;

const JOURNAL_FILE_NAME: &str = "restore.journal";
const STAGING_DIR_NAME: &str = ".restore-staging";
const SCRATCH_DIR_NAME: &str = ".restore-scratch";
const REPLACED_DATABASE_NAME: &str = ".gla.sqlite3.replaced-by-restore";

#[derive(Debug, Error)]
pub enum RestoreError {
    #[error("archive validation failed: {0}")]
    Archive(#[from] ArchiveError),
    #[error("restore I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("restore storage error: {0}")]
    Storage(#[from] gla_storage_sqlite::StorageError),
    #[error("pre-restore safety backup failed: {0}")]
    SafetyBackup(#[from] gla_storage_sqlite::BackupError),
    #[error("the restore was cancelled")]
    Cancelled,
    #[error("another restore is already prepared or in progress")]
    RestoreInProgress,
    #[error("the restore journal is corrupt or unsupported")]
    InvalidJournal,
    #[error("the pre-restore database copy is missing; cannot roll back")]
    RollbackImpossible,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestoreReport {
    pub restored_members: usize,
    pub media_restored: usize,
    /// File name of the mandatory pre-restore safety backup.
    pub safety_backup: String,
    /// `kind version` of built-in rebuildable resources whose files are
    /// missing after the restore; they are marked failed (reinstall
    /// required) and collected cards keep working from snapshots.
    pub resources_requiring_reinstall: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RestoreRecovery {
    /// No journal and no staging remained.
    Clean,
    /// A prepared restore was discarded before any switch happened.
    DiscardedPrepared,
    /// An interrupted switch was finished (or a committed restore's
    /// leftovers were cleaned up).
    CompletedSwitch,
    /// An interrupted switch was rolled back to the pre-restore database
    /// because staging no longer validated.
    RolledBack,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RestoreJournal {
    version: u32,
    state: String,
    created_at: String,
    database: Option<JournalDatabase>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct JournalDatabase {
    staged_sha256: String,
}

impl RestoreJournal {
    const PREPARED: &'static str = "prepared";
    const SWITCHING: &'static str = "switching";
    const COMMITTED: &'static str = "committed";
}

struct JournalPaths {
    journal: PathBuf,
    scratch: PathBuf,
    data_staging: PathBuf,
    config_staging: PathBuf,
    live_database: PathBuf,
    replaced_database: PathBuf,
    config_target: PathBuf,
    config_replaced: PathBuf,
}

impl JournalPaths {
    fn new(paths: &AppPaths) -> Self {
        Self {
            journal: paths.state.join(JOURNAL_FILE_NAME),
            scratch: paths.state.join(SCRATCH_DIR_NAME),
            data_staging: paths.data.join(STAGING_DIR_NAME),
            config_staging: paths.config.join(STAGING_DIR_NAME),
            live_database: paths.data.join("gla.sqlite3"),
            replaced_database: paths.data.join(REPLACED_DATABASE_NAME),
            config_target: paths.config.join("active-game-profile-v1.json"),
            config_replaced: paths
                .config
                .join(".active-game-profile-v1.json.replaced-by-restore"),
        }
    }
}

fn check_cancel(cancel: Option<&AtomicBool>) -> Result<(), RestoreError> {
    if cancel.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
        return Err(RestoreError::Cancelled);
    }
    Ok(())
}

#[cfg(unix)]
fn set_private_dir(path: &Path) -> Result<(), RestoreError> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700))?;
    Ok(())
}

#[cfg(not(unix))]
fn set_private_dir(_path: &Path) -> Result<(), RestoreError> {
    Ok(())
}

#[cfg(unix)]
fn set_private_file(path: &Path) -> Result<(), RestoreError> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
    Ok(())
}

#[cfg(not(unix))]
fn set_private_file(_path: &Path) -> Result<(), RestoreError> {
    Ok(())
}

fn fsync_dir(path: &Path) -> Result<(), RestoreError> {
    std::fs::File::open(path)?.sync_all()?;
    Ok(())
}

fn hash_file(path: &Path) -> Result<String, RestoreError> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = sha2::Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hex_encode(&hasher.finalize()))
}

fn write_journal(layout: &JournalPaths, journal: &RestoreJournal) -> Result<(), RestoreError> {
    let bytes = serde_json::to_vec(journal).map_err(|_| RestoreError::InvalidJournal)?;
    let temp = layout.journal.with_file_name(".restore.journal.tmp");
    std::fs::write(&temp, bytes)?;
    set_private_file(&temp)?;
    std::fs::File::open(&temp)?.sync_all()?;
    std::fs::rename(&temp, &layout.journal)?;
    fsync_dir(layout.journal.parent().expect("journal path has a parent"))
}

fn remove_staging(layout: &JournalPaths) {
    let _ = std::fs::remove_dir_all(&layout.data_staging);
    let _ = std::fs::remove_dir_all(&layout.config_staging);
    let _ = std::fs::remove_dir_all(&layout.scratch);
}

/// Restores a validated archive v1 over the current installation.
///
/// The caller (FFI) guarantees capture, OCR, collection, review, backup and
/// other restore operations are stopped and all live database connections
/// are closed before invoking this.
pub fn restore_archive(
    paths: &AppPaths,
    archive_path: &Path,
    now: Timestamp,
    limits: &ArchiveLimits,
    cancel: Option<&AtomicBool>,
) -> Result<RestoreReport, RestoreError> {
    check_cancel(cancel)?;
    let layout = JournalPaths::new(paths);
    if layout.journal.try_exists()? {
        return Err(RestoreError::RestoreInProgress);
    }
    std::fs::create_dir_all(&paths.state)?;
    set_private_dir(&paths.state)?;

    // No mutation until the entire archive passes validation.
    std::fs::create_dir_all(&layout.scratch)?;
    set_private_dir(&layout.scratch)?;
    let validated = validate_archive(archive_path, &layout.scratch, limits)?;
    let _ = std::fs::remove_dir_all(&layout.scratch);
    check_cancel(cancel)?;

    // Mandatory safety backup, independent of the seven-file daily rotation.
    let safety_dir = paths.state.join("backups/safety");
    let safety_backup = {
        let mut connection = open_connection(&layout.live_database)?;
        run_migrations(&mut connection)?;
        let created = create_rotating_backup(&connection, &safety_dir, now, cancel)?;
        drop(connection);
        rotate_backups(&safety_dir, 1)?;
        created.file_name
    };
    check_cancel(cancel)?;

    // Extract allowlisted members into private staging, verifying every
    // member against the validated manifest a second time.
    remove_staging(&layout);
    std::fs::create_dir_all(&layout.data_staging)?;
    set_private_dir(&layout.data_staging)?;
    extract_members(archive_path, &validated, &layout, cancel)?;
    check_cancel(cancel)?;

    let staged_database = layout.data_staging.join("gla.sqlite3");
    let journal = RestoreJournal {
        version: 1,
        state: RestoreJournal::PREPARED.to_owned(),
        created_at: now.to_storage_string(),
        database: Some(JournalDatabase {
            staged_sha256: hash_file(&staged_database)?,
        }),
    };
    write_journal(&layout, &journal)?;
    switch_to(&layout, RestoreJournal::SWITCHING, &journal)?;

    let media_restored = merge_staged_tree(
        &layout.data_staging.join("media/sha256"),
        &paths.data.join("media/sha256"),
        false,
    )?;
    merge_staged_tree(
        &layout.data_staging.join("personal-dictionaries"),
        &paths.data.join("personal-dictionaries"),
        true,
    )?;
    switch_config(&layout)?;
    switch_database(&layout)?;
    fsync_dir(&paths.data)?;
    fsync_dir(&paths.config)?;

    // Reopen, migrate and validate the restored database before committing.
    if let Err(error) = reopen_and_validate(&layout) {
        rollback_database(&layout)?;
        remove_staging(&layout);
        let _ = std::fs::remove_file(&layout.journal);
        return Err(error);
    }
    switch_to(&layout, RestoreJournal::COMMITTED, &journal)?;

    cleanup_committed(&layout)?;
    let _ = std::fs::remove_file(&layout.journal);
    fsync_dir(&paths.state)?;

    let resources_requiring_reinstall = reconcile_rebuildable_resources(paths, &layout)?;
    let media_restored_count = media_restored;
    Ok(RestoreReport {
        restored_members: validated.manifest.members.len(),
        media_restored: media_restored_count,
        safety_backup,
        resources_requiring_reinstall,
    })
}

fn switch_to(
    layout: &JournalPaths,
    state: &str,
    journal: &RestoreJournal,
) -> Result<(), RestoreError> {
    let advanced = RestoreJournal {
        version: journal.version,
        state: state.to_owned(),
        created_at: journal.created_at.clone(),
        database: journal.database.as_ref().map(|database| JournalDatabase {
            staged_sha256: database.staged_sha256.clone(),
        }),
    };
    write_journal(layout, &advanced)
}

/// Streams every manifest member from the archive into staging, checking
/// content hashes again so a mutated archive cannot slip past validation.
fn extract_members(
    archive_path: &Path,
    validated: &ValidatedArchive,
    layout: &JournalPaths,
    cancel: Option<&AtomicBool>,
) -> Result<(), RestoreError> {
    let file = std::fs::File::open(archive_path)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|_| ArchiveError::TruncatedArchive)?;
    let mut members: Vec<_> = validated.manifest.members.iter().collect();
    members.sort_by(|a, b| a.path.cmp(&b.path));
    for member in members {
        check_cancel(cancel)?;
        let staged = match member.kind {
            ArchiveMemberKind::Database => layout.data_staging.join("gla.sqlite3"),
            ArchiveMemberKind::Config => layout.config_staging.join("active-game-profile-v1.json"),
            ArchiveMemberKind::Media => layout
                .data_staging
                .join("media/sha256")
                .join(&member.path[MEDIA_MEMBER_PREFIX.len()..]),
            // Validated allowlisted relative path: personal-dictionaries/<id>/...
            ArchiveMemberKind::PersonalDictionary => layout.data_staging.join(&member.path),
        };
        if let Some(parent) = staged.parent() {
            std::fs::create_dir_all(parent)?;
            set_private_dir(parent)?;
        }
        let mut entry = archive
            .by_name(&member.path)
            .map_err(|_| ArchiveError::MissingMember)?;
        let mut output = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&staged)?;
        let mut hasher = sha2::Sha256::new();
        let mut written = 0_u64;
        let mut buffer = [0_u8; 64 * 1024];
        loop {
            let read = entry.read(&mut buffer)?;
            if read == 0 {
                break;
            }
            output.write_all(&buffer[..read])?;
            hasher.update(&buffer[..read]);
            written += read as u64;
        }
        output.flush()?;
        output.sync_all()?;
        drop(output);
        set_private_file(&staged)?;
        if written != member.byte_length || hex_encode(&hasher.finalize()) != member.sha256 {
            return Err(ArchiveError::ChecksumMismatch.into());
        }
    }
    Ok(())
}

/// Merges staged files into the live tree. Returns the number of files
/// renamed into place. With `replace`, existing targets are replaced
/// (personal dictionaries); otherwise same-name files are left untouched
/// (content-addressed media, where identical names mean identical content).
fn merge_staged_tree(
    staged_root: &Path,
    target_root: &Path,
    replace: bool,
) -> Result<usize, RestoreError> {
    let mut restored = 0_usize;
    if !staged_root.try_exists()? {
        return Ok(0);
    }
    let mut stack = vec![staged_root.to_path_buf()];
    while let Some(directory) = stack.pop() {
        let mut entries = std::fs::read_dir(&directory)?.collect::<Result<Vec<_>, _>>()?;
        entries.sort_by_key(std::fs::DirEntry::file_name);
        for entry in entries {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            let relative = path
                .strip_prefix(staged_root)
                .expect("entry is inside the staged root");
            let target = target_root.join(relative);
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent)?;
                set_private_dir(parent)?;
            }
            if target.try_exists()? && !replace {
                let _ = std::fs::remove_file(&path);
                continue;
            }
            std::fs::rename(&path, &target)?;
            set_private_file(&target)?;
            restored += 1;
        }
    }
    Ok(restored)
}

fn switch_config(layout: &JournalPaths) -> Result<(), RestoreError> {
    let staged = layout.config_staging.join("active-game-profile-v1.json");
    if !staged.try_exists()? {
        return Ok(());
    }
    if layout.config_target.try_exists()? {
        std::fs::rename(&layout.config_target, &layout.config_replaced)?;
    }
    std::fs::rename(&staged, &layout.config_target)?;
    set_private_file(&layout.config_target)?;
    Ok(())
}

fn switch_database(layout: &JournalPaths) -> Result<(), RestoreError> {
    let staged = layout.data_staging.join("gla.sqlite3");
    if layout.live_database.try_exists()? {
        std::fs::rename(&layout.live_database, &layout.replaced_database)?;
    }
    std::fs::rename(&staged, &layout.live_database)?;
    set_private_file(&layout.live_database)?;
    Ok(())
}

fn rollback_database(layout: &JournalPaths) -> Result<(), RestoreError> {
    if layout.live_database.try_exists()? {
        std::fs::remove_file(&layout.live_database)?;
    }
    if layout.replaced_database.try_exists()? {
        std::fs::rename(&layout.replaced_database, &layout.live_database)?;
        fsync_dir(
            layout
                .live_database
                .parent()
                .expect("database path has a parent"),
        )?;
        Ok(())
    } else {
        Err(RestoreError::RollbackImpossible)
    }
}

fn reopen_and_validate(layout: &JournalPaths) -> Result<(), RestoreError> {
    gla_storage_sqlite::validate_backup_file(&layout.live_database)
        .map_err(RestoreError::SafetyBackup)?;
    let mut connection = open_connection(&layout.live_database)?;
    run_migrations(&mut connection)?;
    drop(connection);
    Ok(())
}

/// Removes replaced pre-restore targets and staging once the journal is
/// committed.
fn cleanup_committed(layout: &JournalPaths) -> Result<(), RestoreError> {
    let _ = std::fs::remove_file(&layout.replaced_database);
    let _ = std::fs::remove_file(&layout.config_replaced);
    remove_staging(layout);
    Ok(())
}

/// Built-in rebuildable resources are excluded from the archive. After a
/// restore, any that remain queryable while the resource files are missing
/// are marked failed (reinstall required) and reported; collected cards keep
/// working from their snapshots.
fn reconcile_rebuildable_resources(
    paths: &AppPaths,
    layout: &JournalPaths,
) -> Result<Vec<String>, RestoreError> {
    if matches!(crate::resources::phase5_active_versions(paths), Ok(Some(_))) {
        return Ok(Vec::new());
    }
    let connection = open_connection(&layout.live_database)?;
    let mut statement = connection
        .prepare(
            "SELECT id,kind,version FROM resource_packages
         WHERE origin='built_in_rebuildable' AND state IN ('installed','active')",
        )
        .map_err(gla_storage_sqlite::StorageError::from)?;
    let missing = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })
        .map_err(gla_storage_sqlite::StorageError::from)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(gla_storage_sqlite::StorageError::from)?;
    drop(statement);
    let mut report = Vec::with_capacity(missing.len());
    for (id, kind, version) in missing {
        connection
            .execute(
                "UPDATE resource_packages SET state='failed' WHERE id=?1",
                [id],
            )
            .map_err(gla_storage_sqlite::StorageError::from)?;
        report.push(format!("{kind} {version}"));
    }
    Ok(report)
}

/// Startup crash recovery: deterministically finishes or rolls back an
/// interrupted restore according to the journal and staging validity. Runs
/// before any database connection is opened.
pub fn recover_interrupted_restore(paths: &AppPaths) -> Result<RestoreRecovery, RestoreError> {
    let layout = JournalPaths::new(paths);
    if !layout.journal.try_exists()? {
        // A crash before the prepared journal was written can only leave
        // staging behind; current data was never touched.
        remove_staging(&layout);
        return Ok(RestoreRecovery::Clean);
    }
    let bytes = std::fs::read(&layout.journal)?;
    let journal: RestoreJournal =
        serde_json::from_slice(&bytes).map_err(|_| RestoreError::InvalidJournal)?;
    if journal.version != 1 {
        return Err(RestoreError::InvalidJournal);
    }
    match journal.state.as_str() {
        RestoreJournal::PREPARED => {
            remove_staging(&layout);
            let _ = std::fs::remove_file(&layout.journal);
            fsync_dir(&paths.state)?;
            Ok(RestoreRecovery::DiscardedPrepared)
        }
        RestoreJournal::COMMITTED => {
            cleanup_committed(&layout)?;
            let _ = std::fs::remove_file(&layout.journal);
            fsync_dir(&paths.state)?;
            Ok(RestoreRecovery::CompletedSwitch)
        }
        RestoreJournal::SWITCHING => recover_switching(paths, &layout, &journal),
        _ => Err(RestoreError::InvalidJournal),
    }
}

fn recover_switching(
    paths: &AppPaths,
    layout: &JournalPaths,
    journal: &RestoreJournal,
) -> Result<RestoreRecovery, RestoreError> {
    let staged_database = layout.data_staging.join("gla.sqlite3");
    let staged_valid = match (&journal.database, staged_database.try_exists()?) {
        (Some(expected), true) => hash_file(&staged_database)? == expected.staged_sha256,
        _ => false,
    };
    if staged_valid {
        // Roll forward: the staged database is intact, so finish the switch
        // idempotently. Media/personal merges and the config switch skip
        // work that is already done.
        merge_staged_tree(
            &layout.data_staging.join("media/sha256"),
            &paths.data.join("media/sha256"),
            false,
        )?;
        merge_staged_tree(
            &layout.data_staging.join("personal-dictionaries"),
            &paths.data.join("personal-dictionaries"),
            true,
        )?;
        switch_config(layout)?;
        if !layout.live_database.try_exists()? && layout.replaced_database.try_exists()? {
            // Crashed between the two database renames.
            std::fs::rename(&staged_database, &layout.live_database)?;
            set_private_file(&layout.live_database)?;
        } else if layout.live_database.try_exists()? && staged_database.try_exists()? {
            // Crashed before moving the live database aside.
            let _ = std::fs::remove_file(&layout.replaced_database);
            std::fs::rename(&layout.live_database, &layout.replaced_database)?;
            std::fs::rename(&staged_database, &layout.live_database)?;
            set_private_file(&layout.live_database)?;
        }
        fsync_dir(&paths.data)?;
        reopen_and_validate(layout)?;
        switch_to(layout, RestoreJournal::COMMITTED, journal)?;
        cleanup_committed(layout)?;
        let _ = std::fs::remove_file(&layout.journal);
        fsync_dir(&paths.state)?;
        Ok(RestoreRecovery::CompletedSwitch)
    } else {
        // Roll back: staging no longer validates, so restore the pre-restore
        // database if the switch had already moved it aside.
        if !layout.live_database.try_exists()? {
            if layout.replaced_database.try_exists()? {
                std::fs::rename(&layout.replaced_database, &layout.live_database)?;
                fsync_dir(&paths.data)?;
            } else {
                return Err(RestoreError::RollbackImpossible);
            }
        }
        remove_staging(layout);
        let _ = std::fs::remove_file(&layout.journal);
        fsync_dir(&paths.state)?;
        Ok(RestoreRecovery::RolledBack)
    }
}
