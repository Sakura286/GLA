use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum DomainError {
    #[error("{field} must not be empty")]
    EmptyField { field: &'static str },
    #[error("{field} must be non-negative")]
    NegativeValue { field: &'static str },
    #[error("{field} must be greater than zero")]
    NonPositiveValue { field: &'static str },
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
    #[error("reported usage must not have an estimator version")]
    ReportedUsageHasEstimator,
    #[error("estimated usage requires an estimator version")]
    EstimatedUsageMissingEstimator,
}
