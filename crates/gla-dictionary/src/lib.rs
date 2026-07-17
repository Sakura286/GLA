use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs::File;
use std::io::{Read, Seek};
use std::path::Path;

use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use thiserror::Error;
use zip::{CompressionMethod, ZipArchive};

mod chinese;
mod download;
mod index;
mod install;
mod normalized;
mod wiktionary;

pub use chinese::{CHINESE_TRANSFORM_ID, ChineseNormalizationError, SimplifiedChineseConverter};
pub use download::{
    DownloadError, DownloadPolicy, DownloadRequest, DownloadResponse, DownloadResult,
    DownloadTransport, ResourceDownloader, UreqDownloadTransport,
};
pub use index::{
    DictionaryIndex, DictionaryIndexBuilder, DictionaryIndexSpec, DictionaryLookupResult,
    DictionarySense, DictionarySet, DictionarySetLookupResult, IndexError, LookupCandidate,
    MatchKind, ResolvedDictionarySense,
};
pub use install::{
    CancellationToken, DictionaryInstallManager, DictionaryLegalMaterial, InstallError,
    InstallOutcome,
};
pub use normalized::{EntryProvenance, NormalizedDictionary, NormalizedEntry, NormalizedGloss};
pub use wiktionary::{
    WiktionaryImport, WiktionaryImportError, WiktionaryImportReport, WiktionaryImporter,
    WiktionaryLimits, WiktionarySource,
};

pub const WIKTIONARY_CC_BY_SA_4_0: &[u8] =
    include_bytes!("../../../resources/licenses/CC-BY-SA-4.0.txt");

#[derive(Debug, Clone, Copy)]
pub struct ImportLimits {
    pub max_source_bytes: u64,
    pub max_members: usize,
    pub max_total_expanded_bytes: u64,
    pub max_member_bytes: u64,
    pub max_json_depth: usize,
    pub max_string_bytes: usize,
    pub max_term_rows: usize,
}

impl Default for ImportLimits {
    fn default() -> Self {
        Self {
            max_source_bytes: 512 * 1024 * 1024,
            max_members: 4_096,
            max_total_expanded_bytes: 2 * 1024 * 1024 * 1024,
            max_member_bytes: 256 * 1024 * 1024,
            max_json_depth: 64,
            max_string_bytes: 1024 * 1024,
            max_term_rows: 5_000_000,
        }
    }
}

impl ImportLimits {
    pub const fn for_tests() -> Self {
        Self {
            max_source_bytes: 1024 * 1024,
            max_members: 32,
            max_total_expanded_bytes: 2 * 1024 * 1024,
            max_member_bytes: 1024 * 1024,
            max_json_depth: 16,
            max_string_bytes: 4 * 1024,
            max_term_rows: 1_000,
        }
    }
}

#[derive(Debug, Error)]
pub enum ImportError {
    #[error("dictionary source is unavailable")]
    SourceUnavailable,
    #[error("dictionary source exceeds the configured byte limit")]
    SourceTooLarge,
    #[error("dictionary source checksum does not match")]
    ChecksumMismatch,
    #[error("dictionary ZIP structure is invalid or truncated")]
    InvalidArchive,
    #[error("dictionary ZIP contains too many members")]
    TooManyMembers,
    #[error("dictionary ZIP contains an unsafe or unsupported member name")]
    UnsafeMemberName,
    #[error("dictionary ZIP contains a duplicate member name")]
    DuplicateMember,
    #[error("dictionary ZIP member must be a normal unencrypted file")]
    UnsupportedMemberType,
    #[error("dictionary ZIP compression method is unsupported")]
    UnsupportedCompression,
    #[error("dictionary ZIP member exceeds the configured byte limit")]
    MemberTooLarge,
    #[error("dictionary ZIP expanded data exceeds the configured byte limit")]
    ExpandedDataTooLarge,
    #[error("dictionary is missing index.json")]
    MissingIndex,
    #[error("dictionary contains more than one index.json")]
    DuplicateIndex,
    #[error("dictionary term bank numbering must start at 1 and be contiguous")]
    InvalidBankSequence,
    #[error("dictionary JSON is malformed or exceeds structural limits")]
    InvalidJson,
    #[error("dictionary format {0} is unsupported; only format 3 is accepted")]
    UnsupportedFormat(i64),
    #[error("dictionary index does not match the supported schema subset")]
    InvalidIndex,
    #[error("dictionary term row does not match the supported schema subset")]
    InvalidTerm,
    #[error("dictionary contains too many term rows")]
    TooManyTerms,
}

#[derive(Debug, Clone, PartialEq)]
pub struct YomitanEntry {
    term: String,
    reading: Option<String>,
    definition_tags: Vec<String>,
    rules: Vec<String>,
    score: f64,
    glosses: Vec<String>,
    sequence: i64,
    term_tags: Vec<String>,
}

