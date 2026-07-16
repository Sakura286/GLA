use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs::File;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use thiserror::Error;

use crate::ImportLimits;
use crate::chinese::{ChineseNormalizationError, SimplifiedChineseConverter};
use crate::normalized::{EntryProvenance, NormalizedDictionary, NormalizedEntry, NormalizedGloss};
use crate::validate_json_limits;

const TITLE: &str = "Chinese Wiktionary (Japanese entries) — JA→ZH";
const REVISION: &str = "zhwiktionary@2026-07-06";
const ATTRIBUTION: &str = "Chinese Wiktionary contributors (CC BY-SA 4.0); extracted by wiktextract/kaikki.org; modified by GLA";

const ALLOWED_TOP_LEVEL: &[&str] = &[
    "word",
    "lang_code",
    "lang",
    "pos",
    "pos_title",
    "etymology_texts",
    "etymology_examples",
    "forms",
    "sounds",
    "derived",
    "descendants",
    "categories",
    "senses",
    "coordinate_terms",
    "tags",
    "synonyms",
    "redirects",
    "raw_tags",
    "antonyms",
    "hyponyms",
    "hypernyms",
    "related",
    "abbreviations",
    "anagrams",
    "wikipedia",
    "head_templates",
    "etymology_number",
    "compounds",
    "hyphenations",
    "meronyms",
    "notes",
    "translations",
];
const ALLOWED_SENSE: &[&str] = &[
    "glosses",
    "raw_glosses",
    "tags",
    "raw_tags",
    "form_of",
    "alt_of",
    "id",
    "categories",
    "examples",
    "topics",
    "links",
    "synonyms",
    "antonyms",
    "coordinate_terms",
    "derived",
    "related",
    "translations",
    "wikipedia",
    "attestations",
    "ruby",
];
const ALLOWED_FORM: &[&str] = &[
    "form", "tags", "raw_tags", "ruby", "roman", "source", "hiragana", "sense",
];

#[derive(Debug, Clone, Copy)]
pub struct WiktionaryLimits {
    pub max_source_bytes: u64,
    pub max_line_bytes: u64,
    pub max_json_depth: usize,
    pub max_string_bytes: usize,
    pub max_entries: usize,
    pub max_senses_per_entry: usize,
    pub max_forms_per_entry: usize,
}

impl Default for WiktionaryLimits {
    fn default() -> Self {
        Self {
            max_source_bytes: 256 * 1024 * 1024,
            max_line_bytes: 8 * 1024 * 1024,
            max_json_depth: 64,
            max_string_bytes: 1024 * 1024,
            max_entries: 500_000,
            max_senses_per_entry: 4_096,
            max_forms_per_entry: 4_096,
        }
    }
}

impl WiktionaryLimits {
    pub const fn for_tests() -> Self {
        Self {
            max_source_bytes: 1024 * 1024,
            max_line_bytes: 4 * 1024,
            max_json_depth: 16,
            max_string_bytes: 2 * 1024,
            max_entries: 1_000,
            max_senses_per_entry: 64,
            max_forms_per_entry: 64,
        }
    }
}

#[derive(Debug, Clone)]
pub struct WiktionarySource {
    path: PathBuf,
    expected_sha256: String,
    expected_language_header: String,
}

