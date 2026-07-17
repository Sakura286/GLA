//! Archive v1 export (Phase 6 Gate 9).
//!
//! Export writes a versioned, checksummed, unencrypted ZIP archive without
//! ever mutating current data: snapshot the database online, freeze an
//! allowlisted inventory (database, active game profile, referenced media,
//! user-imported personal dictionaries), hash every member, write a private
//! staging archive, fully re-validate it, then publish into the user-chosen
//! destination with a non-clobbering atomic link.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use gla_domain::Timestamp;
use gla_storage_sqlite::{
    LATEST_SCHEMA_VERSION, SqliteMediaRepository, SqliteResourceRepository, open_connection,
    run_migrations,
};
use sha2::Digest;
use thiserror::Error;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use crate::archive::{
    ARCHIVE_SCHEMA_VERSION, ArchiveError, ArchiveLimits, ArchiveManifest, ArchiveMember,
    ArchiveMemberKind, CONFIG_MEMBER_NAME, DATABASE_MEMBER_NAME, EXCLUDED_CATEGORIES,
    INCLUDED_CATEGORIES, MANIFEST_MEMBER_NAME, MEDIA_MEMBER_PREFIX, hex_encode, validate_archive,
};
use crate::paths::AppPaths;

#[derive(Debug, Error)]
pub enum ExportError {
    #[error("archive validation failed: {0}")]
    Archive(#[from] ArchiveError),
    #[error("export I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("export storage error: {0}")]
    Storage(#[from] gla_storage_sqlite::StorageError),
    #[error("database snapshot failed: {0}")]
    Snapshot(#[from] gla_storage_sqlite::BackupError),
    #[error("the export was cancelled")]
    Cancelled,
    #[error("the destination file already exists")]
    DestinationExists,
    #[error("an inventory file changed while exporting")]
    InventoryChanged,
    #[error("an inventory path is not a regular file")]
    NotRegularFile,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportReport {
    pub destination: PathBuf,
    pub archive_bytes: u64,
    /// Members other than the manifest itself.
    pub member_count: usize,
    pub media_included: usize,
    /// Referenced media rows whose file was already missing; the card
    /// degrades to text-only on restore instead of blocking the export.
    pub media_missing: usize,
    pub personal_dictionaries_included: usize,
}

struct MemberSource {
    archive_path: String,
    kind: ArchiveMemberKind,
    source: PathBuf,
    size: u64,
}

/// Removes the private staging directory on every exit path.
struct StagingDir(PathBuf);

impl Drop for StagingDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn check_cancel(cancel: Option<&AtomicBool>) -> Result<(), ExportError> {
    if cancel.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
        return Err(ExportError::Cancelled);
    }
    Ok(())
}

pub fn export_archive(
    paths: &AppPaths,
    destination: &Path,
    now: Timestamp,
    app_version: Option<&str>,
    limits: &ArchiveLimits,
    cancel: Option<&AtomicBool>,
) -> Result<ExportReport, ExportError> {
    check_cancel(cancel)?;
    if destination.try_exists()? {
        return Err(ExportError::DestinationExists);
    }
    let parent = destination
        .parent()
        .ok_or_else(|| ExportError::Io(std::io::Error::other("destination has no parent")))?;
    if !parent.is_dir() {
        return Err(ExportError::Io(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "destination directory does not exist",
        )));
    }

    std::fs::create_dir_all(&paths.state)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&paths.state, std::fs::Permissions::from_mode(0o700))?;
    }
    let staging = StagingDir(unique_staging_dir(&paths.state)?);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&staging.0, std::fs::Permissions::from_mode(0o700))?;
    }

    // 1. Online validated snapshot of the live database.
    let database_path = paths.data.join("gla.sqlite3");
    let mut connection = open_connection(&database_path)?;
    run_migrations(&mut connection)?;
    let snapshot_path = staging.0.join("database.sqlite3");
    gla_storage_sqlite::snapshot_database_to(&connection, &snapshot_path, cancel)?;
    drop(connection);
    check_cancel(cancel)?;

    // 2. Freeze the allowlisted inventory from the snapshot.
    let (sources, media_missing, personal_count) = {
        let snapshot = open_connection(&snapshot_path)?;
        let hashes = SqliteMediaRepository::list_content_hashes(&snapshot)?;
        let personal_ids = SqliteResourceRepository::list_user_imported_personal_ids(&snapshot)?;
        drop(snapshot);
        collect_inventory(
            paths,
            &snapshot_path,
            &hashes,
            &personal_ids,
            limits,
            cancel,
        )?
    };
    if sources.len() + 1 > limits.max_members {
        return Err(ExportError::Archive(ArchiveError::TooManyMembers));
    }

    // 3. Hash every member once for the canonical manifest.
    let mut members = Vec::with_capacity(sources.len());
    let mut total_expanded = 0_u64;
    for source in &sources {
        check_cancel(cancel)?;
        if source.size > limits.max_member_bytes {
            return Err(ExportError::Archive(ArchiveError::MemberTooLarge));
        }
        let digest = hash_file(&source.source, cancel)?;
        if source.kind == ArchiveMemberKind::Media {
            let expected =
                &source.archive_path[MEDIA_MEMBER_PREFIX.len()..source.archive_path.len() - 4];
            if digest != expected {
                return Err(ExportError::Archive(ArchiveError::MediaHashMismatch));
            }
        }
        total_expanded = total_expanded
            .checked_add(source.size)
            .ok_or(ArchiveError::ArchiveTooLarge)?;
        if total_expanded > limits.max_total_expanded_bytes {
            return Err(ExportError::Archive(ArchiveError::ArchiveTooLarge));
        }
        members.push(ArchiveMember {
            path: source.archive_path.clone(),
            kind: source.kind,
            byte_length: source.size,
            sha256: digest,
        });
    }
    let media_included = members
        .iter()
        .filter(|member| member.kind == ArchiveMemberKind::Media)
        .count();
    let manifest = ArchiveManifest {
        archive_schema_version: ARCHIVE_SCHEMA_VERSION,
        database_schema_version: u32::try_from(LATEST_SCHEMA_VERSION)
            .expect("the schema version fits in u32"),
        created_at: now.to_storage_string(),
        app_version: app_version.map(str::to_owned),
        included_categories: INCLUDED_CATEGORIES.map(str::to_owned).to_vec(),
        excluded_categories: EXCLUDED_CATEGORIES.map(str::to_owned).to_vec(),
        members,
    };
    let manifest_bytes = manifest
        .canonical_json()
        .map_err(|error| ExportError::Io(std::io::Error::other(error)))?;

    // 4. Write the staging archive, re-hashing every member against the
    //    frozen inventory to catch concurrent mutation.
    let staging_zip = staging.0.join("archive.zip");
    write_staging_archive(
        &sources,
        &manifest.members,
        &manifest_bytes,
        &staging_zip,
        cancel,
    )?;
    check_cancel(cancel)?;

    // 5. Fully re-validate the staged archive before publishing anything.
    let scratch = staging.0.join("scratch");
    std::fs::create_dir_all(&scratch)?;
    validate_archive(&staging_zip, &scratch, limits)?;
    check_cancel(cancel)?;

    // 6. Publish: non-clobbering atomic link into the user destination.
    let archive_bytes = std::fs::metadata(&staging_zip)?.len();
    publish(&staging_zip, destination)?;
    Ok(ExportReport {
        destination: destination.to_path_buf(),
        archive_bytes,
        member_count: manifest.members.len(),
        media_included,
        media_missing,
        personal_dictionaries_included: personal_count,
    })
}

