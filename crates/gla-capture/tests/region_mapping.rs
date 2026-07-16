use gla_capture::PixelRegion;
use gla_domain::NormalizedRegion;

#[test]
fn normalized_region_covers_fractional_edge_pixels_after_resize() {
    let normalized = NormalizedRegion::new(0.1, 0.2, 0.55, 0.45).unwrap();

    let pixels = PixelRegion::from_normalized(normalized, 1919, 1079);

    assert_eq!(pixels.x(), 191);
    assert_eq!(pixels.y(), 215);
    assert_eq!(pixels.width(), 1057);
    assert_eq!(pixels.height(), 487);
}

#[test]
fn full_normalized_region_maps_to_the_entire_frame() {
    let normalized = NormalizedRegion::new(0.0, 0.0, 1.0, 1.0).unwrap();
    let pixels = PixelRegion::from_normalized(normalized, 2560, 1440);

    assert_eq!(
        (pixels.x(), pixels.y(), pixels.width(), pixels.height()),
        (0, 0, 2560, 1440)
    );
}
