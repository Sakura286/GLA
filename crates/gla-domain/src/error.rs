use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum DomainError {
    #[error("{field} must not be empty")]
    EmptyField { field: &'static str },
    #[error("{field} must be non-negative")]
    NegativeValue { field: &'static str },
    #[error("{field} must be greater than zero")]
    NonPositiveValue { field: &'static str },
    #[error("{field} is outside the supported range")]
    ValueOutOfRange { field: &'static str },
    #[error("{field} must be present when its memory-state counterpart is set")]
    MissingMemoryStatePair { field: &'static str },
    #[error("invalid content-addressed media asset")]
    InvalidMediaAsset,
    #[error("invalid normalized region")]
    InvalidRegion,
    #[error("invalid confidence")]
    InvalidConfidence,
    #[error("invalid text range")]
    InvalidTextRange,
    #[error("text range is not on UTF-8 character boundaries")]
    InvalidUtf8Boundary,
    #[error("text range is outside the source text")]
    TextRangeOutOfBounds,
    #[error("token surface does not match its source text range")]
    TextRangeSurfaceMismatch,
    #[error("token ordinal does not match its sequence position")]
    InvalidTokenOrdinal,
    #[error("token ranges overlap")]
    OverlappingTokenRanges,
    #[error("tokens in one sequence must belong to the same analysis run")]
    MixedAnalysisRuns,
    #[error("reported usage must not have an estimator version")]
    ReportedUsageHasEstimator,
    #[error("estimated usage requires an estimator version")]
    EstimatedUsageMissingEstimator,
}
