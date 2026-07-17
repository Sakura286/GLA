//! Archive schema v1: manifest, member-path policy and full validation.
//!
//! The manual export/restore archive is an unencrypted ZIP container with an
//! allowlisted root layout:
//!
//! ```text
//! manifest.json
//! database/gla.sqlite3
//! config/active-game-profile-v1.json          # when present
//! media/sha256/<validated-hash>.png           # referenced only
//! personal-dictionaries/<validated-id>/...    # user-imported only
//! ```
//!
//! `manifest.json` declares the archive/database schema versions, creation
//! instant, included/excluded categories and every member's path, kind, byte
//! length and SHA-256. It never contains absolute source paths, secrets,
//! dialogue excerpts or dictionary bodies.
//!
//! [`validate_archive`] is shared by export (self-check before publishing)
//! and restore (Gate 10); it enforces the hostile-input rules frozen in
//! `fixtures/phase6/archive-cases-v1.json`.

use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::Path;

use serde::{Deserialize, Serialize};
use sha2::Digest;
use thiserror::Error;
use unicode_normalization::UnicodeNormalization;
use zip::{CompressionMethod, ZipArchive};

/// Archive schema version written into and required from `manifest.json`.
pub const ARCHIVE_SCHEMA_VERSION: u32 = 1;

pub const MANIFEST_MEMBER_NAME: &str = "manifest.json";
pub const DATABASE_MEMBER_NAME: &str = "database/gla.sqlite3";
pub const CONFIG_MEMBER_NAME: &str = "config/active-game-profile-v1.json";
pub const MEDIA_MEMBER_PREFIX: &str = "media/sha256/";
pub const PERSONAL_DICTIONARIES_PREFIX: &str = "personal-dictionaries/";

/// Categories whose contents are inside the archive, declared in the manifest.
pub const INCLUDED_CATEGORIES: [&str; 4] = ["database", "config", "media", "personal_dictionaries"];
/// Categories structurally excluded from the archive, declared in the
/// manifest so restore can reconcile rebuildable resources.
pub const EXCLUDED_CATEGORIES: [&str; 6] = [
    "cache",
    "runtime",
    "logs",
    "automatic_backups",
    "keyring",
    "built_in_resources",
];

/// Versioned production limits. Tests inject the much smaller values frozen
/// in `fixtures/phase6/archive-cases-v1.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArchiveLimits {
    pub max_members: usize,
    pub max_member_bytes: u64,
    pub max_total_expanded_bytes: u64,
}

pub const ARCHIVE_LIMITS: ArchiveLimits = ArchiveLimits {
    max_members: 10_000,
    max_member_bytes: 512 * 1024 * 1024,
    max_total_expanded_bytes: 2 * 1024 * 1024 * 1024,
};

/// Member kind, derived from and validated against the allowlisted path.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArchiveMemberKind {
    Database,
    Config,
    Media,
    PersonalDictionary,
}

