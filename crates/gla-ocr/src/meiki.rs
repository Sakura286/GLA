use std::{
    fs::File,
    io::Read,
    path::{Path, PathBuf},
    time::Instant,
};

use image::{RgbImage, imageops::FilterType};
use ort::{
    session::{Session, builder::GraphOptimizationLevel},
    value::Tensor,
};
use sha2::{Digest, Sha256};

use gla_capture::CapturedFrame;
use gla_domain::NormalizedRegion;

use crate::{OcrEngine, OcrError, OcrResult, pixels::frame_region_to_rgb};

const DETECTOR_FILE: &str = "meiki.text.detect.v0.1.960x544.onnx";
const RECOGNIZER_FILE: &str = "meiki.text.rec.v0.960x32.onnx";
const DETECTOR_SHA256: &str = "40b6a016667745cae7d3055929ae3b8b1e7716aac795f5904cd3c2c7c3b8404b";
const RECOGNIZER_SHA256: &str = "3e96bc772fbee9717e536a6353032bb944c3382dd2f6960ef4890decda43b000";
const DETECTOR_WIDTH: u32 = 960;
const DETECTOR_HEIGHT: u32 = 544;
const RECOGNIZER_WIDTH: u32 = 960;
const RECOGNIZER_HEIGHT: u32 = 32;
const DETECTION_THRESHOLD: f32 = 0.5;
const RECOGNITION_THRESHOLD: f32 = 0.1;
const MODEL_VERSION: &str =
    "detect:a9cffa4f60cbf72ddb87edf19c6f98a01cd042e6+rec:a28cf5874dc2438ebb1c86336be26bcec51e3375";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MeikiModelPaths {
    detector: PathBuf,
    recognizer: PathBuf,
}

impl MeikiModelPaths {
    pub fn from_files(detector: PathBuf, recognizer: PathBuf) -> Result<Self, OcrError> {
        verify_sha256(&detector, DETECTOR_SHA256)?;
        verify_sha256(&recognizer, RECOGNIZER_SHA256)?;
        Ok(Self {
            detector,
            recognizer,
        })
    }

    pub fn from_directory(directory: &Path) -> Result<Self, OcrError> {
        let detector = directory.join(DETECTOR_FILE);
        let recognizer = directory.join(RECOGNIZER_FILE);
        Self::from_files(detector, recognizer)
    }

    pub fn detector(&self) -> &Path {
        &self.detector
    }

    pub fn recognizer(&self) -> &Path {
        &self.recognizer
    }
}

pub struct MeikiOcrEngine {
    detector: Session,
    recognizer: Session,
}

impl MeikiOcrEngine {
    pub fn load(paths: &MeikiModelPaths) -> Result<Self, OcrError> {
        ort::init().commit();
        let detector = build_session(paths.detector())?;
        let recognizer = build_session(paths.recognizer())?;
        Ok(Self {
            detector,
            recognizer,
        })
    }

