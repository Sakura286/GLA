use gla_dictionary::{ChineseNormalizationError, SimplifiedChineseConverter};

#[test]
fn pinned_t2s_conversion_is_deterministic_and_preserves_already_simplified_text() {
    let converter = SimplifiedChineseConverter::new().unwrap();
    assert_eq!(converter.convert("漢字與軟體").unwrap(), "汉字与软体");
    assert_eq!(converter.convert("汉字与软件").unwrap(), "汉字与软件");
    assert_eq!(converter.transform_id(), "opencc-1.3.1:t2s:gla-cleanup-v1");
}

#[test]
fn nul_is_rejected_without_entering_the_c_string_binding() {
    let converter = SimplifiedChineseConverter::new().unwrap();
    assert!(matches!(
        converter.convert("safe\0hidden"),
        Err(ChineseNormalizationError::NulInput)
    ));
}