impl ArchiveMemberKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Database => "database",
            Self::Config => "config",
            Self::Media => "media",
            Self::PersonalDictionary => "personal_dictionary",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArchiveMember {
    pub path: String,
    pub kind: ArchiveMemberKind,
    pub byte_length: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArchiveManifest {
    pub archive_schema_version: u32,
    pub database_schema_version: u32,
    pub created_at: String,
    pub app_version: Option<String>,
    pub included_categories: Vec<String>,
    pub excluded_categories: Vec<String>,
    pub members: Vec<ArchiveMember>,
}

impl ArchiveManifest {
    /// Deterministic serialization: fixed struct field order and members
    /// sorted by path, so identical inventories produce identical bytes.
    pub fn canonical_json(&self) -> Result<Vec<u8>, serde_json::Error> {
        let mut canonical = self.clone();
        canonical.members.sort_by(|a, b| a.path.cmp(&b.path));
        serde_json::to_vec(&canonical)
    }
}

/// Error names match the `expected_error` taxonomy frozen in
/// `fixtures/phase6/archive-cases-v1.json`.
#[derive(Debug, Error)]
pub enum ArchiveError {
    #[error("the archive is truncated or not a readable ZIP container")]
    TruncatedArchive,
    #[error("an archive member path is unsafe or outside the allowlisted layout")]
    UnsafePath,
    #[error("the archive contains a duplicate member path")]
    DuplicatePath,
    #[error("the archive contains member paths that collide after Unicode/case folding")]
    AmbiguousPath,
    #[error("an archive member is not a regular file")]
    NonRegularMember,
    #[error("an archive member exceeds the per-member size limit")]
    MemberTooLarge,
    #[error("the archive has too many members")]
    TooManyMembers,
    #[error("the archive exceeds the total expanded-size limit")]
    ArchiveTooLarge,
    #[error("the archive manifest is missing or invalid")]
    InvalidManifest,
    #[error("the archive contains a member not listed in the manifest")]
    UnlistedMember,
    #[error("the archive is missing a member listed in the manifest")]
    MissingMember,
    #[error("an archive member's content does not match the manifest checksum")]
    ChecksumMismatch,
    #[error("an archive member is encrypted")]
    EncryptedMember,
    #[error("an archive member uses an unsupported compression method")]
    UnsupportedCompression,
    #[error("unsupported archive schema version {found}; expected {supported}")]
    UnsupportedArchiveVersion { found: u32, supported: u32 },
    #[error(
        "unsupported archived database schema version {found}; latest supported is {supported}"
    )]
    UnsupportedDatabaseVersion { found: i64, supported: i64 },
    #[error("a media member's content does not match its content-addressed path")]
    MediaHashMismatch,
    #[error("the archived database failed validation: {0}")]
    InvalidDatabase(String),
    #[error("archive I/O error: {0}")]
    Io(#[from] std::io::Error),
}

/// Structural member-path safety: UTF-8, relative, canonical separators and
/// no traversal. Allowlist-shape rules are checked separately by
/// [`member_kind_for_path`] after listing checks.
fn validated_member_path(raw: &[u8]) -> Result<String, ArchiveError> {
    let name = std::str::from_utf8(raw).map_err(|_| ArchiveError::UnsafePath)?;
    if name.is_empty()
        || name.starts_with('/')
        || name.ends_with('/')
        || name
            .bytes()
            .any(|byte| byte == 0 || byte == b'\\' || byte == b':')
    {
        return Err(ArchiveError::UnsafePath);
    }
    for component in name.split('/') {
        if component.is_empty() || component == "." || component == ".." {
            return Err(ArchiveError::UnsafePath);
        }
    }
    Ok(name.to_owned())
}

/// NFC + case folding used to detect ambiguous sibling paths (the frozen
/// `café` NFC/NFD and `A.png`/`a.png` cases).
fn collision_fold(path: &str) -> String {
    path.nfc().flat_map(char::to_lowercase).collect()
}

/// Maps a structurally safe path to its allowlisted member kind, or `None`
/// when the path is outside the archive layout.
pub fn member_kind_for_path(path: &str) -> Option<ArchiveMemberKind> {
    if path == DATABASE_MEMBER_NAME {
        return Some(ArchiveMemberKind::Database);
    }
    if path == CONFIG_MEMBER_NAME {
        return Some(ArchiveMemberKind::Config);
    }
    if let Some(file) = path.strip_prefix(MEDIA_MEMBER_PREFIX) {
        let hash = file.strip_suffix(".png")?;
        if hash.len() == 64
            && hash
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        {
            return Some(ArchiveMemberKind::Media);
        }
        return None;
    }
    if let Some(rest) = path.strip_prefix(PERSONAL_DICTIONARIES_PREFIX) {
        let (id, file) = rest.split_once('/')?;
        if !is_canonical_uuid(id)
            || file.is_empty()
            || file
                .split('/')
                .any(|component| component.is_empty() || component == "." || component == "..")
        {
            return None;
        }
        return Some(ArchiveMemberKind::PersonalDictionary);
    }
    None
}

