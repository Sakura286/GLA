use std::path::PathBuf;

use gla_domain::{AnalysisRunId, validate_token_sequence};
use gla_japanese::{AnalyzerDescriptor, VibratoAnalyzer};

#[test]
#[ignore = "requires the separately installed selected Vibrato IPADIC resource"]
fn selected_resource_maps_real_tokens_with_provenance_safe_ranges() {
    let path = PathBuf::from(
        std::env::var_os("GLA_VIBRATO_DICTIONARY")
            .expect("set GLA_VIBRATO_DICTIONARY to system.dic.zst"),
    );
    let descriptor = AnalyzerDescriptor::new(
        "vibrato-0.5.2".into(),
        "82a6da70bb4a17be70f20ff44f650f9ad1d2b0b4fcb2f39c17fc797f92d0ab75".into(),
        "phase5-ipadic-v1".into(),
    )
    .unwrap();
    let analyzer = VibratoAnalyzer::load(path, descriptor).unwrap();

    let text = "食べた。";
    let tokens = analyzer.analyze(AnalysisRunId::new(), text).unwrap();

    validate_token_sequence(text, &tokens).unwrap();
    assert_eq!(
        tokens
            .iter()
            .map(|token| token.surface())
            .collect::<Vec<_>>(),
        vec!["食べ", "た", "。"]
    );
    assert_eq!(tokens[0].lemma(), "食べる");
    assert_eq!(tokens[0].reading_hiragana(), Some("たべ"));
    assert_eq!(tokens[0].ordinal(), 0);
    assert_eq!(tokens[0].furigana_segments().len(), 2);
    assert_eq!(tokens[0].furigana_segments()[0].surface(), "食");
    assert_eq!(tokens[0].furigana_segments()[0].reading(), Some("た"));
    assert!(!tokens[0].alignment_uncertain());
}
