use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
use sha2::{Digest, Sha256};
use thiserror::Error;

use crate::{NormalizedDictionary, NormalizedEntry, YomitanDictionary, YomitanEntry};

const INDEX_SCHEMA_VERSION: &str = "2";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DictionaryIndexSpec {
    dictionary_id: String,
    version: String,
    source_checksum: String,
    transform_config_hash: String,
}

impl DictionaryIndexSpec {
    pub fn new(
        dictionary_id: String,
        version: String,
        source_checksum: String,
        transform_config_hash: String,
    ) -> Result<Self, IndexError> {
        if !is_safe_component(&dictionary_id)
            || !is_safe_component(&version)
            || transform_config_hash.is_empty()
        {
            return Err(IndexError::InvalidSpec);
        }
        if source_checksum.len() != 64
            || !source_checksum
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        {
            return Err(IndexError::InvalidSpec);
        }
        Ok(Self {
            dictionary_id,
            version,
            source_checksum,
            transform_config_hash,
        })
    }

    pub fn dictionary_id(&self) -> &str {
        &self.dictionary_id
    }

    pub fn version(&self) -> &str {
        &self.version
    }
}

pub(crate) fn is_safe_component(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value != "."
        && value != ".."
        && !value.contains("..")
        && value.bytes().all(|byte| {
            byte.is_ascii_lowercase()
                || byte.is_ascii_digit()
                || matches!(byte, b'-' | b'_' | b'.' | b'@' | b'+')
        })
}

#[derive(Debug, Error)]
pub enum IndexError {
    #[error("dictionary index specification is invalid")]
    InvalidSpec,
    #[error("dictionary index already exists")]
    AlreadyExists,
    #[error("dictionary index cannot be built")]
    BuildFailed,
    #[error("dictionary index is missing or corrupt; reinstall this dictionary version")]
    ReinstallRequired,
    #[error("dictionary lookup failed")]
    LookupFailed,
    #[error("dictionary lookup candidate must not be empty")]
    EmptyCandidate,
    #[error("dictionary set contains a duplicate or mismatched dictionary id")]
    DuplicateDictionary,
    #[error("dictionary index build was cancelled")]
    Cancelled,
}

pub struct DictionaryIndexBuilder;

impl DictionaryIndexBuilder {
    pub fn build(
        path: impl AsRef<Path>,
        spec: &DictionaryIndexSpec,
        dictionary: &YomitanDictionary,
    ) -> Result<(), IndexError> {
        build_index_file(path.as_ref(), |connection| {
            build_database(connection, spec, dictionary)
        })
    }

    pub fn build_normalized(
        path: impl AsRef<Path>,
        spec: &DictionaryIndexSpec,
        dictionary: &NormalizedDictionary,
    ) -> Result<(), IndexError> {
        build_index_file(path.as_ref(), |connection| {
            build_normalized_database(connection, spec, dictionary, &mut || false)
        })
    }

    pub fn build_normalized_cancellable(
        path: impl AsRef<Path>,
        spec: &DictionaryIndexSpec,
        dictionary: &NormalizedDictionary,
        mut is_cancelled: impl FnMut() -> bool,
    ) -> Result<(), IndexError> {
        build_index_file(path.as_ref(), |connection| {
            build_normalized_database(connection, spec, dictionary, &mut is_cancelled)
        })
    }
}

fn build_index_file(
    path: &Path,
    build: impl FnOnce(&mut Connection) -> Result<(), IndexError>,
) -> Result<(), IndexError> {
    if path.exists() {
        return Err(IndexError::AlreadyExists);
    }
    let mut connection = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_WRITE
            | OpenFlags::SQLITE_OPEN_CREATE
            | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|_| IndexError::BuildFailed)?;
    let result = (|| {
        build(&mut connection)?;
        let integrity: String = connection
            .query_row("PRAGMA integrity_check", [], |row| row.get(0))
            .map_err(|_| IndexError::BuildFailed)?;
        if integrity != "ok" {
            return Err(IndexError::BuildFailed);
        }
        connection
            .execute_batch("PRAGMA optimize;")
            .map_err(|_| IndexError::BuildFailed)
    })();
    drop(connection);
    let result = result.and_then(|()| {
        let mut permissions = fs::metadata(path)
            .map_err(|_| IndexError::BuildFailed)?
            .permissions();
        permissions.set_mode(0o400);
        fs::set_permissions(path, permissions).map_err(|_| IndexError::BuildFailed)
    });
    if result.is_err() {
        let _ = fs::remove_file(path);
    }
    result
}