fn is_canonical_uuid(value: &str) -> bool {
    value.len() == 36
        && value.bytes().enumerate().all(|(index, byte)| {
            if matches!(index, 8 | 13 | 18 | 23) {
                byte == b'-'
            } else {
                byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)
            }
        })
}

pub(crate) fn hex_encode(digest: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut encoded = String::with_capacity(64);
    for byte in digest {
        encoded.push(HEX[usize::from(byte >> 4)] as char);
        encoded.push(HEX[usize::from(byte & 0x0f)] as char);
    }
    encoded
}

/// An archive that passed every structural, manifest, checksum and database
/// check. Gate 10 restore consumes this to stage the validated members.
#[derive(Debug)]
pub struct ValidatedArchive {
    pub manifest: ArchiveManifest,
}

/// Unix file-type bits that ZIP members may carry; anything but a regular
/// file (or an untyped entry) is rejected before any content is read.
fn is_non_regular_unix_mode(mode: Option<u32>) -> bool {
    const FILE_TYPE_MASK: u32 = 0o170000;
    const REGULAR_FILE: u32 = 0o100000;
    match mode {
        Some(mode) => mode & FILE_TYPE_MASK != REGULAR_FILE,
        None => false,
    }
}

/// Fully validates an archive v1 container: bounded ZIP structure, safe
/// unique allowlisted paths, manifest completeness, per-member size and
/// SHA-256, media hash/path agreement, and archived-database integrity plus
/// a supported schema version. `scratch_dir` must be a private writable
/// directory used to stage the database member for SQLite checks.
pub fn validate_archive(
    archive_path: &Path,
    scratch_dir: &Path,
    limits: &ArchiveLimits,
) -> Result<ValidatedArchive, ArchiveError> {
    let file = std::fs::File::open(archive_path)?;

    // Pass 0: stream the local headers (names only, never decompressed). The
    // central-directory reader below indexes entries by name and would
    // silently collapse duplicates, so duplicate/ambiguous detection must
    // happen here.
    let local_names = local_member_names(&file)?;
    if local_names.len() > limits.max_members {
        return Err(ArchiveError::TooManyMembers);
    }
    let mut exact_local = HashSet::with_capacity(local_names.len());
    let mut folded_local = HashSet::with_capacity(local_names.len());
    for raw in &local_names {
        let name = std::str::from_utf8(raw).map_err(|_| ArchiveError::UnsafePath)?;
        if !exact_local.insert(name.to_owned()) {
            return Err(ArchiveError::DuplicatePath);
        }
        if !folded_local.insert(collision_fold(name)) {
            return Err(ArchiveError::AmbiguousPath);
        }
    }

    let mut archive = ZipArchive::new(file).map_err(|_| ArchiveError::TruncatedArchive)?;
    if archive.len() > limits.max_members {
        return Err(ArchiveError::TooManyMembers);
    }

    // Pass 1: header-level checks only; no member content is read yet.
    let mut names = Vec::with_capacity(archive.len());
    let mut exact_names = HashSet::with_capacity(archive.len());
    let mut folded_names = HashSet::with_capacity(archive.len());
    let mut declared_total = 0_u64;
    for index in 0..archive.len() {
        let raw = archive
            .by_index_raw(index)
            .map_err(|_| ArchiveError::TruncatedArchive)?;
        if raw.encrypted() {
            return Err(ArchiveError::EncryptedMember);
        }
        if raw.is_dir() || raw.is_symlink() || is_non_regular_unix_mode(raw.unix_mode()) {
            return Err(ArchiveError::NonRegularMember);
        }
        let name = validated_member_path(raw.name_raw())?;
        if !exact_names.insert(name.clone()) {
            return Err(ArchiveError::DuplicatePath);
        }
        if !folded_names.insert(collision_fold(&name)) {
            return Err(ArchiveError::AmbiguousPath);
        }
        if !matches!(
            raw.compression(),
            CompressionMethod::Stored | CompressionMethod::Deflated
        ) {
            return Err(ArchiveError::UnsupportedCompression);
        }
        // The manifest is exempt from the per-member data limit: its size is
        // inherently bounded by the member count and is capped separately.
        if name != MANIFEST_MEMBER_NAME && raw.size() > limits.max_member_bytes {
            return Err(ArchiveError::MemberTooLarge);
        }
        declared_total = declared_total
            .checked_add(raw.size())
            .ok_or(ArchiveError::ArchiveTooLarge)?;
        if declared_total > limits.max_total_expanded_bytes {
            return Err(ArchiveError::ArchiveTooLarge);
        }
        names.push(name);
    }

    // Pass 2: manifest parse, version gate and listing completeness.
    let manifest_bytes = read_member_bounded(&mut archive, MANIFEST_MEMBER_NAME, limits).map_err(
        |error| match error {
            ArchiveError::MissingMember | ArchiveError::TruncatedArchive => {
                ArchiveError::InvalidManifest
            }
            other => other,
        },
    )?;
    let manifest: ArchiveManifest =
        serde_json::from_slice(&manifest_bytes).map_err(|_| ArchiveError::InvalidManifest)?;
    if manifest.archive_schema_version != ARCHIVE_SCHEMA_VERSION {
        return Err(ArchiveError::UnsupportedArchiveVersion {
            found: manifest.archive_schema_version,
            supported: ARCHIVE_SCHEMA_VERSION,
        });
    }
    let mut listed: HashMap<String, &ArchiveMember> =
        HashMap::with_capacity(manifest.members.len());
    for member in &manifest.members {
        let path = validated_member_path(member.path.as_bytes())?;
        let kind = member_kind_for_path(&path).ok_or(ArchiveError::UnsafePath)?;
        if kind != member.kind
            || member.sha256.len() != 64
            || !member
                .sha256
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        {
            return Err(ArchiveError::InvalidManifest);
        }
        if listed.insert(path, member).is_some() {
            return Err(ArchiveError::DuplicatePath);
        }
    }
    for name in &names {
        if name != MANIFEST_MEMBER_NAME && !listed.contains_key(name) {
            return Err(ArchiveError::UnlistedMember);
        }
    }
    for path in listed.keys() {
        if !exact_names.contains(path) {
            return Err(ArchiveError::MissingMember);
        }
    }

    // Pass 3: streamed content verification in deterministic path order.
    let mut members: Vec<&ArchiveMember> = manifest.members.iter().collect();
    members.sort_by(|a, b| a.path.cmp(&b.path));
    let mut observed_total = 0_u64;
    for member in members {
        let mut entry = archive
            .by_name(&member.path)
            .map_err(|_| ArchiveError::MissingMember)?;
        let mut hasher = sha2::Sha256::new();
        let mut observed = 0_u64;
        let scratch_database = (member.kind == ArchiveMemberKind::Database).then(|| {
            let path = scratch_dir.join("archive-validating-database.sqlite3");
            let _ = std::fs::remove_file(&path);
            path
        });
        let mut scratch_file = match &scratch_database {
            Some(path) => Some(std::fs::File::create(path)?),
            None => None,
        };
        let hash_result = (|| -> Result<String, ArchiveError> {
            let mut buffer = [0_u8; 16 * 1024];
            loop {
                let read = entry.read(&mut buffer)?;
                if read == 0 {
                    break;
                }
                observed = observed
                    .checked_add(read as u64)
                    .ok_or(ArchiveError::ArchiveTooLarge)?;
                if observed > limits.max_member_bytes {
                    return Err(ArchiveError::MemberTooLarge);
                }
                hasher.update(&buffer[..read]);
                if let Some(file) = scratch_file.as_mut() {
                    use std::io::Write;
                    file.write_all(&buffer[..read])?;
                }
            }
            Ok(hex_encode(&hasher.finalize()))
        })();
        drop(entry);
        let digest = hash_result?;
        if let Some(file) = scratch_file.as_mut() {
            use std::io::Write;
            file.flush()?;
            file.sync_all()?;
        }
        drop(scratch_file);
        observed_total = observed_total
            .checked_add(observed)
            .ok_or(ArchiveError::ArchiveTooLarge)?;
        if observed_total > limits.max_total_expanded_bytes {
            return Err(ArchiveError::ArchiveTooLarge);
        }
        if observed != member.byte_length || digest != member.sha256 {
            return Err(ArchiveError::ChecksumMismatch);
        }
        match member.kind {
            ArchiveMemberKind::Media => {
                let expected =
                    member.path[MEDIA_MEMBER_PREFIX.len()..member.path.len() - 4].to_owned();
                if digest != expected {
                    return Err(ArchiveError::MediaHashMismatch);
                }
            }
            ArchiveMemberKind::Database => {
                let path = scratch_database.expect("database scratch path set above");
                let validation = validate_archived_database(&path);
                let _ = std::fs::remove_file(&path);
                validation?;
            }
            _ => {}
        }
    }
    Ok(ValidatedArchive { manifest })
}

