use gla_capture::{CapturedFrame, PixelFormat, PixelRegion};
use gla_domain::NormalizedRegion;
use image::{ImageEncoder, RgbImage, codecs::png::PngEncoder, imageops::FilterType};

use crate::OcrError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FramePreview {
    pub png_bytes: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegionCrop {
    pub png_bytes: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

pub fn encode_region_png(
    frame: &CapturedFrame,
    region: NormalizedRegion,
) -> Result<RegionCrop, OcrError> {
    let image = frame_region_to_rgb(frame, region)?;
    let width = image.width();
    let height = image.height();
    let mut png_bytes = Vec::new();
    PngEncoder::new(&mut png_bytes)
        .write_image(
            image.as_raw(),
            width,
            height,
            image::ExtendedColorType::Rgb8,
        )
        .map_err(|error| OcrError::InvalidFrame(format!("cannot encode region PNG: {error}")))?;
    Ok(RegionCrop {
        png_bytes,
        width,
        height,
    })
}

pub fn encode_preview_png(
    frame: &CapturedFrame,
    max_width: u32,
    max_height: u32,
) -> Result<FramePreview, OcrError> {
    if max_width == 0 || max_height == 0 {
        return Err(OcrError::InvalidFrame(
            "preview bounds must be non-zero".into(),
        ));
    }
    let region =
        NormalizedRegion::new(0.0, 0.0, 1.0, 1.0).expect("the full normalized region is valid");
    let image = frame_region_to_rgb(frame, region)?;
    let scale = (max_width as f64 / image.width() as f64)
        .min(max_height as f64 / image.height() as f64)
        .min(1.0);
    let width = (image.width() as f64 * scale).round().max(1.0) as u32;
    let height = (image.height() as f64 * scale).round().max(1.0) as u32;
    let resized = image::imageops::resize(&image, width, height, FilterType::Triangle);
    let mut png_bytes = Vec::new();
    PngEncoder::new(&mut png_bytes)
        .write_image(
            resized.as_raw(),
            width,
            height,
            image::ExtendedColorType::Rgb8,
        )
        .map_err(|error| OcrError::InvalidFrame(format!("cannot encode preview PNG: {error}")))?;
    Ok(FramePreview {
        png_bytes,
        width,
        height,
    })
}

pub(crate) fn frame_region_to_rgb(
    frame: &CapturedFrame,
    region: NormalizedRegion,
) -> Result<RgbImage, OcrError> {
    let pixels = PixelRegion::from_normalized(region, frame.width(), frame.height());
    let pixel_count = usize::try_from(pixels.width())
        .ok()
        .and_then(|width| {
            usize::try_from(pixels.height())
                .ok()
                .and_then(|height| width.checked_mul(height))
        })
        .ok_or_else(|| OcrError::InvalidFrame("crop dimensions overflow".into()))?;
    let mut rgb = Vec::with_capacity(
        pixel_count
            .checked_mul(3)
            .ok_or_else(|| OcrError::InvalidFrame("crop byte length overflow".into()))?,
    );
    let bytes_per_pixel = frame.format().bytes_per_pixel();
    for y in pixels.y()..pixels.y() + pixels.height() {
        for x in pixels.x()..pixels.x() + pixels.width() {
            let offset = y as usize * frame.stride() + x as usize * bytes_per_pixel;
            let source = frame
                .data()
                .get(offset..offset + bytes_per_pixel)
                .ok_or_else(|| OcrError::InvalidFrame("crop exceeds frame data".into()))?;
            let channels = match frame.format() {
                PixelFormat::Bgra8888 | PixelFormat::Bgrx8888 | PixelFormat::Bgr888 => {
                    [source[2], source[1], source[0]]
                }
                PixelFormat::Rgba8888 | PixelFormat::Rgbx8888 | PixelFormat::Rgb888 => {
                    [source[0], source[1], source[2]]
                }
            };
            rgb.extend_from_slice(&channels);
        }
    }
    RgbImage::from_raw(pixels.width(), pixels.height(), rgb)
        .ok_or_else(|| OcrError::InvalidFrame("invalid RGB crop length".into()))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use gla_capture::{CapturedFrame, FrameSequence, PixelFormat};
    use gla_domain::NormalizedRegion;

    use super::{encode_region_png, frame_region_to_rgb};

    #[test]
    fn region_crop_converts_bgra_and_ignores_stride_padding() {
        let frame = CapturedFrame::new(
            FrameSequence::new(1),
            4,
            2,
            20,
            PixelFormat::Bgra8888,
            Arc::<[u8]>::from([
                0, 0, 0, 255, 0, 0, 0, 255, 0, 0, 255, 255, 0, 255, 0, 255, 9, 9, 9, 9, 0, 0, 0,
                255, 0, 0, 0, 255, 255, 0, 0, 255, 255, 255, 255, 255, 8, 8, 8, 8,
            ]),
        )
        .unwrap();
        let region = NormalizedRegion::new(0.5, 0.0, 0.5, 1.0).unwrap();

        let crop = frame_region_to_rgb(&frame, region).unwrap();

        assert_eq!(crop.dimensions(), (2, 2));
        assert_eq!(crop.get_pixel(0, 0).0, [255, 0, 0]);
        assert_eq!(crop.get_pixel(1, 0).0, [0, 255, 0]);
        assert_eq!(crop.get_pixel(0, 1).0, [0, 0, 255]);
        assert_eq!(crop.get_pixel(1, 1).0, [255, 255, 255]);
    }

    #[test]
    fn preview_is_aspect_fit_png_with_bounded_dimensions() {
        let frame = CapturedFrame::new(
            FrameSequence::new(1),
            4,
            2,
            16,
            PixelFormat::Bgra8888,
            Arc::<[u8]>::from(vec![128; 32]),
        )
        .unwrap();

        let preview = super::encode_preview_png(&frame, 2, 2).unwrap();

        assert_eq!((preview.width, preview.height), (2, 1));
        let decoded =
            image::load_from_memory_with_format(&preview.png_bytes, image::ImageFormat::Png)
                .unwrap();
        assert_eq!(decoded.width(), 2);
        assert_eq!(decoded.height(), 1);
    }

    #[test]
    fn retained_png_contains_only_the_selected_dialogue_region() {
        let frame = CapturedFrame::new(
            FrameSequence::new(1),
            4,
            2,
            16,
            PixelFormat::Bgra8888,
            Arc::<[u8]>::from(vec![128; 32]),
        )
        .unwrap();
        let region = NormalizedRegion::new(0.5, 0.0, 0.5, 1.0).unwrap();

        let crop = encode_region_png(&frame, region).unwrap();

        assert_eq!((crop.width, crop.height), (2, 2));
        let decoded =
            image::load_from_memory_with_format(&crop.png_bytes, image::ImageFormat::Png).unwrap();
        assert_eq!((decoded.width(), decoded.height()), (2, 2));
    }
}
