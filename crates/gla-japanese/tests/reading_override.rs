use gla_domain::{
    AnalysisRunId, TextRange, Timestamp, Token, TokenId, UserReadingOverride, UserReadingOverrideId,
};
use gla_japanese::apply_reading_override;

fn token() -> Token {
    Token::new(
        TokenId::new(),
        AnalysisRunId::new(),
        0,
        "今日".into(),
        "今日".into(),
        Some("コンニチ".into()),
        Some("こんにち".into()),
        vec!["名詞".into()],
        None,
        TextRange::new(0, "今日".len()).unwrap(),
        vec![],
        true,
    )
    .unwrap()
}

#[test]
fn lemma_specific_override_wins_over_global_and_rebuilds_furigana() {
    let global = UserReadingOverride::new(
        UserReadingOverrideId::new(),
        "今日".into(),
        None,
        "こんにち".into(),
        Timestamp::now(),
    )
    .unwrap();
    let specific = UserReadingOverride::new(
        UserReadingOverrideId::new(),
        "今日".into(),
        Some("今日".into()),
        "きょう".into(),
        Timestamp::now(),
    )
    .unwrap();

    let updated = apply_reading_override(&token(), &[global, specific]).unwrap();
    assert_eq!(updated.reading_hiragana(), Some("きょう"));
    assert_eq!(updated.reading_katakana(), None);
    assert_eq!(updated.furigana_segments()[0].reading(), Some("きょう"));
    assert!(updated.alignment_uncertain());
}

#[test]
fn non_matching_override_leaves_the_token_unchanged() {
    let original = token();
    let unrelated = UserReadingOverride::new(
        UserReadingOverrideId::new(),
        "明日".into(),
        None,
        "あした".into(),
        Timestamp::now(),
    )
    .unwrap();
    assert_eq!(
        apply_reading_override(&original, &[unrelated]).unwrap(),
        original
    );
}