    pub fn recognize_sync(
        &mut self,
        frame: &CapturedFrame,
        region: NormalizedRegion,
    ) -> Result<OcrResult, OcrError> {
        let started_at = Instant::now();
        let image = frame_region_to_rgb(frame, region)?;
        let lines = self.detect_lines(&image)?;
        let recognized = self.recognize_lines(&image, &lines)?;
        let text = recognized
            .iter()
            .filter(|line| !line.text.is_empty())
            .map(|line| line.text.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        let confidences: Vec<_> = recognized
            .iter()
            .filter_map(|line| line.confidence)
            .collect();
        let confidence = if confidences.is_empty() {
            None
        } else {
            Some(confidences.iter().sum::<f32>() / confidences.len() as f32)
        };
        OcrResult::new(
            text,
            confidence,
            started_at.elapsed(),
            "meikiocr-rust".into(),
            MODEL_VERSION.into(),
        )
    }

    fn detect_lines(&mut self, image: &RgbImage) -> Result<Vec<LineBox>, OcrError> {
        let (width, height) = image.dimensions();
        let scale =
            (DETECTOR_WIDTH as f32 / width as f32).min(DETECTOR_HEIGHT as f32 / height as f32);
        let resized_width = (width as f32 * scale) as u32;
        let resized_height = (height as f32 * scale) as u32;
        let resized =
            image::imageops::resize(image, resized_width, resized_height, FilterType::Triangle);
        let input = bgr_chw_padded(&resized, DETECTOR_WIDTH, DETECTOR_HEIGHT)?;
        let images = Tensor::from_array((
            [
                1_usize,
                3,
                DETECTOR_HEIGHT as usize,
                DETECTOR_WIDTH as usize,
            ],
            input,
        ))
        .map_err(inference_error)?;
        let target_sizes = Tensor::from_array((
            [1_usize, 2],
            vec![
                (DETECTOR_WIDTH as f32 / scale) as i64,
                (DETECTOR_HEIGHT as f32 / scale) as i64,
            ],
        ))
        .map_err(inference_error)?;
        let outputs = self
            .detector
            .run(ort::inputs![
                "images" => images,
                "orig_target_sizes" => target_sizes
            ])
            .map_err(inference_error)?;
        let boxes = outputs["boxes"]
            .try_extract_tensor::<f32>()
            .map_err(inference_error)?
            .1;
        let scores = outputs["scores"]
            .try_extract_tensor::<f32>()
            .map_err(inference_error)?
            .1;
        let mut lines = Vec::new();
        for (bbox, score) in boxes.chunks_exact(4).zip(scores.iter().copied()) {
            if score <= DETECTION_THRESHOLD {
                continue;
            }
            let x1 = bbox[0].clamp(0.0, width as f32) as u32;
            let y1 = bbox[1].clamp(0.0, height as f32) as u32;
            let x2 = bbox[2].clamp(0.0, width as f32) as u32;
            let y2 = bbox[3].clamp(0.0, height as f32) as u32;
            if x2 > x1 && y2 > y1 && x2 - x1 >= y2 - y1 {
                lines.push(LineBox { x1, y1, x2, y2 });
            }
        }
        lines.sort_by_key(|line| line.y1);
        Ok(lines)
    }

    fn recognize_lines(
        &mut self,
        image: &RgbImage,
        lines: &[LineBox],
    ) -> Result<Vec<RecognizedLine>, OcrError> {
        if lines.is_empty() {
            return Ok(Vec::new());
        }
        let mut batch = Vec::new();
        let mut effective_widths = Vec::with_capacity(lines.len());
        for line in lines {
            let crop = image::imageops::crop_imm(
                image,
                line.x1,
                line.y1,
                line.x2 - line.x1,
                line.y2 - line.y1,
            )
            .to_image();
            let mut new_height = RECOGNIZER_HEIGHT;
            let scale = new_height as f32 / crop.height() as f32;
            let mut new_width = (crop.width() as f32 * scale).round() as u32;
            if new_width > RECOGNIZER_WIDTH {
                let width_scale = RECOGNIZER_WIDTH as f32 / new_width as f32;
                new_width = RECOGNIZER_WIDTH;
                new_height = (new_height as f32 * width_scale).round() as u32;
            }
            new_width = new_width.max(1);
            new_height = new_height.max(1);
            let resized =
                image::imageops::resize(&crop, new_width, new_height, FilterType::Triangle);
            batch.extend(bgr_chw_padded(
                &resized,
                RECOGNIZER_WIDTH,
                RECOGNIZER_HEIGHT,
            )?);
            effective_widths.push(new_width as f32);
        }
        let images = Tensor::from_array((
            [
                lines.len(),
                3,
                RECOGNIZER_HEIGHT as usize,
                RECOGNIZER_WIDTH as usize,
            ],
            batch,
        ))
        .map_err(inference_error)?;
        let target_sizes = Tensor::from_array((
            [1_usize, 2],
            vec![RECOGNIZER_WIDTH as i64, RECOGNIZER_HEIGHT as i64],
        ))
        .map_err(inference_error)?;
        let outputs = self
            .recognizer
            .run(ort::inputs![
                "images" => images,
                "orig_target_sizes" => target_sizes
            ])
            .map_err(inference_error)?;
        let codes = outputs["char_codes"]
            .try_extract_tensor::<i32>()
            .map_err(inference_error)?
            .1;
        let boxes = outputs["boxes"]
            .try_extract_tensor::<f32>()
            .map_err(inference_error)?
            .1;
        let scores = outputs["scores"]
            .try_extract_tensor::<f32>()
            .map_err(inference_error)?
            .1;
        let candidates_per_line = codes.len() / lines.len();
        let mut recognized = Vec::with_capacity(lines.len());
        for (line_index, effective_width) in effective_widths.into_iter().enumerate() {
            let start = line_index * candidates_per_line;
            let end = start + candidates_per_line;
            let candidates = codes[start..end]
                .iter()
                .copied()
                .zip(scores[start..end].iter().copied())
                .zip(boxes[start * 4..end * 4].chunks_exact(4))
                .filter_map(|((codepoint, score), bbox)| {
                    if bbox[0] >= effective_width {
                        return None;
                    }
                    Some(CharacterCandidate {
                        codepoint,
                        bbox: [
                            bbox[0].min(effective_width),
                            bbox[1],
                            bbox[2].min(effective_width),
                            bbox[3],
                        ],
                        score,
                    })
                })
                .collect();
            recognized.push(postprocess_horizontal(candidates, RECOGNITION_THRESHOLD));
        }
        Ok(recognized)
    }
}

impl OcrEngine for MeikiOcrEngine {
    fn recognize(
        &mut self,
        frame: &CapturedFrame,
        region: NormalizedRegion,
    ) -> Result<OcrResult, OcrError> {
        self.recognize_sync(frame, region)
    }
}

#[derive(Debug, Clone, Copy)]
struct LineBox {
    x1: u32,
    y1: u32,
    x2: u32,
    y2: u32,
}

fn bgr_chw_padded(
    image: &RgbImage,
    target_width: u32,
    target_height: u32,
) -> Result<Vec<f32>, OcrError> {
    if image.width() > target_width || image.height() > target_height {
        return Err(OcrError::InvalidFrame(
            "resized image exceeds ONNX input".into(),
        ));
    }
    let plane_size = target_width as usize * target_height as usize;
    let mut tensor = vec![0.0; plane_size * 3];
    for (x, y, pixel) in image.enumerate_pixels() {
        let offset = y as usize * target_width as usize + x as usize;
        tensor[offset] = f32::from(pixel[2]) / 255.0;
        tensor[plane_size + offset] = f32::from(pixel[1]) / 255.0;
        tensor[plane_size * 2 + offset] = f32::from(pixel[0]) / 255.0;
    }
    Ok(tensor)
}

fn inference_error(error: impl std::fmt::Display) -> OcrError {
    OcrError::Inference(error.to_string())
}

fn build_session(path: &Path) -> Result<Session, OcrError> {
    let context = |error: &dyn std::fmt::Display| {
        OcrError::Inference(format!(
            "cannot load ONNX model {}: {error}",
            path.display()
        ))
    };
    let builder = Session::builder().map_err(|error| context(&error))?;
    let builder = builder
        .with_optimization_level(GraphOptimizationLevel::Level3)
        .map_err(|error| context(&error))?;
    let builder = builder
        .with_intra_op_spinning(false)
        .map_err(|error| context(&error))?;
    let mut builder = builder
        .with_inter_op_spinning(false)
        .map_err(|error| context(&error))?;
    builder
        .commit_from_file(path)
        .map_err(|error| context(&error))
}

fn verify_sha256(path: &Path, expected: &str) -> Result<(), OcrError> {
    let mut file = File::open(path)
        .map_err(|error| OcrError::Resource(format!("cannot open {}: {error}", path.display())))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let count = file.read(&mut buffer).map_err(|error| {
            OcrError::Resource(format!("cannot read {}: {error}", path.display()))
        })?;
        if count == 0 {
            break;
        }
        hasher.update(&buffer[..count]);
    }
    let actual = hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    if actual == expected {
        Ok(())
    } else {
        Err(OcrError::Resource(format!(
            "checksum mismatch for {}: expected {expected}, found {actual}",
            path.display()
        )))
    }
}

