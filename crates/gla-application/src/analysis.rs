use gla_domain::{
    AnalysisRun, AnalysisRunId, DomainError, Timestamp, Token, UserReadingOverride,
    UtteranceRevision,
};
use gla_japanese::{AnalyzerError, JapaneseAnalyzer, apply_reading_override};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnalysisLimits {
    pub max_input_bytes: usize,
    pub max_tokens: usize,
}

impl Default for AnalysisLimits {
    fn default() -> Self {
        Self {
            max_input_bytes: 1024 * 1024,
            max_tokens: 100_000,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompletedAnalysis {
    run: AnalysisRun,
    tokens: Vec<Token>,
}

impl CompletedAnalysis {
    pub const fn run(&self) -> &AnalysisRun {
        &self.run
    }

    pub fn tokens(&self) -> &[Token] {
        &self.tokens
    }
}

#[derive(Debug, Error)]
pub enum AnalysisServiceError {
    #[error("corrected text exceeds the analysis input limit")]
    InputTooLarge,
    #[error("analyzer output exceeds the token limit")]
    TooManyTokens,
    #[error("Japanese analysis failed: {0}")]
    Analyzer(#[from] AnalyzerError),
    #[error("analysis metadata is invalid: {0}")]
    Domain(#[from] DomainError),
}

pub fn analyze_revision(
    analyzer: &impl JapaneseAnalyzer,
    revision: &UtteranceRevision,
    overrides: &[UserReadingOverride],
    limits: AnalysisLimits,
    created_at: Timestamp,
) -> Result<CompletedAnalysis, AnalysisServiceError> {
    if revision.corrected_text().len() > limits.max_input_bytes {
        return Err(AnalysisServiceError::InputTooLarge);
    }
    let descriptor = analyzer.descriptor();
    let run = AnalysisRun::new(
        AnalysisRunId::new(),
        revision.id(),
        descriptor.engine_name().to_owned(),
        descriptor.resource_revision().to_owned(),
        descriptor.config_hash().to_owned(),
        created_at,
    )?;
    let tokens = analyzer.analyze(run.id(), revision.corrected_text())?;
    if tokens.len() > limits.max_tokens {
        return Err(AnalysisServiceError::TooManyTokens);
    }
    let tokens = tokens
        .iter()
        .map(|token| apply_reading_override(token, overrides))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(CompletedAnalysis { run, tokens })
}
