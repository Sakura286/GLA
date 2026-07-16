use std::sync::Arc;

use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct FrameSequence(u64);

impl FrameSequence {
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    pub const fn get(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PixelFormat {
    Bgra8888,
    Bgrx8888,
    Rgba8888,
    Rgbx8888,
    Bgr888,
    Rgb888,
}

impl PixelFormat {
    pub const fn bytes_per_pixel(self) -> usize {
        match self {
            Self::Bgr888 | Self::Rgb888 => 3,
            Self::Bgra8888 | Self::Bgrx8888 | Self::Rgba8888 | Self::Rgbx8888 => 4,
        }
    }
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum FrameError {
    #[error("frame dimensions must be non-zero")]
    InvalidDimensions,
    #[error("frame stride is too small for its width and pixel format")]
    InvalidStride,
    #[error("frame data is shorter than stride multiplied by height")]
    TruncatedData,
}

#[derive(Debug, Clone)]
pub struct CapturedFrame {
    sequence: FrameSequence,
    width: u32,
    height: u32,
    stride: usize,
    format: PixelFormat,
    data: Arc<[u8]>,
}

impl CapturedFrame {
    pub fn new(
        sequence: FrameSequence,
        width: u32,
        height: u32,
        stride: usize,
        format: PixelFormat,
        data: impl Into<Arc<[u8]>>,
    ) -> Result<Self, FrameError> {
        if width == 0 || height == 0 {
            return Err(FrameError::InvalidDimensions);
        }
        let minimum_stride = width as usize * format.bytes_per_pixel();
        if stride < minimum_stride {
            return Err(FrameError::InvalidStride);
        }
        let data = data.into();
        let required_length = stride
            .checked_mul(height as usize)
            .ok_or(FrameError::TruncatedData)?;
        if data.len() < required_length {
            return Err(FrameError::TruncatedData);
        }
        Ok(Self {
            sequence,
            width,
            height,
            stride,
            format,
            data,
        })
    }

    pub const fn sequence(&self) -> FrameSequence {
        self.sequence
    }

    pub const fn width(&self) -> u32 {
        self.width
    }

    pub const fn height(&self) -> u32 {
        self.height
    }

    pub const fn stride(&self) -> usize {
        self.stride
    }

    pub const fn format(&self) -> PixelFormat {
        self.format
    }

    pub fn data(&self) -> &[u8] {
        &self.data
    }

    pub fn luma_at(&self, x: u32, y: u32) -> Option<u8> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let offset = y as usize * self.stride + x as usize * self.format.bytes_per_pixel();
        let pixel = self
            .data
            .get(offset..offset + self.format.bytes_per_pixel())?;
        let (red, green, blue) = match self.format {
            PixelFormat::Bgra8888 | PixelFormat::Bgrx8888 | PixelFormat::Bgr888 => {
                (pixel[2], pixel[1], pixel[0])
            }
            PixelFormat::Rgba8888 | PixelFormat::Rgbx8888 | PixelFormat::Rgb888 => {
                (pixel[0], pixel[1], pixel[2])
            }
        };
        let luma =
            (299 * u32::from(red) + 587 * u32::from(green) + 114 * u32::from(blue) + 500) / 1000;
        Some(luma as u8)
    }
}
