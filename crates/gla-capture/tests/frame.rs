use gla_capture::{CapturedFrame, FrameError, FrameSequence, PixelFormat};

#[test]
fn frame_rejects_invalid_geometry_stride_and_length() {
    assert_eq!(
        CapturedFrame::new(
            FrameSequence::new(1),
            0,
            1,
            4,
            PixelFormat::Bgra8888,
            vec![0; 4]
        )
        .unwrap_err(),
        FrameError::InvalidDimensions
    );
    assert_eq!(
        CapturedFrame::new(
            FrameSequence::new(1),
            2,
            1,
            7,
            PixelFormat::Bgra8888,
            vec![0; 8]
        )
        .unwrap_err(),
        FrameError::InvalidStride
    );
    assert_eq!(
        CapturedFrame::new(
            FrameSequence::new(1),
            2,
            2,
            8,
            PixelFormat::Bgra8888,
            vec![0; 15]
        )
        .unwrap_err(),
        FrameError::TruncatedData
    );
}

#[test]
fn frame_preserves_row_padding_and_reads_luma_from_packed_pixels() {
    let frame = CapturedFrame::new(
        FrameSequence::new(9),
        2,
        2,
        12,
        PixelFormat::Bgra8888,
        vec![
            0, 0, 255, 255, 255, 255, 255, 255, 7, 7, 7, 7, 255, 0, 0, 255, 0, 255, 0, 255, 8, 8,
            8, 8,
        ],
    )
    .unwrap();

    assert_eq!(frame.sequence().get(), 9);
    assert_eq!((frame.width(), frame.height(), frame.stride()), (2, 2, 12));
    assert_eq!(frame.format(), PixelFormat::Bgra8888);
    assert_eq!(frame.luma_at(0, 0), Some(76));
    assert_eq!(frame.luma_at(1, 0), Some(255));
    assert_eq!(frame.luma_at(0, 1), Some(29));
    assert_eq!(frame.luma_at(1, 1), Some(150));
    assert_eq!(frame.luma_at(2, 0), None);
}