fn build_database(
    connection: &mut Connection,
    spec: &DictionaryIndexSpec,
    dictionary: &YomitanDictionary,
) -> Result<(), IndexError> {
    connection
        .execute_batch(
            "PRAGMA page_size=4096;
             PRAGMA journal_mode=DELETE;
             PRAGMA synchronous=FULL;
             CREATE TABLE metadata(key TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID;
             CREATE TABLE entries(
                 entry_key TEXT PRIMARY KEY,
                 term TEXT NOT NULL CHECK(term <> ''),
                 reading TEXT,
                 part_of_speech TEXT,
                 score REAL NOT NULL,
                 sequence INTEGER NOT NULL,
                 source_order INTEGER NOT NULL UNIQUE,
                 attribution_url TEXT,
                 provenance_json TEXT NOT NULL DEFAULT '[]'
             ) WITHOUT ROWID;
             CREATE TABLE senses(
                 entry_key TEXT NOT NULL REFERENCES entries(entry_key) ON DELETE CASCADE,
                 ordinal INTEGER NOT NULL CHECK(ordinal >= 0),
                 original_gloss TEXT NOT NULL,
                 display_gloss TEXT NOT NULL,
                 PRIMARY KEY(entry_key, ordinal)
             ) WITHOUT ROWID;
             CREATE TABLE lookup_keys(
                 lookup_key TEXT NOT NULL,
                 entry_key TEXT NOT NULL REFERENCES entries(entry_key) ON DELETE CASCADE,
                 PRIMARY KEY(lookup_key, entry_key)
             ) WITHOUT ROWID;",
        )
        .map_err(|_| IndexError::BuildFailed)?;
    let transaction = connection
        .transaction()
        .map_err(|_| IndexError::BuildFailed)?;
    let metadata = [
        ("schema_version", INDEX_SCHEMA_VERSION),
        ("dictionary_id", spec.dictionary_id.as_str()),
        ("version", spec.version.as_str()),
        ("source_checksum", spec.source_checksum.as_str()),
        ("transform_config_hash", spec.transform_config_hash.as_str()),
        ("title", dictionary.title()),
        ("revision", dictionary.revision()),
        (
            "source_language",
            dictionary.source_language().unwrap_or(""),
        ),
        (
            "target_language",
            dictionary.target_language().unwrap_or(""),
        ),
        ("attribution", dictionary.attribution().unwrap_or("")),
    ];
    for (key, value) in metadata {
        transaction
            .execute("INSERT INTO metadata VALUES (?1,?2)", params![key, value])
            .map_err(|_| IndexError::BuildFailed)?;
    }
    for (source_order, entry) in dictionary.entries().iter().enumerate() {
        let entry_key = stable_entry_key(entry)?;
        transaction
            .execute(
                "INSERT INTO entries(entry_key,term,reading,score,sequence,source_order)
                 VALUES (?1,?2,?3,?4,?5,?6)",
                params![
                    entry_key,
                    entry.term(),
                    entry.reading(),
                    entry.score(),
                    entry.sequence(),
                    i64::try_from(source_order).map_err(|_| IndexError::BuildFailed)?,
                ],
            )
            .map_err(|_| IndexError::BuildFailed)?;
        transaction
            .execute(
                "INSERT INTO lookup_keys VALUES (?1,?2)",
                params![entry.term(), entry_key],
            )
            .map_err(|_| IndexError::BuildFailed)?;
        if let Some(reading) = entry.reading().filter(|reading| *reading != entry.term()) {
            transaction
                .execute(
                    "INSERT OR IGNORE INTO lookup_keys VALUES (?1,?2)",
                    params![reading, entry_key],
                )
                .map_err(|_| IndexError::BuildFailed)?;
        }
        for (ordinal, gloss) in entry.glosses().iter().enumerate() {
            transaction
                .execute(
                    "INSERT INTO senses VALUES (?1,?2,?3,?3)",
                    params![
                        entry_key,
                        i64::try_from(ordinal).map_err(|_| IndexError::BuildFailed)?,
                        gloss,
                    ],
                )
                .map_err(|_| IndexError::BuildFailed)?;
        }
    }
    transaction.commit().map_err(|_| IndexError::BuildFailed)
}

fn build_normalized_database(
    connection: &mut Connection,
    spec: &DictionaryIndexSpec,
    dictionary: &NormalizedDictionary,
    is_cancelled: &mut impl FnMut() -> bool,
) -> Result<(), IndexError> {
    connection
        .execute_batch(
            "PRAGMA page_size=4096;
             PRAGMA journal_mode=DELETE;
             PRAGMA synchronous=FULL;
             CREATE TABLE metadata(key TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID;
             CREATE TABLE entries(
                 entry_key TEXT PRIMARY KEY,
                 term TEXT NOT NULL CHECK(term <> ''),
                 reading TEXT,
                 part_of_speech TEXT,
                 score REAL NOT NULL,
                 sequence INTEGER NOT NULL,
                 source_order INTEGER NOT NULL UNIQUE,
                 attribution_url TEXT,
                 provenance_json TEXT NOT NULL
             ) WITHOUT ROWID;
             CREATE TABLE senses(
                 entry_key TEXT NOT NULL REFERENCES entries(entry_key) ON DELETE CASCADE,
                 ordinal INTEGER NOT NULL CHECK(ordinal >= 0),
                 original_gloss TEXT NOT NULL,
                 display_gloss TEXT NOT NULL,
                 PRIMARY KEY(entry_key, ordinal)
             ) WITHOUT ROWID;
             CREATE TABLE lookup_keys(
                 lookup_key TEXT NOT NULL,
                 entry_key TEXT NOT NULL REFERENCES entries(entry_key) ON DELETE CASCADE,
                 PRIMARY KEY(lookup_key, entry_key)
             ) WITHOUT ROWID;",
        )
        .map_err(|_| IndexError::BuildFailed)?;
    let transaction = connection
        .transaction()
        .map_err(|_| IndexError::BuildFailed)?;
    let metadata = [
        ("schema_version", INDEX_SCHEMA_VERSION),
        ("dictionary_id", spec.dictionary_id.as_str()),
        ("version", spec.version.as_str()),
        ("source_checksum", spec.source_checksum.as_str()),
        ("transform_config_hash", spec.transform_config_hash.as_str()),
        ("title", dictionary.title()),
        ("revision", dictionary.revision()),
        ("source_language", dictionary.source_language()),
        ("target_language", dictionary.target_language()),
        ("attribution", dictionary.attribution()),
    ];
    for (key, value) in metadata {
        transaction
            .execute("INSERT INTO metadata VALUES (?1,?2)", params![key, value])
            .map_err(|_| IndexError::BuildFailed)?;
    }
    for (source_order, entry) in dictionary.entries().iter().enumerate() {
        if is_cancelled() {
            return Err(IndexError::Cancelled);
        }
        let entry_key = stable_normalized_entry_key(entry)?;
        let provenance = serde_json::to_string(
            &entry
                .provenance()
                .iter()
                .map(|item| {
                    serde_json::json!({
                        "source": item.source(),
                        "line": item.line(),
                        "sense_ids": item.sense_ids(),
                    })
                })
                .collect::<Vec<_>>(),
        )
        .map_err(|_| IndexError::BuildFailed)?;
        transaction
            .execute(
                "INSERT INTO entries(
                    entry_key,term,reading,part_of_speech,score,sequence,source_order,
                    attribution_url,provenance_json
                 ) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)",
                params![
                    entry_key,
                    entry.term(),
                    entry.reading(),
                    entry.part_of_speech(),
                    entry.score(),
                    entry.sequence(),
                    i64::try_from(source_order).map_err(|_| IndexError::BuildFailed)?,
                    entry.attribution_url(),
                    provenance,
                ],
            )
            .map_err(|_| IndexError::BuildFailed)?;
        for lookup_key in entry.lookup_keys() {
            transaction
                .execute(
                    "INSERT OR IGNORE INTO lookup_keys VALUES (?1,?2)",
                    params![lookup_key, entry_key],
                )
                .map_err(|_| IndexError::BuildFailed)?;
        }
        for (ordinal, gloss) in entry.glosses().iter().enumerate() {
            transaction
                .execute(
                    "INSERT INTO senses VALUES (?1,?2,?3,?4)",
                    params![
                        entry_key,
                        i64::try_from(ordinal).map_err(|_| IndexError::BuildFailed)?,
                        gloss.original(),
                        gloss.display(),
                    ],
                )
                .map_err(|_| IndexError::BuildFailed)?;
        }
    }
    transaction.commit().map_err(|_| IndexError::BuildFailed)
}

