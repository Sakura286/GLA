use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs::File;
use std::io::Read;
use std::path::Path;

use lzma_rust2::XzReader;
use sha2::{Digest, Sha256};
use tar::Archive;
use thiserror::Error;

const ROOT: &str = "ipadic-mecab-2_7_0";
const COPYING: &str = "ipadic-mecab-2_7_0/COPYING";
const NOTICE: &str = "ipadic-mecab-2_7_0/NOTICE";
const DICTIONARY: &str = "ipadic-mecab-2_7_0/system.dic.zst";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnalyzerArchiveLimits {
    pub max_archive_bytes: u64,
    pub max_members: usize,
    pub max_member_bytes: u64,
    pub max_expanded_bytes: u64,
}

impl Default for AnalyzerArchiveLimits {
    fn default() -> Self {
        Self {
            max_archive_bytes: 16 * 1024 * 1024,
            max_members: 8,
            max_member_bytes: 16 * 1024 * 1024,
            max_expanded_bytes: 24 * 1024 * 1024,
        }
    }
}

impl AnalyzerArchiveLimits {
    pub const fn for_tests() -> Self {
        Self {
            max_archive_bytes: 1024 * 1024,
            max_members: 8,
            max_member_bytes: 1024 * 1024,
            max_expanded_bytes: 2 * 1024 * 1024,
        }
    }
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum AnalyzerArchiveError {
    #[error("analyzer archive is unavailable")]
    SourceUnavailable,
    #[error("analyzer archive exceeds the compressed-size limit")]
    ArchiveTooLarge,
    #[error("analyzer archive checksum does not match")]
    ChecksumMismatch,
    #[error("analyzer archive structure is unsafe or unsupported")]
    UnsafeArchive,
    #[error("analyzer archive exceeds an expanded-data limit")]
    ExpandedTooLarge,
    #[error("analyzer archive is missing a required dictionary or legal file")]
    MissingRequiredFile,
    #[error("analyzer dictionary checksum does not match")]
    DictionaryChecksumMismatch,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnalyzerArchiveResource {
    dictionary: Vec<u8>,
    copying: Vec<u8>,
    notice: Vec<u8>,
}

impl AnalyzerArchiveResource {
    pub fn dictionary(&self) -> &[u8] {
        &self.dictionary
    }

    pub fn copying(&self) -> &[u8] {
        &self.copying
    }

    pub fn notice(&self) -> &[u8] {
        &self.notice
    }
}

pub struct AnalyzerArchiveImporter {
    limits: AnalyzerArchiveLimits,
}

impl AnalyzerArchiveImporter {
    pub const fn new(limits: AnalyzerArchiveLimits) -> Self {
        Self { limits }
    }

    pub fn inspect(
        &self,
        path: impl AsRef<Path>,
        expected_archive_sha256: &str,
        expected_dictionary_sha256: &str,
    ) -> Result<AnalyzerArchiveResource, AnalyzerArchiveError> {
        let path = path.as_ref();
        let metadata = path
            .metadata()
            .map_err(|_| AnalyzerArchiveError::SourceUnavailable)?;
        if !metadata.is_file() {
            return Err(AnalyzerArchiveError::SourceUnavailable);
        }
        if metadata.len() > self.limits.max_archive_bytes {
            return Err(AnalyzerArchiveError::ArchiveTooLarge);
        }
        if file_checksum(path)? != normalized_checksum(expected_archive_sha256)? {
            return Err(AnalyzerArchiveError::ChecksumMismatch);
        }

        let file = File::open(path).map_err(|_| AnalyzerArchiveError::SourceUnavailable)?;
        let decoder = XzReader::new(file, false);
        let mut archive = Archive::new(decoder);
        let mut members = BTreeMap::new();
        let mut member_count = 0_usize;
        let mut expanded = 0_u64;
        for entry in archive
            .entries()
            .map_err(|_| AnalyzerArchiveError::UnsafeArchive)?
        {
            let mut entry = entry.map_err(|_| AnalyzerArchiveError::UnsafeArchive)?;
            member_count += 1;
            if member_count > self.limits.max_members {
                return Err(AnalyzerArchiveError::UnsafeArchive);
            }
            let path = entry
                .path()
                .map_err(|_| AnalyzerArchiveError::UnsafeArchive)?;
            let path = path
                .to_str()
                .ok_or(AnalyzerArchiveError::UnsafeArchive)?
                .to_owned();
            let entry_type = entry.header().entry_type();
            if matches!(path.as_str(), ROOT | "ipadic-mecab-2_7_0/") && entry_type.is_dir() {
                continue;
            }
            if !matches!(path.as_str(), COPYING | NOTICE | DICTIONARY) || !entry_type.is_file() {
                return Err(AnalyzerArchiveError::UnsafeArchive);
            }
            let declared = entry.size();
            if declared > self.limits.max_member_bytes {
                return Err(AnalyzerArchiveError::ExpandedTooLarge);
            }
            expanded = expanded
                .checked_add(declared)
                .ok_or(AnalyzerArchiveError::ExpandedTooLarge)?;
            if expanded > self.limits.max_expanded_bytes {
                return Err(AnalyzerArchiveError::ExpandedTooLarge);
            }
            let mut bytes = Vec::with_capacity(declared.try_into().unwrap_or(0));
            entry
                .by_ref()
                .take(self.limits.max_member_bytes + 1)
                .read_to_end(&mut bytes)
                .map_err(|_| AnalyzerArchiveError::UnsafeArchive)?;
            if u64::try_from(bytes.len()).unwrap_or(u64::MAX) != declared {
                return Err(AnalyzerArchiveError::UnsafeArchive);
            }
            if members.insert(path, bytes).is_some() {
                return Err(AnalyzerArchiveError::UnsafeArchive);
            }
        }
        let dictionary = members
            .remove(DICTIONARY)
            .ok_or(AnalyzerArchiveError::MissingRequiredFile)?;
        let copying = members
            .remove(COPYING)
            .ok_or(AnalyzerArchiveError::MissingRequiredFile)?;
        let notice = members
            .remove(NOTICE)
            .ok_or(AnalyzerArchiveError::MissingRequiredFile)?;
        if members.is_empty()
            && encode_digest(Sha256::digest(&dictionary))
                == normalized_checksum(expected_dictionary_sha256)?
        {
            Ok(AnalyzerArchiveResource {
                dictionary,
                copying,
                notice,
            })
        } else {
            Err(AnalyzerArchiveError::DictionaryChecksumMismatch)
        }
    }
}

fn normalized_checksum(value: &str) -> Result<&str, AnalyzerArchiveError> {
    if value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        Ok(value)
    } else {
        Err(AnalyzerArchiveError::ChecksumMismatch)
    }
}

fn file_checksum(path: &Path) -> Result<String, AnalyzerArchiveError> {
    let mut file = File::open(path).map_err(|_| AnalyzerArchiveError::SourceUnavailable)?;
    let mut digest = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let count = file
            .read(&mut buffer)
            .map_err(|_| AnalyzerArchiveError::SourceUnavailable)?;
        if count == 0 {
            break;
        }
        digest.update(&buffer[..count]);
    }
    Ok(encode_digest(digest.finalize()))
}

fn encode_digest(bytes: impl AsRef<[u8]>) -> String {
    bytes
        .as_ref()
        .iter()
        .fold(String::with_capacity(64), |mut output, byte| {
            write!(output, "{byte:02x}").expect("writing to String cannot fail");
            output
        })
}