fn unique_staging_dir(state: &Path) -> Result<PathBuf, ExportError> {
    for attempt in 0..100_u32 {
        let candidate = state.join(format!(
            ".archive-staging-{}-{}-{attempt}",
            std::process::id(),
            Timestamp::now().to_storage_string().replace([':', '.'], "")
        ));
        match std::fs::create_dir(&candidate) {
            Ok(()) => return Ok(candidate),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error.into()),
        }
    }
    Err(ExportError::Io(std::io::Error::other(
        "cannot allocate a staging directory",
    )))
}

fn collect_inventory(
    paths: &AppPaths,
    snapshot_path: &Path,
    media_hashes: &[String],
    personal_ids: &[String],
    limits: &ArchiveLimits,
    cancel: Option<&AtomicBool>,
) -> Result<(Vec<MemberSource>, usize, usize), ExportError> {
    let mut sources = Vec::new();
    sources.push(MemberSource {
        archive_path: DATABASE_MEMBER_NAME.to_owned(),
        kind: ArchiveMemberKind::Database,
        size: std::fs::metadata(snapshot_path)?.len(),
        source: snapshot_path.to_path_buf(),
    });

    let config = paths.config.join("active-game-profile-v1.json");
    if config.try_exists()? {
        let metadata = std::fs::symlink_metadata(&config)?;
        if !metadata.file_type().is_file() {
            return Err(ExportError::NotRegularFile);
        }
        sources.push(MemberSource {
            archive_path: CONFIG_MEMBER_NAME.to_owned(),
            kind: ArchiveMemberKind::Config,
            size: metadata.len(),
            source: config,
        });
    }

    let mut media_missing = 0_usize;
    for hash in media_hashes {
        check_cancel(cancel)?;
        let path = paths.data.join("media/sha256").join(format!("{hash}.png"));
        match std::fs::symlink_metadata(&path) {
            Ok(metadata) => {
                if !metadata.file_type().is_file() {
                    return Err(ExportError::NotRegularFile);
                }
                sources.push(MemberSource {
                    archive_path: format!("{MEDIA_MEMBER_PREFIX}{hash}.png"),
                    kind: ArchiveMemberKind::Media,
                    size: metadata.len(),
                    source: path,
                });
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                media_missing += 1;
            }
            Err(error) => return Err(error.into()),
        }
    }

    let mut personal_count = 0_usize;
    for id in personal_ids {
        let root = paths.data.join("personal-dictionaries").join(id);
        if !root.try_exists()? {
            continue;
        }
        collect_personal_dictionary(
            &root,
            &format!("personal-dictionaries/{id}"),
            limits,
            &mut sources,
        )?;
        personal_count += 1;
    }
    Ok((sources, media_missing, personal_count))
}