/// Reads every local-header member name in order without decompressing any
/// content (the streaming reader skips raw compressed bytes on drop).
fn local_member_names(file: &std::fs::File) -> Result<Vec<Vec<u8>>, ArchiveError> {
    let mut reader = std::io::BufReader::new(file);
    let mut names = Vec::new();
    loop {
        match zip::read::read_zipfile_from_stream(&mut reader) {
            Ok(Some(entry)) => names.push(entry.name_raw().to_vec()),
            Ok(None) => return Ok(names),
            // The streaming reader reports the encryption flag with this
            // exact message when crypto features are disabled.
            Err(zip::result::ZipError::UnsupportedArchive("Encrypted files are not supported")) => {
                return Err(ArchiveError::EncryptedMember);
            }
            Err(_) => return Err(ArchiveError::TruncatedArchive),
        }
    }
}

fn read_member_bounded(
    archive: &mut ZipArchive<std::fs::File>,
    name: &str,
    limits: &ArchiveLimits,
) -> Result<Vec<u8>, ArchiveError> {
    let cap = if name == MANIFEST_MEMBER_NAME {
        manifest_byte_cap(limits)
    } else {
        limits.max_member_bytes
    };
    let mut entry = archive
        .by_name(name)
        .map_err(|_| ArchiveError::MissingMember)?;
    let mut bytes = Vec::new();
    entry
        .by_ref()
        .take(cap.saturating_add(1))
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > cap {
        return Err(ArchiveError::MemberTooLarge);
    }
    Ok(bytes)
}

