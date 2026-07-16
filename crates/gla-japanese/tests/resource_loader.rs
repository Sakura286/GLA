use gla_japanese::{AnalyzerDescriptor, AnalyzerError, VibratoAnalyzer};

#[test]
fn loader_rejects_missing_and_checksum_mismatched_resources() {
    let descriptor = AnalyzerDescriptor::new(
        "vibrato".into(),
        "82a6da70bb4a17be70f20ff44f650f9ad1d2b0b4fcb2f39c17fc797f92d0ab75".into(),
        "config-v1".into(),
    )
    .unwrap();
    assert!(matches!(
        VibratoAnalyzer::load("/definitely/missing/system.dic.zst", descriptor.clone()),
        Err(AnalyzerError::ResourceUnavailable)
    ));

    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("system.dic.zst");
    std::fs::write(&path, b"not the selected resource").unwrap();
    assert!(matches!(
        VibratoAnalyzer::load(&path, descriptor),
        Err(AnalyzerError::ChecksumMismatch)
    ));
}
