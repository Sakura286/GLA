use std::fmt::Write as _;
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

use sha2::{Digest, Sha256};
use thiserror::Error;

use gla_domain::{AnalysisRunId, DomainError, TextRange, Token, TokenId, UserReadingOverride};

mod archive;
mod furigana;
mod install;

pub use archive::{
    AnalyzerArchiveError, AnalyzerArchiveImporter, AnalyzerArchiveLimits, AnalyzerArchiveResource,
};
pub use furigana::{FuriganaAlignment, align_furigana};
pub use install::{
    AnalyzerInstallError, AnalyzerInstallManager, AnalyzerInstallOutcome, AnalyzerInstallSpec,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnalyzerDescriptor {
    engine_name: String,
    resource_revision: String,
    config_hash: String,
}

impl AnalyzerDescriptor {
    pub fn new(
        engine_name: String,
        resource_revision: String,
        config_hash: String,
    ) -> Result<Self, AnalyzerError> {
        if engine_name.is_empty() || config_hash.is_empty() {
            return Err(AnalyzerError::InvalidDescriptor);
        }
        if resource_revision.len() != 64
            || !resource_revision
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        {
            return Err(AnalyzerError::InvalidResourceRevision);
        }
        Ok(Self {
            engine_name,
            resource_revision,
            config_hash,
        })
    }

    pub fn engine_name(&self) -> &str {
        &self.engine_name
    }

    pub fn resource_revision(&self) -> &str {
        &self.resource_revision
    }

    pub fn config_hash(&self) -> &str {
        &self.config_hash
    }
}

#[derive(Debug, Error)]
pub enum AnalyzerError {
    #[error("analyzer descriptor fields must not be empty")]
    InvalidDescriptor,
    #[error("analyzer resource revision must be a lowercase SHA-256 digest")]
    InvalidResourceRevision,
    #[error("analyzer resource is unavailable; reinstall the Japanese analyzer resource")]
    ResourceUnavailable,
    #[error("analyzer resource checksum does not match the selected revision; reinstall it")]
    ChecksumMismatch,
    #[error("analyzer resource cannot be decoded; reinstall it")]
    ResourceInvalid,
    #[error("analyzer produced invalid token metadata: {0}")]
    InvalidOutput(#[from] DomainError),
}

pub struct VibratoAnalyzer {
    descriptor: AnalyzerDescriptor,
    tokenizer: vibrato::Tokenizer,
}

pub trait JapaneseAnalyzer {
    fn descriptor(&self) -> &AnalyzerDescriptor;

    fn analyze(
        &self,
        analysis_run_id: AnalysisRunId,
        text: &str,
    ) -> Result<Vec<Token>, AnalyzerError>;
}

impl JapaneseAnalyzer for VibratoAnalyzer {
    fn descriptor(&self) -> &AnalyzerDescriptor {
        self.descriptor()
    }

    fn analyze(
        &self,
        analysis_run_id: AnalysisRunId,
        text: &str,
    ) -> Result<Vec<Token>, AnalyzerError> {
        self.analyze(analysis_run_id, text)
    }
}

impl VibratoAnalyzer {
    pub fn load(
        path: impl AsRef<Path>,
        descriptor: AnalyzerDescriptor,
    ) -> Result<Self, AnalyzerError> {
        let path = path.as_ref();
        let mut file = File::open(path).map_err(|_| AnalyzerError::ResourceUnavailable)?;
        let mut digest = Sha256::new();
        let mut buffer = [0_u8; 64 * 1024];
        loop {
            let count = file
                .read(&mut buffer)
                .map_err(|_| AnalyzerError::ResourceUnavailable)?;
            if count == 0 {
                break;
            }
            digest.update(&buffer[..count]);
        }
        let actual =
            digest
                .finalize()
                .iter()
                .fold(String::with_capacity(64), |mut encoded, byte| {
                    write!(encoded, "{byte:02x}").expect("writing to a String cannot fail");
                    encoded
                });
        if actual != descriptor.resource_revision {
            return Err(AnalyzerError::ChecksumMismatch);
        }

        let file = File::open(path).map_err(|_| AnalyzerError::ResourceUnavailable)?;
        let decoder =
            zstd::Decoder::new(BufReader::new(file)).map_err(|_| AnalyzerError::ResourceInvalid)?;
        let dictionary =
            vibrato::Dictionary::read(decoder).map_err(|_| AnalyzerError::ResourceInvalid)?;
        let tokenizer = vibrato::Tokenizer::new(dictionary)
            .ignore_space(true)
            .map_err(|_| AnalyzerError::ResourceInvalid)?;
        Ok(Self {
            descriptor,
            tokenizer,
        })
    }

    pub fn descriptor(&self) -> &AnalyzerDescriptor {
        &self.descriptor
    }

    pub fn tokenizer(&self) -> &vibrato::Tokenizer {
        &self.tokenizer
    }

    pub fn analyze(
        &self,
        analysis_run_id: AnalysisRunId,
        text: &str,
    ) -> Result<Vec<Token>, AnalyzerError> {
        let mut worker = self.tokenizer.new_worker();
        worker.reset_sentence(text);
        worker.tokenize();
        let mut tokens = Vec::with_capacity(worker.num_tokens());
        for ordinal in 0..worker.num_tokens() {
            let raw = worker.token(ordinal);
            let fields: Vec<_> = raw.feature().split(',').collect();
            let reading_katakana = feature(&fields, 7).map(str::to_owned);
            let reading_hiragana = reading_katakana.as_deref().map(normalize_reading);
            let part_of_speech = fields
                .iter()
                .take(4)
                .filter(|field| !field.is_empty() && **field != "*")
                .map(|field| (*field).to_owned())
                .collect();
            let conjugation_fields: Vec<_> = fields
                .iter()
                .skip(4)
                .take(2)
                .filter(|field| !field.is_empty() && **field != "*")
                .copied()
                .collect();
            let conjugation =
                (!conjugation_fields.is_empty()).then(|| conjugation_fields.join("/"));
            let range = raw.range_byte();
            let alignment = reading_hiragana
                .as_deref()
                .map(|reading| align_furigana(raw.surface(), reading));
            let alignment_uncertain = alignment.as_ref().is_some_and(FuriganaAlignment::uncertain)
                || (reading_katakana.is_none() && raw.surface().chars().any(is_kanji));
            let furigana_segments = alignment
                .map(|value| value.segments().to_vec())
                .unwrap_or_default();
            tokens.push(Token::new(
                TokenId::new(),
                analysis_run_id,
                ordinal,
                raw.surface().to_owned(),
                feature(&fields, 6).unwrap_or(raw.surface()).to_owned(),
                reading_katakana,
                reading_hiragana,
                part_of_speech,
                conjugation,
                TextRange::new(range.start, range.end)?,
                furigana_segments,
                alignment_uncertain,
            )?);
        }
        Ok(tokens)
    }
}

fn feature<'a>(fields: &'a [&str], index: usize) -> Option<&'a str> {
    fields
        .get(index)
        .copied()
        .filter(|value| !value.is_empty() && *value != "*")
}