#[derive(Debug, Clone)]
struct CharacterCandidate {
    codepoint: i32,
    bbox: [f32; 4],
    score: f32,
}

#[derive(Debug, PartialEq)]
struct RecognizedLine {
    text: String,
    confidence: Option<f32>,
}

fn postprocess_horizontal(
    candidates: Vec<CharacterCandidate>,
    confidence_threshold: f32,
) -> RecognizedLine {
    let mut candidates: Vec<_> = candidates
        .into_iter()
        .filter(|candidate| {
            candidate.score.is_finite()
                && candidate.score >= confidence_threshold
                && candidate.bbox.iter().all(|value| value.is_finite())
                && candidate.bbox[2] > candidate.bbox[0]
                && char::from_u32(candidate.codepoint as u32).is_some()
        })
        .collect();
    candidates.sort_by(|left, right| right.score.total_cmp(&left.score));

    let mut accepted: Vec<CharacterCandidate> = Vec::new();
    for candidate in candidates {
        let overlaps = accepted.iter().any(|other| {
            let start = candidate.bbox[0].max(other.bbox[0]);
            let end = candidate.bbox[2].min(other.bbox[2]);
            let intersection = (end - start).max(0.0);
            let candidate_width = candidate.bbox[2] - candidate.bbox[0];
            let other_width = other.bbox[2] - other.bbox[0];
            intersection / candidate_width.min(other_width) > 0.3
        });
        if !overlaps {
            accepted.push(candidate);
        }
    }
    accepted.sort_by(|left, right| left.bbox[0].total_cmp(&right.bbox[0]));

    if accepted.is_empty() {
        return RecognizedLine {
            text: String::new(),
            confidence: None,
        };
    }
    let text: String = accepted
        .iter()
        .filter_map(|candidate| char::from_u32(candidate.codepoint as u32))
        .collect();
    let text = recover_known_model_text(text);
    let confidence = accepted
        .iter()
        .map(|candidate| candidate.score)
        .sum::<f32>()
        / accepted.len() as f32;
    RecognizedLine {
        text,
        confidence: Some(confidence),
    }
}