fn stable_entry_key(entry: &YomitanEntry) -> Result<String, IndexError> {
    let canonical = serde_json::to_vec(&serde_json::json!([
        entry.term(),
        entry.reading(),
        entry.definition_tags(),
        entry.rules(),
        entry.score(),
        entry.glosses(),
        entry.sequence(),
        entry.term_tags(),
    ]))
    .map_err(|_| IndexError::BuildFailed)?;
    let digest = Sha256::digest(canonical);
    Ok(digest
        .iter()
        .fold(String::with_capacity(64), |mut output, byte| {
            write!(output, "{byte:02x}").expect("writing to String cannot fail");
            output
        }))
}

fn stable_normalized_entry_key(entry: &NormalizedEntry) -> Result<String, IndexError> {
    let canonical = serde_json::to_vec(&serde_json::json!([
        entry.term(),
        entry.reading(),
        entry.part_of_speech(),
        entry.score(),
        entry.sequence(),
        entry
            .glosses()
            .iter()
            .map(|gloss| [gloss.original(), gloss.display()])
            .collect::<Vec<_>>(),
        entry.lookup_keys(),
        entry.attribution_url(),
    ]))
    .map_err(|_| IndexError::BuildFailed)?;
    let digest = Sha256::digest(canonical);
    Ok(digest
        .iter()
        .fold(String::with_capacity(64), |mut output, byte| {
            write!(output, "{byte:02x}").expect("writing to String cannot fail");
            output
        }))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MatchKind {
    Surface,
    OverrideReading,
    Lemma,
    Reading,
    Normalized,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LookupCandidate {
    key: String,
    kind: MatchKind,
    preferred_reading: Option<String>,
}

impl LookupCandidate {
    pub fn new(key: String, kind: MatchKind) -> Result<Self, IndexError> {
        Self::with_preferred_reading(key, kind, None)
    }

    pub fn with_preferred_reading(
        key: String,
        kind: MatchKind,
        preferred_reading: Option<String>,
    ) -> Result<Self, IndexError> {
        if key.is_empty() {
            return Err(IndexError::EmptyCandidate);
        }
        if preferred_reading.as_deref() == Some("") {
            return Err(IndexError::EmptyCandidate);
        }
        Ok(Self {
            key,
            kind,
            preferred_reading,
        })
    }

    pub fn key(&self) -> &str {
        &self.key
    }

    pub const fn kind(&self) -> MatchKind {
        self.kind
    }

    pub fn preferred_reading(&self) -> Option<&str> {
        self.preferred_reading.as_deref()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DictionarySense {
    ordinal: u32,
    original_gloss: String,
    displayed_gloss: String,
}

impl DictionarySense {
    pub const fn ordinal(&self) -> u32 {
        self.ordinal
    }

    pub fn original_gloss(&self) -> &str {
        &self.original_gloss
    }

    pub fn displayed_gloss(&self) -> &str {
        &self.displayed_gloss
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedDictionarySense {
    entry_key: String,
    term: String,
    reading: Option<String>,
    sense: DictionarySense,
    attribution_url: Option<String>,
}

impl ResolvedDictionarySense {
    pub fn entry_key(&self) -> &str {
        &self.entry_key
    }

    pub fn term(&self) -> &str {
        &self.term
    }

    pub fn reading(&self) -> Option<&str> {
        self.reading.as_deref()
    }

    pub const fn sense(&self) -> &DictionarySense {
        &self.sense
    }

    pub fn attribution_url(&self) -> Option<&str> {
        self.attribution_url.as_deref()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DictionaryLookupResult {
    entry_key: String,
    term: String,
    reading: Option<String>,
    score: f64,
    match_kind: MatchKind,
    source_order: i64,
    senses: Vec<DictionarySense>,
    attribution_url: Option<String>,
    reading_agreement: bool,
}

impl DictionaryLookupResult {
    pub fn entry_key(&self) -> &str {
        &self.entry_key
    }

    pub fn term(&self) -> &str {
        &self.term
    }

    pub fn reading(&self) -> Option<&str> {
        self.reading.as_deref()
    }

    pub const fn score(&self) -> f64 {
        self.score
    }

    pub const fn match_kind(&self) -> MatchKind {
        self.match_kind
    }

    pub fn senses(&self) -> &[DictionarySense] {
        &self.senses
    }

    pub fn attribution_url(&self) -> Option<&str> {
        self.attribution_url.as_deref()
    }

    pub const fn reading_agreement(&self) -> bool {
        self.reading_agreement
    }
}

pub struct DictionaryIndex {
    connection: Connection,
    dictionary_id: String,
    version: String,
    title: String,
    target_language: String,
    entry_count: usize,
}

impl DictionaryIndex {
    pub fn open(
        path: impl AsRef<Path>,
        expected: &DictionaryIndexSpec,
    ) -> Result<Self, IndexError> {
        let connection = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .map_err(|_| IndexError::ReinstallRequired)?;
        let integrity: String = connection
            .query_row("PRAGMA integrity_check", [], |row| row.get(0))
            .map_err(|_| IndexError::ReinstallRequired)?;
        if integrity != "ok"
            || metadata(&connection, "schema_version")?.as_deref() != Some(INDEX_SCHEMA_VERSION)
            || metadata(&connection, "dictionary_id")?.as_deref()
                != Some(expected.dictionary_id.as_str())
            || metadata(&connection, "version")?.as_deref() != Some(expected.version.as_str())
            || metadata(&connection, "source_checksum")?.as_deref()
                != Some(expected.source_checksum.as_str())
            || metadata(&connection, "transform_config_hash")?.as_deref()
                != Some(expected.transform_config_hash.as_str())
        {
            return Err(IndexError::ReinstallRequired);
        }
        let dictionary_id = metadata(&connection, "dictionary_id")?
            .filter(|value| !value.is_empty())
            .ok_or(IndexError::ReinstallRequired)?;
        let version = metadata(&connection, "version")?
            .filter(|value| !value.is_empty())
            .ok_or(IndexError::ReinstallRequired)?;
        let title = metadata(&connection, "title")?
            .filter(|value| !value.is_empty())
            .ok_or(IndexError::ReinstallRequired)?;
        let target_language = metadata(&connection, "target_language")?.unwrap_or_default();
        let count: i64 = connection
            .query_row("SELECT COUNT(*) FROM entries", [], |row| row.get(0))
            .map_err(|_| IndexError::ReinstallRequired)?;
        Ok(Self {
            connection,
            dictionary_id,
            version,
            title,
            target_language,
            entry_count: count
                .try_into()
                .map_err(|_| IndexError::ReinstallRequired)?,
        })
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn dictionary_id(&self) -> &str {
        &self.dictionary_id
    }

    pub fn version(&self) -> &str {
        &self.version
    }

    pub fn target_language(&self) -> &str {
        &self.target_language
    }

    pub const fn entry_count(&self) -> usize {
        self.entry_count
    }

    pub fn resolve_sense(
        &self,
        entry_key: &str,
        ordinal: u32,
    ) -> Result<Option<ResolvedDictionarySense>, IndexError> {
        let row = self
            .connection
            .query_row(
                "SELECT e.term,e.reading,e.attribution_url,s.original_gloss,s.display_gloss
                 FROM entries e
                 JOIN senses s ON s.entry_key=e.entry_key
                 WHERE e.entry_key=?1 AND s.ordinal=?2",
                params![entry_key, i64::from(ordinal)],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, Option<String>>(1)?,
                        row.get::<_, Option<String>>(2)?,
                        row.get::<_, String>(3)?,
                        row.get::<_, String>(4)?,
                    ))
                },
            )
            .optional()
            .map_err(|_| IndexError::LookupFailed)?;
        Ok(row.map(
            |(term, reading, attribution_url, original_gloss, displayed_gloss)| {
                ResolvedDictionarySense {
                    entry_key: entry_key.to_owned(),
                    term,
                    reading,
                    sense: DictionarySense {
                        ordinal,
                        original_gloss,
                        displayed_gloss,
                    },
                    attribution_url,
                }
            },
        ))
    }

    pub fn lookup(
        &self,
        candidates: &[LookupCandidate],
        limit: usize,
    ) -> Result<Vec<DictionaryLookupResult>, IndexError> {
        if limit == 0 {
            return Ok(Vec::new());
        }
        let mut matches: BTreeMap<String, DictionaryLookupResult> = BTreeMap::new();
        for candidate in candidates {
            let mut statement = self
                .connection
                .prepare(
                    "SELECT e.entry_key,e.term,e.reading,e.score,e.source_order,e.attribution_url
                     FROM lookup_keys k JOIN entries e ON e.entry_key=k.entry_key
                     WHERE k.lookup_key=?1",
                )
                .map_err(|_| IndexError::LookupFailed)?;
            let rows = statement
                .query_map([candidate.key.as_str()], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, Option<String>>(2)?,
                        row.get::<_, f64>(3)?,
                        row.get::<_, i64>(4)?,
                        row.get::<_, Option<String>>(5)?,
                    ))
                })
                .map_err(|_| IndexError::LookupFailed)?;
            for row in rows {
                let (entry_key, term, reading, score, source_order, attribution_url) =
                    row.map_err(|_| IndexError::LookupFailed)?;
                let reading_agreement =
                    candidate
                        .preferred_reading
                        .as_deref()
                        .is_some_and(|preferred| {
                            existing_reading_or_term(reading.as_deref(), &term) == preferred
                        });
                let existing = matches
                    .entry(entry_key.clone())
                    .or_insert(DictionaryLookupResult {
                        entry_key,
                        term,
                        reading,
                        score,
                        match_kind: candidate.kind,
                        source_order,
                        senses: Vec::new(),
                        attribution_url,
                        reading_agreement,
                    });
                if candidate.kind < existing.match_kind {
                    existing.match_kind = candidate.kind;
                }
                existing.reading_agreement |=
                    candidate
                        .preferred_reading
                        .as_deref()
                        .is_some_and(|preferred| {
                            existing_reading_or_term(existing.reading.as_deref(), &existing.term)
                                == preferred
                        });
            }
        }
        let mut results: Vec<_> = matches.into_values().collect();
        for result in &mut results {
            let mut statement = self
                .connection
                .prepare("SELECT ordinal,original_gloss,display_gloss FROM senses WHERE entry_key=?1 ORDER BY ordinal")
                .map_err(|_| IndexError::LookupFailed)?;
            let glosses = statement
                .query_map([result.entry_key.as_str()], |row| {
                    Ok((
                        row.get::<_, i64>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                    ))
                })
                .map_err(|_| IndexError::LookupFailed)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(|_| IndexError::LookupFailed)?;
            for (ordinal, original, display) in glosses {
                let ordinal = ordinal.try_into().map_err(|_| IndexError::LookupFailed)?;
                result.senses.push(DictionarySense {
                    ordinal,
                    original_gloss: original,
                    displayed_gloss: display,
                });
            }
        }
        results.sort_by(|left, right| {
            left.match_kind
                .cmp(&right.match_kind)
                .then_with(|| right.reading_agreement.cmp(&left.reading_agreement))
                .then_with(|| {
                    right
                        .score
                        .partial_cmp(&left.score)
                        .unwrap_or(Ordering::Equal)
                })
                .then_with(|| left.source_order.cmp(&right.source_order))
                .then_with(|| left.entry_key.cmp(&right.entry_key))
        });
        results.truncate(limit);
        Ok(results)
    }
}

pub struct DictionarySet {
    dictionaries: Vec<DictionarySetMember>,
}

struct DictionarySetMember {
    dictionary_id: String,
    priority: i32,
    index: DictionaryIndex,
}

impl DictionarySet {
    pub const fn new() -> Self {
        Self {
            dictionaries: Vec::new(),
        }
    }

    pub fn add(
        &mut self,
        dictionary_id: String,
        priority: i32,
        index: DictionaryIndex,
    ) -> Result<(), IndexError> {
        if dictionary_id != index.dictionary_id()
            || self
                .dictionaries
                .iter()
                .any(|member| member.dictionary_id == dictionary_id)
        {
            return Err(IndexError::DuplicateDictionary);
        }
        self.dictionaries.push(DictionarySetMember {
            dictionary_id,
            priority,
            index,
        });
        self.dictionaries.sort_by(|left, right| {
            left.priority
                .cmp(&right.priority)
                .then_with(|| left.dictionary_id.cmp(&right.dictionary_id))
        });
        Ok(())
    }

    pub fn lookup(
        &self,
        candidates: &[LookupCandidate],
        limit: usize,
    ) -> Result<Vec<DictionarySetLookupResult>, IndexError> {
        if limit == 0 {
            return Ok(Vec::new());
        }
        let mut results = Vec::new();
        for member in &self.dictionaries {
            for entry in member.index.lookup(candidates, limit)? {
                results.push(DictionarySetLookupResult {
                    dictionary_id: member.dictionary_id.clone(),
                    dictionary_title: member.index.title().to_owned(),
                    active_version: member.index.version().to_owned(),
                    target_language: member.index.target_language().to_owned(),
                    priority: member.priority,
                    entry,
                });
            }
        }
        results.sort_by(|left, right| {
            left.priority
                .cmp(&right.priority)
                .then_with(|| left.entry.match_kind.cmp(&right.entry.match_kind))
                .then_with(|| {
                    right
                        .entry
                        .reading_agreement
                        .cmp(&left.entry.reading_agreement)
                })
                .then_with(|| {
                    right
                        .entry
                        .score
                        .partial_cmp(&left.entry.score)
                        .unwrap_or(Ordering::Equal)
                })
                .then_with(|| left.entry.source_order.cmp(&right.entry.source_order))
                .then_with(|| left.dictionary_id.cmp(&right.dictionary_id))
                .then_with(|| left.entry.entry_key.cmp(&right.entry.entry_key))
        });
        results.truncate(limit);
        Ok(results)
    }
}

fn existing_reading_or_term<'a>(reading: Option<&'a str>, term: &'a str) -> &'a str {
    reading.filter(|value| !value.is_empty()).unwrap_or(term)
}

impl Default for DictionarySet {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DictionarySetLookupResult {
    dictionary_id: String,
    dictionary_title: String,
    active_version: String,
    target_language: String,
    priority: i32,
    entry: DictionaryLookupResult,
}

impl DictionarySetLookupResult {
    pub fn dictionary_id(&self) -> &str {
        &self.dictionary_id
    }

    pub fn dictionary_title(&self) -> &str {
        &self.dictionary_title
    }

    pub fn active_version(&self) -> &str {
        &self.active_version
    }

    pub fn target_language(&self) -> &str {
        &self.target_language
    }

    pub const fn entry(&self) -> &DictionaryLookupResult {
        &self.entry
    }
}

fn metadata(connection: &Connection, key: &str) -> Result<Option<String>, IndexError> {
    connection
        .query_row("SELECT value FROM metadata WHERE key=?1", [key], |row| {
            row.get(0)
        })
        .optional()
        .map_err(|_| IndexError::ReinstallRequired)
}