impl WiktionarySource {
    pub fn new(
        path: impl AsRef<Path>,
        expected_sha256: impl Into<String>,
        expected_language_header: impl Into<String>,
    ) -> Self {
        Self {
            path: path.as_ref().to_owned(),
            expected_sha256: expected_sha256.into(),
            expected_language_header: expected_language_header.into(),
        }
    }
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum WiktionaryImportError {
    #[error("Wiktionary source is unavailable")]
    SourceUnavailable,
    #[error("Wiktionary source exceeds the configured byte limit")]
    SourceTooLarge,
    #[error("Wiktionary source checksum does not match")]
    ChecksumMismatch,
    #[error("Wiktionary JSONL line {line} exceeds the configured byte limit")]
    LineTooLarge { line: usize },
    #[error("Wiktionary JSONL line {line} is malformed or exceeds structural limits")]
    InvalidJsonLine { line: usize },
    #[error("Wiktionary JSONL line {line} has an unexpected language header")]
    UnexpectedLanguageHeader { line: usize },
    #[error("Wiktionary entry on line {line} does not match the supported schema")]
    InvalidEntry { line: usize },
    #[error("Wiktionary import exceeds the configured entry limit")]
    TooManyEntries,
    #[error("Chinese normalization failed")]
    ChineseNormalization,
    #[error("Wiktionary import was cancelled")]
    Cancelled,
}

impl From<ChineseNormalizationError> for WiktionaryImportError {
    fn from(_: ChineseNormalizationError) -> Self {
        Self::ChineseNormalization
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WiktionaryImportReport {
    input_lines: usize,
    accepted_entries: usize,
    duplicate_entries: usize,
    skipped_non_japanese: usize,
    skipped_without_glosses: usize,
    unknown_top_level_fields: usize,
    unknown_sense_fields: usize,
    unknown_form_fields: usize,
}

impl WiktionaryImportReport {
    pub const fn input_lines(&self) -> usize {
        self.input_lines
    }
    pub const fn accepted_entries(&self) -> usize {
        self.accepted_entries
    }
    pub const fn duplicate_entries(&self) -> usize {
        self.duplicate_entries
    }
    pub const fn skipped_non_japanese(&self) -> usize {
        self.skipped_non_japanese
    }
    pub const fn skipped_without_glosses(&self) -> usize {
        self.skipped_without_glosses
    }
    pub const fn unknown_top_level_fields(&self) -> usize {
        self.unknown_top_level_fields
    }
    pub const fn unknown_sense_fields(&self) -> usize {
        self.unknown_sense_fields
    }
    pub const fn unknown_form_fields(&self) -> usize {
        self.unknown_form_fields
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct WiktionaryImport {
    dictionary: NormalizedDictionary,
    report: WiktionaryImportReport,
}

impl WiktionaryImport {
    pub fn dictionary(&self) -> &NormalizedDictionary {
        &self.dictionary
    }
    pub const fn report(&self) -> &WiktionaryImportReport {
        &self.report
    }
}

pub struct WiktionaryImporter {
    limits: WiktionaryLimits,
}

impl WiktionaryImporter {
    pub const fn new(limits: WiktionaryLimits) -> Self {
        Self { limits }
    }

    pub fn inspect(
        &self,
        sources: &[WiktionarySource],
        converter: &SimplifiedChineseConverter,
    ) -> Result<WiktionaryImport, WiktionaryImportError> {
        self.inspect_cancellable(sources, converter, || false)
    }

    pub fn inspect_cancellable(
        &self,
        sources: &[WiktionarySource],
        converter: &SimplifiedChineseConverter,
        mut is_cancelled: impl FnMut() -> bool,
    ) -> Result<WiktionaryImport, WiktionaryImportError> {
        let mut report = WiktionaryImportReport::default();
        let mut entries: BTreeMap<String, NormalizedEntry> = BTreeMap::new();
        for source in sources {
            if is_cancelled() {
                return Err(WiktionaryImportError::Cancelled);
            }
            self.verify_source(source, &mut is_cancelled)?;
            let file =
                File::open(&source.path).map_err(|_| WiktionaryImportError::SourceUnavailable)?;
            let mut reader = BufReader::new(file);
            let mut source_line = 0_usize;
            loop {
                if is_cancelled() {
                    return Err(WiktionaryImportError::Cancelled);
                }
                let mut bytes = Vec::new();
                let count = reader
                    .by_ref()
                    .take(self.limits.max_line_bytes + 1)
                    .read_until(b'\n', &mut bytes)
                    .map_err(|_| WiktionaryImportError::SourceUnavailable)?;
                if count == 0 {
                    break;
                }
                source_line += 1;
                report.input_lines += 1;
                if u64::try_from(count).unwrap_or(u64::MAX) > self.limits.max_line_bytes {
                    return Err(WiktionaryImportError::LineTooLarge { line: source_line });
                }
                let value: Value = serde_json::from_slice(&bytes)
                    .map_err(|_| WiktionaryImportError::InvalidJsonLine { line: source_line })?;
                validate_json_limits(
                    &value,
                    1,
                    ImportLimits {
                        max_json_depth: self.limits.max_json_depth,
                        max_string_bytes: self.limits.max_string_bytes,
                        ..ImportLimits::default()
                    },
                )
                .map_err(|_| WiktionaryImportError::InvalidJsonLine { line: source_line })?;
                let Some(mut entry) =
                    self.parse_entry(value, source, source_line, converter, &mut report)?
                else {
                    continue;
                };
                let key = dedup_key(&entry)?;
                if let Some(existing) = entries.get_mut(&key) {
                    report.duplicate_entries += 1;
                    existing.lookup_keys.append(&mut entry.lookup_keys);
                    existing.lookup_keys.sort();
                    existing.lookup_keys.dedup();
                    existing.provenance.append(&mut entry.provenance);
                    existing.provenance.sort_by(|left, right| {
                        left.source()
                            .cmp(right.source())
                            .then_with(|| left.line().cmp(&right.line()))
                    });
                } else {
                    if entries.len() >= self.limits.max_entries {
                        return Err(WiktionaryImportError::TooManyEntries);
                    }
                    entries.insert(key, entry);
                }
            }
        }
        let mut entries: Vec<_> = entries.into_values().collect();
        entries.sort_by(|left, right| {
            left.term
                .cmp(&right.term)
                .then_with(|| left.part_of_speech.cmp(&right.part_of_speech))
                .then_with(|| left.reading.cmp(&right.reading))
                .then_with(|| {
                    left.glosses
                        .iter()
                        .map(NormalizedGloss::original)
                        .cmp(right.glosses.iter().map(NormalizedGloss::original))
                })
        });
        report.accepted_entries = entries.len();
        Ok(WiktionaryImport {
            dictionary: NormalizedDictionary {
                title: TITLE.to_owned(),
                revision: REVISION.to_owned(),
                source_language: "ja".to_owned(),
                target_language: "zh".to_owned(),
                attribution: ATTRIBUTION.to_owned(),
                entries,
            },
            report,
        })
    }

    fn verify_source(
        &self,
        source: &WiktionarySource,
        is_cancelled: &mut impl FnMut() -> bool,
    ) -> Result<(), WiktionaryImportError> {
        let metadata = source
            .path
            .metadata()
            .map_err(|_| WiktionaryImportError::SourceUnavailable)?;
        if !metadata.is_file() {
            return Err(WiktionaryImportError::SourceUnavailable);
        }
        if metadata.len() > self.limits.max_source_bytes {
            return Err(WiktionaryImportError::SourceTooLarge);
        }
        if source.expected_sha256.len() != 64
            || !source
                .expected_sha256
                .bytes()
                .all(|byte| byte.is_ascii_hexdigit())
        {
            return Err(WiktionaryImportError::ChecksumMismatch);
        }
        let mut file =
            File::open(&source.path).map_err(|_| WiktionaryImportError::SourceUnavailable)?;
        let mut digest = Sha256::new();
        let mut buffer = [0_u8; 64 * 1024];
        loop {
            if is_cancelled() {
                return Err(WiktionaryImportError::Cancelled);
            }
            let count = file
                .read(&mut buffer)
                .map_err(|_| WiktionaryImportError::SourceUnavailable)?;
            if count == 0 {
                break;
            }
            digest.update(&buffer[..count]);
        }
        let actual =
            digest
                .finalize()
                .iter()
                .fold(String::with_capacity(64), |mut output, byte| {
                    write!(output, "{byte:02x}").expect("writing to String cannot fail");
                    output
                });
        if actual.eq_ignore_ascii_case(&source.expected_sha256) {
            Ok(())
        } else {
            Err(WiktionaryImportError::ChecksumMismatch)
        }
    }

    fn parse_entry(
        &self,
        value: Value,
        source: &WiktionarySource,
        line: usize,
        converter: &SimplifiedChineseConverter,
        report: &mut WiktionaryImportReport,
    ) -> Result<Option<NormalizedEntry>, WiktionaryImportError> {
        let object = value
            .as_object()
            .ok_or(WiktionaryImportError::InvalidEntry { line })?;
        report.unknown_top_level_fields += unknown_count(object, ALLOWED_TOP_LEVEL);
        let lang_code = required_string(object, "lang_code", line)?;
        if lang_code != "ja" {
            report.skipped_non_japanese += 1;
            return Ok(None);
        }
        if required_string(object, "lang", line)? != source.expected_language_header {
            return Err(WiktionaryImportError::UnexpectedLanguageHeader { line });
        }
        let term = required_string(object, "word", line)?.to_owned();
        let part_of_speech = object
            .get("pos")
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty())
            .map(str::to_owned);
        let raw_senses = object
            .get("senses")
            .and_then(Value::as_array)
            .ok_or(WiktionaryImportError::InvalidEntry { line })?;
        if raw_senses.len() > self.limits.max_senses_per_entry {
            return Err(WiktionaryImportError::InvalidEntry { line });
        }
        let mut glosses = Vec::new();
        let mut sense_ids = Vec::new();
        for sense in raw_senses {
            let sense = sense
                .as_object()
                .ok_or(WiktionaryImportError::InvalidEntry { line })?;
            report.unknown_sense_fields += unknown_count(sense, ALLOWED_SENSE);
            if let Some(id) = sense
                .get("id")
                .and_then(Value::as_str)
                .filter(|value| !value.is_empty())
            {
                sense_ids.push(id.to_owned());
            }
            let Some(raw_glosses) = sense.get("glosses") else {
                continue;
            };
            let raw_glosses = raw_glosses
                .as_array()
                .ok_or(WiktionaryImportError::InvalidEntry { line })?;
            for original in raw_glosses {
                let original = original
                    .as_str()
                    .filter(|value| !value.is_empty())
                    .ok_or(WiktionaryImportError::InvalidEntry { line })?;
                if !glosses
                    .iter()
                    .any(|gloss: &NormalizedGloss| gloss.original() == original)
                {
                    glosses.push(NormalizedGloss::new(
                        original.to_owned(),
                        converter.convert(original)?,
                    ));
                }
            }
        }
        if glosses.is_empty() {
            report.skipped_without_glosses += 1;
            return Ok(None);
        }
        let mut lookup_keys = BTreeSet::from([term.clone()]);
        if let Some(forms) = object.get("forms") {
            let forms = forms
                .as_array()
                .ok_or(WiktionaryImportError::InvalidEntry { line })?;
            if forms.len() > self.limits.max_forms_per_entry {
                return Err(WiktionaryImportError::InvalidEntry { line });
            }
            for form in forms {
                let form = form
                    .as_object()
                    .ok_or(WiktionaryImportError::InvalidEntry { line })?;
                report.unknown_form_fields += unknown_count(form, ALLOWED_FORM);
                if let Some(value) = form
                    .get("form")
                    .and_then(Value::as_str)
                    .filter(|value| !value.is_empty())
                {
                    lookup_keys.insert(value.to_owned());
                }
            }
        }
        sense_ids.sort();
        sense_ids.dedup();
        Ok(Some(NormalizedEntry {
            term: term.clone(),
            reading: None,
            part_of_speech,
            score: 0.0,
            sequence: 0,
            glosses,
            lookup_keys: lookup_keys.into_iter().collect(),
            attribution_url: format!("https://zh.wiktionary.org/wiki/{}", percent_encode(&term)),
            provenance: vec![EntryProvenance::new(
                source.expected_language_header.clone(),
                line,
                sense_ids,
            )],
        }))
    }
}

fn required_string<'a>(
    object: &'a Map<String, Value>,
    key: &str,
    line: usize,
) -> Result<&'a str, WiktionaryImportError> {
    object
        .get(key)
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
        .ok_or(WiktionaryImportError::InvalidEntry { line })
}

fn unknown_count(object: &Map<String, Value>, allowed: &[&str]) -> usize {
    object
        .keys()
        .filter(|key| !allowed.contains(&key.as_str()))
        .count()
}

fn dedup_key(entry: &NormalizedEntry) -> Result<String, WiktionaryImportError> {
    serde_json::to_string(&serde_json::json!([
        entry.term,
        entry.part_of_speech,
        entry
            .glosses
            .iter()
            .map(NormalizedGloss::original)
            .collect::<Vec<_>>(),
    ]))
    .map_err(|_| WiktionaryImportError::InvalidEntry { line: 0 })
}

fn percent_encode(value: &str) -> String {
    value
        .as_bytes()
        .iter()
        .fold(String::new(), |mut output, byte| {
            if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
                output.push(char::from(*byte));
            } else {
                write!(output, "%{byte:02X}").expect("writing to String cannot fail");
            }
            output
        })
}