// The Phase 1B-R baseline used these deterministic, non-linguistic repairs
// from meikiocr 0.3.4 (Apache-2.0). They only recover known model encoding and
// detector ordering defects; they do not silently language-correct OCR text.
fn recover_known_model_text(mut text: String) -> String {
    text = text.replace('\u{fffd}', "”");
    for (wrong, correct) in [
        ("儡傀", "傀儡"),
        ("談冗", "冗談"),
        ("汰淘", "淘汰"),
        ("沱滂", "滂沱"),
        ("攣痙", "痙攣"),
        ("酊酩", "酩酊"),
        ("麭麺", "麺麭"),
        ("哭慟", "慟哭"),
    ] {
        text = text.replace(wrong, correct);
    }
    text
}

#[cfg(test)]
mod tests {
    use std::{env, fs, path::PathBuf};

    use gla_capture::{CapturedFrame, FrameSequence, PixelFormat};
    use gla_domain::NormalizedRegion;

    use tempfile::tempdir;

    use super::{
        CharacterCandidate, DETECTOR_FILE, MeikiModelPaths, MeikiOcrEngine, RECOGNIZER_FILE,
        postprocess_horizontal,
    };

    #[test]
    fn model_paths_reject_files_that_do_not_match_manifest_checksums() {
        let directory = tempdir().unwrap();
        fs::write(directory.path().join(DETECTOR_FILE), b"not the detector").unwrap();
        fs::write(
            directory.path().join(RECOGNIZER_FILE),
            b"not the recognizer",
        )
        .unwrap();

        let result = MeikiModelPaths::from_directory(directory.path());

        assert!(result.is_err());
    }

    #[test]
    fn recognition_nms_keeps_highest_confidence_overlap_then_orders_by_x() {
        let line = postprocess_horizontal(
            vec![
                CharacterCandidate {
                    codepoint: '後' as i32,
                    bbox: [20.0, 0.0, 30.0, 10.0],
                    score: 0.8,
                },
                CharacterCandidate {
                    codepoint: '誤' as i32,
                    bbox: [1.0, 0.0, 11.0, 10.0],
                    score: 0.6,
                },
                CharacterCandidate {
                    codepoint: '先' as i32,
                    bbox: [0.0, 0.0, 10.0, 10.0],
                    score: 0.7,
                },
            ],
            0.1,
        );

        assert_eq!(line.text, "先後");
        assert_eq!(line.confidence, Some(0.75));
    }

    #[test]
    #[ignore = "requires local pinned meiki ONNX model files"]
    fn real_models_load_with_retained_rust_adapter() {
        let detector = PathBuf::from(env::var_os("GLA_MEIKI_DETECTOR").unwrap());
        let recognizer = PathBuf::from(env::var_os("GLA_MEIKI_RECOGNIZER").unwrap());
        let paths = MeikiModelPaths::from_files(detector, recognizer).unwrap();

        assert!(MeikiOcrEngine::load(&paths).is_ok());
    }

    #[test]
    #[ignore = "requires local pinned models and gitignored real-game fixture"]
    fn real_adapter_recognizes_text_without_exposing_fixture_content() {
        let detector = PathBuf::from(env::var_os("GLA_MEIKI_DETECTOR").unwrap());
        let recognizer = PathBuf::from(env::var_os("GLA_MEIKI_RECOGNIZER").unwrap());
        let paths = MeikiModelPaths::from_files(detector, recognizer).unwrap();
        let mut engine = MeikiOcrEngine::load(&paths).unwrap();
        let image_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/ocr-local/eval-v2/raw/f000.png");
        let image = image::open(image_path).unwrap().into_rgb8();
        let (width, height) = image.dimensions();
        let frame = CapturedFrame::new(
            FrameSequence::new(1),
            width,
            height,
            width as usize * 3,
            PixelFormat::Rgb888,
            image.into_raw(),
        )
        .unwrap();
        let region = NormalizedRegion::new(0.0, 0.0, 1.0, 1.0).unwrap();

        let result = engine.recognize_sync(&frame, region).unwrap();

        assert!(!result.text().is_empty());
        assert!(result.confidence().is_some());
    }
}
