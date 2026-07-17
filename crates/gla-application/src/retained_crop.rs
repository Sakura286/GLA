use std::{
    fs::OpenOptions,
    io::Write,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

#[cfg(unix)]
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

use gla_domain::UtteranceId;
use sha2::{Digest, Sha256};
use thiserror::Error;

const MAX_RETAINED_CROP_BYTES: u64 = 64 * 1024 * 1024;

/// A retained crop stays eligible for collection for at most one day after
/// recognition (Phase 6 plan); startup and session-start cleanup remove
/// older entries.
pub const RETAINED_CROP_MAXIMUM_AGE: Duration = Duration::from_secs(24 * 60 * 60);

/// Bounded cleanup work per pass.
pub const RETAINED_CROP_CLEANUP_MAXIMUM_ENTRIES: usize = 256;

#[derive(Debug, Error)]
pub enum RetainedCropError {
    #[error("cannot store retained crop: {0}")]
    Io(#[from] std::io::Error),
    #[error("retained crop exceeds the bounded size limit")]
    CropTooLarge,
    #[error("existing content-addressed media does not match its hash")]
    ExistingMediaMismatch,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PromotedCrop {
    pub content_hash: String,
    pub relative_path: String,
    pub absolute_path: PathBuf,
}

#[derive(Debug, Clone)]
pub struct RetainedCropCache {
    root: PathBuf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CropCleanupReport {
    pub inspected: usize,
    pub removed: usize,
    pub remaining_candidates: bool,
}

impl RetainedCropCache {
    pub fn new(cache_root: &Path) -> Self {
        Self {
            root: cache_root.join("reader-crops"),
        }
    }

    pub fn store(
        &self,
        utterance_id: UtteranceId,
        png_bytes: &[u8],
    ) -> Result<PathBuf, RetainedCropError> {
        if png_bytes.len() as u64 > MAX_RETAINED_CROP_BYTES {
            return Err(RetainedCropError::CropTooLarge);
        }
        std::fs::create_dir_all(&self.root)?;
        #[cfg(unix)]
        std::fs::set_permissions(&self.root, std::fs::Permissions::from_mode(0o700))?;
        let path = self.root.join(format!("{utterance_id}.png"));
        let temporary = self.root.join(format!(".{utterance_id}.tmp"));
        if temporary.try_exists()? {
            std::fs::remove_file(&temporary)?;
        }
        let write_result = (|| -> Result<(), std::io::Error> {
            let mut options = OpenOptions::new();
            options.write(true).create_new(true);
            #[cfg(unix)]
            options.mode(0o600);
            let mut file = options.open(&temporary)?;
            file.write_all(png_bytes)?;
            file.sync_all()?;
            drop(file);
            std::fs::rename(&temporary, &path)?;
            #[cfg(unix)]
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
            OpenOptions::new().read(true).open(&self.root)?.sync_all()?;
            Ok(())
        })();
        if write_result.is_err() {
            let _ = std::fs::remove_file(&temporary);
        }
        write_result?;
        Ok(path)
    }

    pub fn cleanup_expired(
        &self,
        now: SystemTime,
        maximum_age: Duration,
        maximum_entries: usize,
    ) -> Result<CropCleanupReport, RetainedCropError> {
        if !self.root.try_exists()? {
            return Ok(CropCleanupReport {
                inspected: 0,
                removed: 0,
                remaining_candidates: false,
            });
        }
        let mut candidates = std::fs::read_dir(&self.root)?
            .filter_map(Result::ok)
            .filter(|entry| is_internal_crop_name(&entry.file_name().to_string_lossy()))
            .collect::<Vec<_>>();
        candidates.sort_by_key(std::fs::DirEntry::file_name);
        let remaining_candidates = candidates.len() > maximum_entries;
        let mut inspected = 0;
        let mut removed = 0;
        for entry in candidates.into_iter().take(maximum_entries) {
            inspected += 1;
            let metadata = std::fs::symlink_metadata(entry.path())?;
            if !(metadata.file_type().is_file() || metadata.file_type().is_symlink()) {
                continue;
            }
            let age = now.duration_since(metadata.modified()?).unwrap_or_default();
            if age >= maximum_age {
                std::fs::remove_file(entry.path())?;
                removed += 1;
            }
        }
        Ok(CropCleanupReport {
            inspected,
            removed,
            remaining_candidates,
        })
    }

    /// True while a retained crop for this utterance still waits in the
    /// private cache. The collection UI uses it to show screenshot
    /// availability before the user confirms.
    pub fn contains(&self, utterance_id: UtteranceId) -> bool {
        self.root.join(format!("{utterance_id}.png")).is_file()
    }

    pub fn promote(
        &self,
        utterance_id: UtteranceId,
        data_root: &Path,
    ) -> Result<PromotedCrop, RetainedCropError> {
        let cached = self.root.join(format!("{utterance_id}.png"));
        let metadata = std::fs::symlink_metadata(&cached)?;
        if !metadata.file_type().is_file() || metadata.len() > MAX_RETAINED_CROP_BYTES {
            return Err(RetainedCropError::CropTooLarge);
        }
        let bytes = std::fs::read(&cached)?;
        let content_hash = sha256_hex(&bytes);
        let relative_path = format!("media/sha256/{content_hash}.png");
        let media_root = data_root.join("media/sha256");
        std::fs::create_dir_all(&media_root)?;
        #[cfg(unix)]
        std::fs::set_permissions(&media_root, std::fs::Permissions::from_mode(0o700))?;
        let absolute_path = data_root.join(&relative_path);
        if absolute_path.try_exists()? {
            let existing = std::fs::read(&absolute_path)?;
            if sha256_hex(&existing) != content_hash {
                return Err(RetainedCropError::ExistingMediaMismatch);
            }
        } else {
            let temporary = media_root.join(format!(".{content_hash}.tmp"));
            if temporary.try_exists()? {
                std::fs::remove_file(&temporary)?;
            }
            let write_result = (|| -> Result<(), std::io::Error> {
                let mut options = OpenOptions::new();
                options.write(true).create_new(true);
                #[cfg(unix)]
                options.mode(0o600);
                let mut file = options.open(&temporary)?;
                file.write_all(&bytes)?;
                file.sync_all()?;
                drop(file);
                std::fs::rename(&temporary, &absolute_path)?;
                #[cfg(unix)]
                std::fs::set_permissions(&absolute_path, std::fs::Permissions::from_mode(0o600))?;
                OpenOptions::new()
                    .read(true)
                    .open(&media_root)?
                    .sync_all()?;
                Ok(())
            })();
            if write_result.is_err() {
                let _ = std::fs::remove_file(&temporary);
            }
            write_result?;
        }
        std::fs::remove_file(cached)?;
        Ok(PromotedCrop {
            content_hash,
            relative_path,
            absolute_path,
        })
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let digest = Sha256::digest(bytes);
    let mut encoded = String::with_capacity(64);
    for byte in digest {
        encoded.push(HEX[usize::from(byte >> 4)] as char);
        encoded.push(HEX[usize::from(byte & 0x0f)] as char);
    }
    encoded
}

fn is_internal_crop_name(name: &str) -> bool {
    let uuid_like = |value: &str| {
        value.len() == 36
            && value.bytes().enumerate().all(|(index, byte)| {
                if matches!(index, 8 | 13 | 18 | 23) {
                    byte == b'-'
                } else {
                    byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)
                }
            })
    };
    name.strip_suffix(".png").is_some_and(uuid_like)
        || name
            .strip_prefix('.')
            .and_then(|value| value.strip_suffix(".tmp"))
            .is_some_and(uuid_like)
}

#[cfg(test)]
mod tests {
    use std::{
        os::unix::fs::PermissionsExt,
        time::{Duration, SystemTime},
    };

    use gla_domain::UtteranceId;

    use super::RetainedCropCache;

    #[test]
    fn retained_crop_path_and_permissions_are_private_and_internal() {
        let directory = tempfile::tempdir().unwrap();
        let cache = RetainedCropCache::new(directory.path());
        let utterance_id = UtteranceId::new();
        let bytes = b"synthetic-png-fixture";

        let path = cache.store(utterance_id, bytes).unwrap();

        assert_eq!(
            path,
            directory
                .path()
                .join("reader-crops")
                .join(format!("{utterance_id}.png"))
        );
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        assert_eq!(
            path.parent()
                .unwrap()
                .metadata()
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o700
        );
        assert_eq!(path.metadata().unwrap().permissions().mode() & 0o777, 0o600);
    }

    #[test]
    fn retained_crop_store_rejects_bytes_above_the_bounded_limit() {
        let directory = tempfile::tempdir().unwrap();
        let cache = RetainedCropCache::new(directory.path());
        let utterance_id = UtteranceId::new();
        let oversized = vec![0_u8; (super::MAX_RETAINED_CROP_BYTES + 1) as usize];

        assert!(matches!(
            cache.store(utterance_id, &oversized),
            Err(super::RetainedCropError::CropTooLarge)
        ));
        assert!(
            !directory
                .path()
                .join("reader-crops")
                .join(format!("{utterance_id}.png"))
                .exists()
        );
    }

    #[test]
    fn cleanup_is_age_checked_and_bounded() {
        let directory = tempfile::tempdir().unwrap();
        let cache = RetainedCropCache::new(directory.path());
        let first = cache
            .store(UtteranceId::new(), b"synthetic-png-one")
            .unwrap();
        let second = cache
            .store(UtteranceId::new(), b"synthetic-png-two")
            .unwrap();
        let future = SystemTime::now() + Duration::from_secs(60);

        let first_pass = cache
            .cleanup_expired(future, Duration::from_secs(1), 1)
            .unwrap();

        assert_eq!(first_pass.inspected, 1);
        assert_eq!(first_pass.removed, 1);
        assert!(first_pass.remaining_candidates);
        assert_ne!(first.exists(), second.exists());

        let second_pass = cache
            .cleanup_expired(future, Duration::from_secs(1), 1)
            .unwrap();
        assert_eq!(second_pass.removed, 1);
        assert!(!first.exists());
        assert!(!second.exists());
    }

    #[test]
    fn contains_reports_only_stored_crops() {
        let directory = tempfile::tempdir().unwrap();
        let cache = RetainedCropCache::new(directory.path());
        let stored = UtteranceId::new();
        let other = UtteranceId::new();

        assert!(!cache.contains(stored));
        cache.store(stored, b"synthetic-png-fixture").unwrap();
        assert!(cache.contains(stored));
        assert!(!cache.contains(other));

        let data_root = directory.path().join("data");
        cache.promote(stored, &data_root).unwrap();
        assert!(!cache.contains(stored));
    }

    #[test]
    fn promotion_is_content_addressed_private_and_deduplicated() {
        let directory = tempfile::tempdir().unwrap();
        let cache_root = directory.path().join("cache");
        let data_root = directory.path().join("data");
        let cache = RetainedCropCache::new(&cache_root);
        let first_id = UtteranceId::new();
        let second_id = UtteranceId::new();
        let bytes = b"synthetic-png-promotion";
        cache.store(first_id, bytes).unwrap();
        cache.store(second_id, bytes).unwrap();

        let first = cache.promote(first_id, &data_root).unwrap();
        let second = cache.promote(second_id, &data_root).unwrap();

        assert_eq!(first, second);
        assert_eq!(first.content_hash.len(), 64);
        assert_eq!(
            first.relative_path,
            format!("media/sha256/{}.png", first.content_hash)
        );
        assert_eq!(std::fs::read(&first.absolute_path).unwrap(), bytes);
        assert_eq!(
            first.absolute_path.metadata().unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert!(
            !cache_root
                .join("reader-crops")
                .join(format!("{first_id}.png"))
                .exists()
        );
        assert!(
            !cache_root
                .join("reader-crops")
                .join(format!("{second_id}.png"))
                .exists()
        );
    }
}
