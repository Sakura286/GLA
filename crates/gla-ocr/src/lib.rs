use std::time::Duration;

use gla_capture::CapturedFrame;
use gla_domain::NormalizedRegion;
use thiserror::Error;

mod meiki;
mod pixels;

pub use meiki::{MeikiModelPaths, MeikiOcrEngine};
pub use pixels::{FramePreview, RegionCrop, encode_preview_png, encode_region_png};

#[derive(Debug, Clone, PartialEq)]
pub struct OcrResult {
    text: String,
    confidence: Option<f32>,
    elapsed: Duration,
    engine_name: String,
    model_version: String,
}

impl OcrResult {
    pub fn new(
        text: String,
        confidence: Option<f32>,
        elapsed: Duration,
        engine_name: String,
        model_version: String,
    ) -> Result<Self, OcrError> {
        if confidence.is_some_and(|value| !value.is_finite() || !(0.0..=1.0).contains(&value)) {
            return Err(OcrError::InvalidConfidence);
        }
        if engine_name.is_empty() {
            return Err(OcrError::InvalidDescriptor("engine_name"));
        }
        if model_version.is_empty() {
            return Err(OcrError::InvalidDescriptor("model_version"));
        }
        Ok(Self {
            text,
            confidence,
            elapsed,
            engine_name,
            model_version,
        })
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub const fn confidence(&self) -> Option<f32> {
        self.confidence
    }

    pub const fn elapsed(&self) -> Duration {
        self.elapsed
    }

    pub fn engine_name(&self) -> &str {
        &self.engine_name
    }

    pub fn model_version(&self) -> &str {
        &self.model_version
    }
}

#[derive(Debug, Error)]
pub enum OcrError {
    #[error("invalid OCR confidence")]
    InvalidConfidence,
    #[error("invalid OCR descriptor field: {0}")]
    InvalidDescriptor(&'static str),
    #[error("OCR resource error: {0}")]
    Resource(String),
    #[error("OCR inference error: {0}")]
    Inference(String),
    #[error("invalid captured frame: {0}")]
    InvalidFrame(String),
}

pub trait OcrEngine: Send {
    fn recognize(
        &mut self,
        frame: &CapturedFrame,
        region: NormalizedRegion,
    ) -> Result<OcrResult, OcrError>;
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::OcrResult;

    #[test]
    fn ocr_result_rejects_non_finite_or_out_of_range_confidence() {
        for confidence in [f32::NAN, -0.01, 1.01] {
            let result = OcrResult::new(
                "台詞".into(),
                Some(confidence),
                Duration::from_millis(42),
                "meikiocr".into(),
                "v0".into(),
            );
            assert!(result.is_err(), "accepted confidence {confidence}");
        }
    }
}