fn collect_personal_dictionary(
    root: &Path,
    prefix: &str,
    limits: &ArchiveLimits,
    sources: &mut Vec<MemberSource>,
) -> Result<(), ExportError> {
    let _ = limits;
    let mut stack = vec![(root.to_path_buf(), prefix.to_owned())];
    while let Some((directory, archive_prefix)) = stack.pop() {
        let mut entries = std::fs::read_dir(&directory)?.collect::<Result<Vec<_>, _>>()?;
        entries.sort_by_key(std::fs::DirEntry::file_name);
        for entry in entries {
            let metadata = std::fs::symlink_metadata(entry.path())?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let archive_path = format!("{archive_prefix}/{name}");
            if metadata.file_type().is_dir() {
                stack.push((entry.path(), archive_path));
                continue;
            }
            if !metadata.file_type().is_file() {
                return Err(ExportError::NotRegularFile);
            }
            sources.push(MemberSource {
                archive_path,
                kind: ArchiveMemberKind::PersonalDictionary,
                size: metadata.len(),
                source: entry.path(),
            });
        }
    }
    Ok(())
}

fn hash_file(path: &Path, cancel: Option<&AtomicBool>) -> Result<String, ExportError> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = sha2::Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        check_cancel(cancel)?;
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hex_encode(&hasher.finalize()))
}

fn write_staging_archive(
    sources: &[MemberSource],
    members: &[ArchiveMember],
    manifest_bytes: &[u8],
    staging_zip: &Path,
    cancel: Option<&AtomicBool>,
) -> Result<(), ExportError> {
    let file = std::fs::File::create(staging_zip)?;
    let mut writer = ZipWriter::new(file);
    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .unix_permissions(0o600);
    writer
        .start_file(MANIFEST_MEMBER_NAME, options)
        .map_err(io_zip_error)?;
    writer.write_all(manifest_bytes)?;
    for source in sources {
        check_cancel(cancel)?;
        writer
            .start_file(&source.archive_path, options)
            .map_err(io_zip_error)?;
        let mut input = std::fs::File::open(&source.source)?;
        let mut hasher = sha2::Sha256::new();
        let mut written = 0_u64;
        let mut buffer = [0_u8; 64 * 1024];
        loop {
            let read = input.read(&mut buffer)?;
            if read == 0 {
                break;
            }
            writer.write_all(&buffer[..read])?;
            hasher.update(&buffer[..read]);
            written += read as u64;
        }
        let expected = members
            .iter()
            .find(|member| member.path == source.archive_path)
            .map(|member| member.sha256.as_str())
            .unwrap_or_default();
        if written != source.size || hex_encode(&hasher.finalize()) != expected {
            return Err(ExportError::InventoryChanged);
        }
    }
    let mut file = writer.finish().map_err(io_zip_error)?;
    file.flush()?;
    file.sync_all()?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(staging_zip, std::fs::Permissions::from_mode(0o600))?;
    }
    Ok(())
}

fn io_zip_error(error: zip::result::ZipError) -> std::io::Error {
    std::io::Error::other(error)
}

/// Copies the validated staging archive into the destination directory via a
/// private temporary file and an atomic hard link, so an existing destination
/// is never overwritten and a crash never leaves a partial archive under the
/// final name.
fn publish(staging_zip: &Path, destination: &Path) -> Result<(), ExportError> {
    let parent = destination
        .parent()
        .expect("destination parent checked at export start");
    let file_name = destination
        .file_name()
        .ok_or_else(|| ExportError::Io(std::io::Error::other("destination has no file name")))?
        .to_string_lossy();
    let temp = parent.join(format!(".{file_name}.{}.tmp", std::process::id()));
    let _ = std::fs::remove_file(&temp);
    let publish_result = (|| -> Result<(), ExportError> {
        {
            let mut input = std::fs::File::open(staging_zip)?;
            let mut output = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temp)?;
            std::io::copy(&mut input, &mut output)?;
            output.sync_all()?;
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&temp, std::fs::Permissions::from_mode(0o600))?;
        }
        match std::fs::hard_link(&temp, destination) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                return Err(ExportError::DestinationExists);
            }
            Err(error) => return Err(error.into()),
        }
        std::fs::File::open(parent)?.sync_all()?;
        Ok(())
    })();
    let _ = std::fs::remove_file(&temp);
    publish_result
}
