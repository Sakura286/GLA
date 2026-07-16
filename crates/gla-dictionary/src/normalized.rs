#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalizedGloss {
    original: String,
    display: String,
}

impl NormalizedGloss {
    pub(crate) fn new(original: String, display: String) -> Self {
        Self { original, display }
    }

    pub fn original(&self) -> &str {
        &self.original
    }

    pub fn display(&self) -> &str {
        &self.display
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryProvenance {
    source: String,
    line: usize,
    sense_ids: Vec<String>,
}

impl EntryProvenance {
    pub(crate) fn new(source: String, line: usize, sense_ids: Vec<String>) -> Self {
        Self {
            source,
            line,
            sense_ids,
        }
    }

    pub fn source(&self) -> &str {
        &self.source
    }

    pub const fn line(&self) -> usize {
        self.line
    }

    pub fn sense_ids(&self) -> &[String] {
        &self.sense_ids
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NormalizedEntry {
    pub(crate) term: String,
    pub(crate) reading: Option<String>,
    pub(crate) part_of_speech: Option<String>,
    pub(crate) score: f64,
    pub(crate) sequence: i64,
    pub(crate) glosses: Vec<NormalizedGloss>,
    pub(crate) lookup_keys: Vec<String>,
    pub(crate) attribution_url: String,
    pub(crate) provenance: Vec<EntryProvenance>,
}

impl NormalizedEntry {
    pub fn term(&self) -> &str {
        &self.term
    }

    pub fn reading(&self) -> Option<&str> {
        self.reading.as_deref()
    }

    pub fn part_of_speech(&self) -> Option<&str> {
        self.part_of_speech.as_deref()
    }

    pub const fn score(&self) -> f64 {
        self.score
    }

    pub const fn sequence(&self) -> i64 {
        self.sequence
    }

    pub fn glosses(&self) -> &[NormalizedGloss] {
        &self.glosses
    }

    pub fn lookup_keys(&self) -> &[String] {
        &self.lookup_keys
    }

    pub fn attribution_url(&self) -> &str {
        &self.attribution_url
    }

    pub fn provenance(&self) -> &[EntryProvenance] {
        &self.provenance
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NormalizedDictionary {
    pub(crate) title: String,
    pub(crate) revision: String,
    pub(crate) source_language: String,
    pub(crate) target_language: String,
    pub(crate) attribution: String,
    pub(crate) entries: Vec<NormalizedEntry>,
}

impl NormalizedDictionary {
    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn revision(&self) -> &str {
        &self.revision
    }

    pub fn source_language(&self) -> &str {
        &self.source_language
    }

    pub fn target_language(&self) -> &str {
        &self.target_language
    }

    pub fn attribution(&self) -> &str {
        &self.attribution
    }

    pub fn entries(&self) -> &[NormalizedEntry] {
        &self.entries
    }
}