/// Canonical manifest entries cost well under 512 bytes each (allowlisted
/// paths plus a SHA-256 and small scalars), so the member count bounds the
/// manifest size.
fn manifest_byte_cap(limits: &ArchiveLimits) -> u64 {
    (limits.max_members as u64).saturating_mul(512)
}

fn validate_archived_database(path: &Path) -> Result<(), ArchiveError> {
    gla_storage_sqlite::validate_backup_file(path)
        .map_err(|error| ArchiveError::InvalidDatabase(error.to_string()))?;
    let version = gla_storage_sqlite::database_file_schema_version(path)
        .map_err(|error| ArchiveError::InvalidDatabase(error.to_string()))?;
    if version > gla_storage_sqlite::LATEST_SCHEMA_VERSION {
        return Err(ArchiveError::UnsupportedDatabaseVersion {
            found: version,
            supported: gla_storage_sqlite::LATEST_SCHEMA_VERSION,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn structurally_unsafe_paths_are_rejected() {
        let cases: &[&[u8]] = &[
            b"../escape",
            b"/tmp/escape",
            b"media\\asset.png",
            b"a//b",
            b"./x",
            b"x/.",
            b"x/../y",
            b"",
            b"/",
            b"trailing/",
            b"drive:C/x",
        ];
        for raw in cases {
            assert!(
                matches!(validated_member_path(raw), Err(ArchiveError::UnsafePath)),
                "{raw:?} must be unsafe"
            );
        }
        assert_eq!(
            validated_member_path(b"media/sha256/abcd.png").unwrap(),
            "media/sha256/abcd.png"
        );
        assert!(validated_member_path(&[0xff, 0xfe]).is_err());
    }

    #[test]
    fn collision_fold_detects_unicode_and_case_collisions() {
        let precomposed = "config/caf\u{e9}.json";
        let decomposed = "config/cafe\u{301}.json";
        assert_eq!(collision_fold(precomposed), collision_fold(decomposed));
        assert_eq!(collision_fold("media/A.png"), collision_fold("media/a.png"));
        assert_ne!(collision_fold("media/A.png"), collision_fold("media/b.png"));
    }

    #[test]
    fn allowlist_maps_only_the_documented_layout_to_kinds() {
        assert_eq!(
            member_kind_for_path(DATABASE_MEMBER_NAME),
            Some(ArchiveMemberKind::Database)
        );
        assert_eq!(
            member_kind_for_path(CONFIG_MEMBER_NAME),
            Some(ArchiveMemberKind::Config)
        );
        let media = format!("{MEDIA_MEMBER_PREFIX}{}.png", "a".repeat(64));
        assert_eq!(member_kind_for_path(&media), Some(ArchiveMemberKind::Media));
        assert_eq!(member_kind_for_path("media/sha256/short.png"), None);
        assert_eq!(
            member_kind_for_path(
                "media/sha256/AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA.png"
            ),
            None,
            "uppercase hashes are not canonical content-addressed names"
        );
        assert_eq!(
            member_kind_for_path(
                "personal-dictionaries/123e4567-e89b-42d3-a456-426614174000/term_bank_1.json"
            ),
            Some(ArchiveMemberKind::PersonalDictionary)
        );
        assert_eq!(
            member_kind_for_path("personal-dictionaries/not-a-uuid/term_bank_1.json"),
            None
        );
        assert_eq!(
            member_kind_for_path(
                "personal-dictionaries/123e4567-e89b-42d3-a456-426614174000/../escape"
            ),
            None
        );
        assert_eq!(member_kind_for_path("manifest.json"), None);
        assert_eq!(member_kind_for_path("extra.bin"), None);
    }

    #[test]
    fn canonical_manifest_serialization_sorts_members() {
        let member = |path: &str| ArchiveMember {
            path: path.to_owned(),
            kind: ArchiveMemberKind::Media,
            byte_length: 1,
            sha256: "ab".to_owned(),
        };
        let manifest = ArchiveManifest {
            archive_schema_version: ARCHIVE_SCHEMA_VERSION,
            database_schema_version: 5,
            created_at: "2026-07-17T00:00:00.000Z".to_owned(),
            app_version: None,
            included_categories: INCLUDED_CATEGORIES.map(str::to_owned).to_vec(),
            excluded_categories: EXCLUDED_CATEGORIES.map(str::to_owned).to_vec(),
            members: vec![member("media/sha256/b.png"), member("database/gla.sqlite3")],
        };

        let first = manifest.canonical_json().unwrap();
        let second = manifest.canonical_json().unwrap();
        assert_eq!(first, second);
        let text = String::from_utf8(first).unwrap();
        assert!(
            text.find("database/gla.sqlite3").unwrap() < text.find("media/sha256/b.png").unwrap(),
            "members are serialized in sorted path order"
        );

        let parsed: ArchiveManifest = serde_json::from_str(&text).unwrap();
        assert_eq!(parsed.members.len(), 2);

        let with_unknown_field = text.replace(
            "\"archive_schema_version\":1",
            "\"archive_schema_version\":1,\"surprise\":true",
        );
        assert!(
            serde_json::from_str::<ArchiveManifest>(&with_unknown_field).is_err(),
            "unknown manifest fields are rejected"
        );
    }
}
