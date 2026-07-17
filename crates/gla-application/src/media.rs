//! Content-addressed media store reconciliation.
//!
//! Collection promotes a retained crop into `media/sha256/` before the SQLite
//! transaction commits, because a file write and a database commit cannot form
//! one transaction. A failed or abandoned transaction therefore leaves the
//! promoted file unreferenced. Bounded startup reconciliation removes those
//! orphans, while never deleting media that any `media_assets` row still
//! references (one asset may be shared by several examples and cards).

use std::{collections::HashSet, path::Path};

use thiserror::Error;

/// Maximum directory entries one reconciliation pass inspects.
pub const MEDIA_RECONCILIATION_MAXIMUM_ENTRIES: usize = 512;

#[derive(Debug, Error)]
pub enum MediaReconciliationError {
    #[error("cannot reconcile the media store: {0}")]
    Io(#[from] std::io::Error),
    #[error("cannot inspect media references: {0}")]
    Storage(#[from] gla_storage_sqlite::StorageError),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MediaReconciliationReport {
    pub inspected: usize,
    pub removed_orphans: usize,
    pub removed_temporary: usize,
    pub remaining_candidates: bool,
}

enum MediaEntryKind<'a> {
    ReferencablePng(&'a str),
    StaleTemporary,
}

fn classify_media_entry_name(name: &str) -> Option<MediaEntryKind<'_>> {
    if let Some(hash) = name.strip_suffix(".png") {
        if is_sha256_hex(hash) {
            return Some(MediaEntryKind::ReferencablePng(hash));
        }
        return None;
    }
    if let Some(hash) = name
        .strip_prefix('.')
        .and_then(|value| value.strip_suffix(".tmp"))
        && is_sha256_hex(hash)
    {
        return Some(MediaEntryKind::StaleTemporary);
    }
    None
}

fn is_sha256_hex(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

/// Removes promoted-but-unreferenced media files and stale promotion
/// temporaries from the content-addressed store under `data_root`.
///
/// Reference-aware: a file whose hash has a `media_assets` row is kept even
/// when several cards/examples share it. Symlinks are never followed; an
/// unreferenced symlink is removed as a link, leaving its target untouched.
/// Without a database there is no reference source, so nothing is deleted.
pub fn reconcile_orphan_media(
    data_root: &Path,
    database_path: &Path,
) -> Result<MediaReconciliationReport, MediaReconciliationError> {
    let mut report = MediaReconciliationReport::default();
    let media_root = data_root.join("media/sha256");
    if !media_root.try_exists()? || !database_path.try_exists()? {
        return Ok(report);
    }
    let connection = gla_storage_sqlite::open_connection(database_path)?;
    let referenced: HashSet<String> =
        gla_storage_sqlite::SqliteMediaRepository::list_content_hashes(&connection)?
            .into_iter()
            .collect();
    let mut candidates = std::fs::read_dir(&media_root)?
        .filter_map(Result::ok)
        .filter(|entry| classify_media_entry_name(&entry.file_name().to_string_lossy()).is_some())
        .collect::<Vec<_>>();
    candidates.sort_by_key(std::fs::DirEntry::file_name);
    report.remaining_candidates = candidates.len() > MEDIA_RECONCILIATION_MAXIMUM_ENTRIES;
    for entry in candidates
        .into_iter()
        .take(MEDIA_RECONCILIATION_MAXIMUM_ENTRIES)
    {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let Some(kind) = classify_media_entry_name(&name) else {
            continue;
        };
        let metadata = std::fs::symlink_metadata(entry.path())?;
        if !(metadata.file_type().is_file() || metadata.file_type().is_symlink()) {
            continue;
        }
        report.inspected += 1;
        match kind {
            MediaEntryKind::StaleTemporary => {
                std::fs::remove_file(entry.path())?;
                report.removed_temporary += 1;
            }
            MediaEntryKind::ReferencablePng(hash) if !referenced.contains(hash) => {
                std::fs::remove_file(entry.path())?;
                report.removed_orphans += 1;
            }
            MediaEntryKind::ReferencablePng(_) => {}
        }
    }
    Ok(report)
}
