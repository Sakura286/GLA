use opencc_rs::{Config, OpenCC};
use thiserror::Error;

pub const CHINESE_TRANSFORM_ID: &str = "opencc-1.3.1:t2s:gla-cleanup-v1";

#[derive(Debug, Error)]
pub enum ChineseNormalizationError {
    #[error("Chinese normalization input contains NUL")]
    NulInput,
    #[error("Chinese normalization engine could not be initialized")]
    Initialization,
    #[error("Chinese normalization failed")]
    Conversion,
}

pub struct SimplifiedChineseConverter {
    converter: OpenCC,
}

impl SimplifiedChineseConverter {
    pub fn new() -> Result<Self, ChineseNormalizationError> {
        let converter =
            OpenCC::new([Config::T2S]).map_err(|_| ChineseNormalizationError::Initialization)?;
        Ok(Self { converter })
    }

    pub fn convert(&self, input: &str) -> Result<String, ChineseNormalizationError> {
        if input.contains('\0') {
            return Err(ChineseNormalizationError::NulInput);
        }
        self.converter
            .convert(input)
            .map_err(|_| ChineseNormalizationError::Conversion)
    }

    pub const fn transform_id(&self) -> &'static str {
        CHINESE_TRANSFORM_ID
    }
}