impl YomitanEntry {
    pub fn term(&self) -> &str {
        &self.term
    }

    pub fn reading(&self) -> Option<&str> {
        self.reading.as_deref()
    }

    pub fn glosses(&self) -> &[String] {
        &self.glosses
    }

    pub fn definition_tags(&self) -> &[String] {
        &self.definition_tags
    }

    pub fn rules(&self) -> &[String] {
        &self.rules
    }

    pub const fn score(&self) -> f64 {
        self.score
    }

    pub const fn sequence(&self) -> i64 {
        self.sequence
    }

    pub fn term_tags(&self) -> &[String] {
        &self.term_tags
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct YomitanDictionary {
    title: String,
    revision: String,
    source_language: Option<String>,
    target_language: Option<String>,
    attribution: Option<String>,
    entries: Vec<YomitanEntry>,
}

impl YomitanDictionary {
    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn revision(&self) -> &str {
        &self.revision
    }

    pub fn source_language(&self) -> Option<&str> {
        self.source_language.as_deref()
    }

    pub fn target_language(&self) -> Option<&str> {
        self.target_language.as_deref()
    }

    pub fn attribution(&self) -> Option<&str> {
        self.attribution.as_deref()
    }

    pub fn entries(&self) -> &[YomitanEntry] {
        &self.entries
    }
}

pub struct YomitanImporter {
    limits: ImportLimits,
}

impl YomitanImporter {
    pub const fn new(limits: ImportLimits) -> Self {
        Self { limits }
    }

    pub fn inspect(
        &self,
        path: impl AsRef<Path>,
        expected_sha256: &str,
    ) -> Result<YomitanDictionary, ImportError> {
        let path = path.as_ref();
        let metadata = path
            .metadata()
            .map_err(|_| ImportError::SourceUnavailable)?;
        if metadata.len() > self.limits.max_source_bytes {
            return Err(ImportError::SourceTooLarge);
        }
        verify_checksum(path, expected_sha256)?;
        let file = File::open(path).map_err(|_| ImportError::SourceUnavailable)?;
        let mut archive = ZipArchive::new(file).map_err(|_| ImportError::InvalidArchive)?;
        if archive.len() > self.limits.max_members {
            return Err(ImportError::TooManyMembers);
        }
        let members = self.read_members(&mut archive)?;
        self.parse_members(members)
    }

    fn read_members<R: Read + Seek>(
        &self,
        archive: &mut ZipArchive<R>,
    ) -> Result<BTreeMap<String, Vec<u8>>, ImportError> {
        let mut members = BTreeMap::new();
        let mut folded_names = BTreeSet::new();
        let mut declared_total = 0_u64;
        let mut observed_total = 0_u64;
        for index in 0..archive.len() {
            let metadata = archive
                .by_index_raw(index)
                .map_err(|_| ImportError::InvalidArchive)?;
            let raw_name = std::str::from_utf8(metadata.name_raw())
                .map_err(|_| ImportError::UnsafeMemberName)?;
            let folded = raw_name.to_ascii_lowercase();
            if !folded_names.insert(folded) {
                return if raw_name.eq_ignore_ascii_case("index.json") {
                    Err(ImportError::DuplicateIndex)
                } else {
                    Err(ImportError::DuplicateMember)
                };
            }
            let name = validated_member_name(metadata.name_raw())?;
            if !metadata.is_file() || metadata.is_symlink() || metadata.encrypted() {
                return Err(ImportError::UnsupportedMemberType);
            }
            if !matches!(
                metadata.compression(),
                CompressionMethod::Stored | CompressionMethod::Deflated
            ) {
                return Err(ImportError::UnsupportedCompression);
            }
            let declared_size = metadata.size();
            if declared_size > self.limits.max_member_bytes {
                return Err(ImportError::MemberTooLarge);
            }
            declared_total = declared_total
                .checked_add(declared_size)
                .ok_or(ImportError::ExpandedDataTooLarge)?;
            if declared_total > self.limits.max_total_expanded_bytes {
                return Err(ImportError::ExpandedDataTooLarge);
            }
            drop(metadata);

            let mut member = archive
                .by_index(index)
                .map_err(|_| ImportError::InvalidArchive)?;
            let mut bytes = Vec::with_capacity(declared_size.try_into().unwrap_or(0));
            member
                .by_ref()
                .take(self.limits.max_member_bytes + 1)
                .read_to_end(&mut bytes)
                .map_err(|_| ImportError::InvalidArchive)?;
            if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > self.limits.max_member_bytes {
                return Err(ImportError::MemberTooLarge);
            }
            observed_total = observed_total
                .checked_add(u64::try_from(bytes.len()).unwrap_or(u64::MAX))
                .ok_or(ImportError::ExpandedDataTooLarge)?;
            if observed_total > self.limits.max_total_expanded_bytes {
                return Err(ImportError::ExpandedDataTooLarge);
            }
            if members.insert(name, bytes).is_some() {
                return Err(ImportError::DuplicateMember);
            }
        }
        Ok(members)
    }

    fn parse_members(
        &self,
        mut members: BTreeMap<String, Vec<u8>>,
    ) -> Result<YomitanDictionary, ImportError> {
        let index_bytes = members
            .remove("index.json")
            .ok_or(ImportError::MissingIndex)?;
        let index = parse_json(&index_bytes, self.limits)?;
        let metadata = parse_index(index)?;

        let mut banks = Vec::new();
        for (name, bytes) in members {
            let number = bank_number(&name).ok_or(ImportError::UnsafeMemberName)?;
            banks.push((number, bytes));
        }
        banks.sort_by_key(|(number, _)| *number);
        if banks.is_empty()
            || banks
                .iter()
                .enumerate()
                .any(|(index, (number, _))| *number != index + 1)
        {
            return Err(ImportError::InvalidBankSequence);
        }

        let mut entries = Vec::new();
        let mut exact_rows = BTreeSet::new();
        for (_, bytes) in banks {
            let value = parse_json(&bytes, self.limits)?;
            let rows = value.as_array().ok_or(ImportError::InvalidTerm)?;
            for row in rows {
                if entries.len() >= self.limits.max_term_rows {
                    return Err(ImportError::TooManyTerms);
                }
                let key = serde_json::to_string(row).map_err(|_| ImportError::InvalidJson)?;
                if exact_rows.insert(key) {
                    entries.push(parse_term(row)?);
                }
            }
        }
        Ok(YomitanDictionary {
            title: metadata.title,
            revision: metadata.revision,
            source_language: metadata.source_language,
            target_language: metadata.target_language,
            attribution: metadata.attribution,
            entries,
        })
    }
}

struct IndexMetadata {
    title: String,
    revision: String,
    source_language: Option<String>,
    target_language: Option<String>,
    attribution: Option<String>,
}

fn parse_index(value: Value) -> Result<IndexMetadata, ImportError> {
    let object = value.as_object().ok_or(ImportError::InvalidIndex)?;
    const ALLOWED: &[&str] = &[
        "title",
        "revision",
        "format",
        "version",
        "author",
        "url",
        "description",
        "attribution",
        "sourceLanguage",
        "targetLanguage",
    ];
    if object.keys().any(|key| !ALLOWED.contains(&key.as_str())) {
        return Err(ImportError::InvalidIndex);
    }
    let title = required_nonempty_string(object, "title")?;
    let revision = required_nonempty_string(object, "revision")?;
    let format = object.get("format").map(integer).transpose()?;
    let version = object.get("version").map(integer).transpose()?;
    let selected = format.or(version).ok_or(ImportError::InvalidIndex)?;
    if selected != 3
        || format
            .zip(version)
            .is_some_and(|(left, right)| left != right)
    {
        return Err(ImportError::UnsupportedFormat(selected));
    }
    for key in ["author", "url", "description", "attribution"] {
        if object.get(key).is_some_and(|value| !value.is_string()) {
            return Err(ImportError::InvalidIndex);
        }
    }
    let source_language = optional_language(object, "sourceLanguage")?;
    let target_language = optional_language(object, "targetLanguage")?;
    Ok(IndexMetadata {
        title,
        revision,
        source_language,
        target_language,
        attribution: optional_string(object, "attribution")?,
    })
}

fn parse_term(value: &Value) -> Result<YomitanEntry, ImportError> {
    let row = value
        .as_array()
        .filter(|row| row.len() == 8)
        .ok_or(ImportError::InvalidTerm)?;
    let term = row[0]
        .as_str()
        .filter(|value| !value.is_empty())
        .ok_or(ImportError::InvalidTerm)?
        .to_owned();
    let reading = row[1].as_str().ok_or(ImportError::InvalidTerm)?;
    let reading = (!reading.is_empty()).then(|| reading.to_owned());
    let definition_tags = nullable_tags(&row[2])?;
    let rules = tags(&row[3])?;
    let score = row[4]
        .as_f64()
        .filter(|value| value.is_finite())
        .ok_or(ImportError::InvalidTerm)?;
    let raw_glosses = row[5]
        .as_array()
        .filter(|items| !items.is_empty())
        .ok_or(ImportError::InvalidTerm)?;
    let mut glosses = Vec::with_capacity(raw_glosses.len());
    for gloss in raw_glosses {
        if let Some(text) = gloss.as_str() {
            glosses.push(text.to_owned());
            continue;
        }
        let object = gloss.as_object().ok_or(ImportError::InvalidTerm)?;
        if object.len() != 2 || object.get("type").and_then(Value::as_str) != Some("text") {
            return Err(ImportError::InvalidTerm);
        }
        glosses.push(
            object
                .get("text")
                .and_then(Value::as_str)
                .ok_or(ImportError::InvalidTerm)?
                .to_owned(),
        );
    }
    let sequence = row[6].as_i64().ok_or(ImportError::InvalidTerm)?;
    let term_tags = tags(&row[7])?;
    Ok(YomitanEntry {
        term,
        reading,
        definition_tags,
        rules,
        score,
        glosses,
        sequence,
        term_tags,
    })
}

fn parse_json(bytes: &[u8], limits: ImportLimits) -> Result<Value, ImportError> {
    let value: Value = serde_json::from_slice(bytes).map_err(|_| ImportError::InvalidJson)?;
    validate_json_limits(&value, 1, limits)?;
    Ok(value)
}

pub(crate) fn validate_json_limits(
    value: &Value,
    depth: usize,
    limits: ImportLimits,
) -> Result<(), ImportError> {
    if depth > limits.max_json_depth {
        return Err(ImportError::InvalidJson);
    }
    match value {
        Value::String(value) => {
            if value.len() > limits.max_string_bytes {
                return Err(ImportError::InvalidJson);
            }
        }
        Value::Array(values) => {
            for value in values {
                validate_json_limits(value, depth + 1, limits)?;
            }
        }
        Value::Object(values) => {
            for (key, value) in values {
                if key.len() > limits.max_string_bytes {
                    return Err(ImportError::InvalidJson);
                }
                validate_json_limits(value, depth + 1, limits)?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn validated_member_name(raw: &[u8]) -> Result<String, ImportError> {
    if raw.is_empty()
        || !raw.is_ascii()
        || raw.contains(&0)
        || raw.contains(&b'\\')
        || raw.contains(&b'/')
        || raw.contains(&b':')
    {
        return Err(ImportError::UnsafeMemberName);
    }
    let name = std::str::from_utf8(raw).map_err(|_| ImportError::UnsafeMemberName)?;
    if name != "index.json" && bank_number(name).is_none() {
        return Err(ImportError::UnsafeMemberName);
    }
    Ok(name.to_owned())
}

fn bank_number(name: &str) -> Option<usize> {
    name.strip_prefix("term_bank_")?
        .strip_suffix(".json")?
        .parse::<usize>()
        .ok()
        .filter(|number| *number > 0)
}

fn required_nonempty_string(
    object: &Map<String, Value>,
    key: &'static str,
) -> Result<String, ImportError> {
    object
        .get(key)
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
        .ok_or(ImportError::InvalidIndex)
}

fn optional_string(
    object: &Map<String, Value>,
    key: &'static str,
) -> Result<Option<String>, ImportError> {
    object
        .get(key)
        .map(|value| {
            value
                .as_str()
                .map(str::to_owned)
                .ok_or(ImportError::InvalidIndex)
        })
        .transpose()
}

fn optional_language(
    object: &Map<String, Value>,
    key: &'static str,
) -> Result<Option<String>, ImportError> {
    let value = optional_string(object, key)?;
    if value.as_deref().is_some_and(|language| {
        !(2..=3).contains(&language.len())
            || !language.bytes().all(|byte| byte.is_ascii_lowercase())
    }) {
        return Err(ImportError::InvalidIndex);
    }
    Ok(value)
}

fn integer(value: &Value) -> Result<i64, ImportError> {
    value.as_i64().ok_or(ImportError::InvalidIndex)
}

fn nullable_tags(value: &Value) -> Result<Vec<String>, ImportError> {
    if value.is_null() {
        Ok(Vec::new())
    } else {
        tags(value)
    }
}

fn tags(value: &Value) -> Result<Vec<String>, ImportError> {
    value
        .as_str()
        .map(|value| value.split_whitespace().map(str::to_owned).collect())
        .ok_or(ImportError::InvalidTerm)
}

fn verify_checksum(path: &Path, expected: &str) -> Result<(), ImportError> {
    if expected.len() != 64 || !expected.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(ImportError::ChecksumMismatch);
    }
    let mut file = File::open(path).map_err(|_| ImportError::SourceUnavailable)?;
    let mut digest = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let count = file
            .read(&mut buffer)
            .map_err(|_| ImportError::SourceUnavailable)?;
        if count == 0 {
            break;
        }
        digest.update(&buffer[..count]);
    }
    let actual = digest
        .finalize()
        .iter()
        .fold(String::with_capacity(64), |mut output, byte| {
            write!(output, "{byte:02x}").expect("writing to String cannot fail");
            output
        });
    if actual.eq_ignore_ascii_case(expected) {
        Ok(())
    } else {
        Err(ImportError::ChecksumMismatch)
    }
}