fn is_kanji(character: char) -> bool {
    matches!(
        character,
        '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}' | '\u{f900}'..='\u{faff}'
    )
}

pub fn normalize_reading(reading_katakana: &str) -> String {
    reading_katakana
        .chars()
        .map(|character| match character {
            '\u{30a1}'..='\u{30f6}' => {
                char::from_u32(u32::from(character) - 0x60).unwrap_or(character)
            }
            _ => character,
        })
        .collect()
}

pub fn apply_reading_override(
    token: &Token,
    overrides: &[UserReadingOverride],
) -> Result<Token, AnalyzerError> {
    let selected = overrides
        .iter()
        .find(|candidate| {
            candidate.surface() == token.surface() && candidate.lemma() == Some(token.lemma())
        })
        .or_else(|| {
            overrides.iter().find(|candidate| {
                candidate.surface() == token.surface() && candidate.lemma().is_none()
            })
        });
    let Some(selected) = selected else {
        return Ok(token.clone());
    };
    let reading_hiragana = normalize_reading(selected.reading());
    let alignment = align_furigana(token.surface(), &reading_hiragana);
    Token::new(
        token.id(),
        token.analysis_run_id(),
        token.ordinal(),
        token.surface().to_owned(),
        token.lemma().to_owned(),
        None,
        Some(reading_hiragana),
        token.part_of_speech().to_vec(),
        token.conjugation().map(str::to_owned),
        token.source_range(),
        alignment.segments().to_vec(),
        alignment.uncertain(),
    )
    .map_err(Into::into)
}
