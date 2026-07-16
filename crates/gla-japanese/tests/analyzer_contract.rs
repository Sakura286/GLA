use gla_japanese::{AnalyzerDescriptor, AnalyzerError, normalize_reading};

#[test]
fn descriptor_requires_a_canonical_sha256_resource_revision() {
    assert!(matches!(
        AnalyzerDescriptor::new("vibrato".into(), "not-a-digest".into(), "config-v1".into()),
        Err(AnalyzerError::InvalidResourceRevision)
    ));
    let descriptor = AnalyzerDescriptor::new(
        "vibrato".into(),
        "82a6da70bb4a17be70f20ff44f650f9ad1d2b0b4fcb2f39c17fc797f92d0ab75".into(),
        "config-v1".into(),
    )
    .unwrap();
    assert_eq!(descriptor.engine_name(), "vibrato");
}

#[test]
fn katakana_readings_are_normalized_to_hiragana_without_touching_marks() {
    assert_eq!(normalize_reading("ゲーム・センター"), "げーむ・せんたー");
}
