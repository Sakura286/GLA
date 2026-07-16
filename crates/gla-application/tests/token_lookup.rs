use gla_application::build_lookup_candidates;
use gla_dictionary::MatchKind;
use gla_domain::{AnalysisRunId, TextRange, Token, TokenId};

fn token() -> Token {
    Token::new(
        TokenId::new(),
        AnalysisRunId::new(),
        0,
        "食べた".to_owned(),
        "食べる".to_owned(),
        Some("タベタ".to_owned()),
        Some("たべた".to_owned()),
        vec!["動詞".to_owned()],
        Some("過去".to_owned()),
        TextRange::new(0, "食べた".len()).unwrap(),
        Vec::new(),
        false,
    )
    .unwrap()
}

#[test]
fn candidates_follow_surface_override_lemma_reading_and_variant_order() {
    let ordinary = build_lookup_candidates(&token(), false, &["喰べる".to_owned()]).unwrap();
    assert_eq!(
        ordinary
            .iter()
            .map(|candidate| (candidate.key(), candidate.kind()))
            .collect::<Vec<_>>(),
        vec![
            ("食べた", MatchKind::Surface),
            ("食べる", MatchKind::Lemma),
            ("たべた", MatchKind::Reading),
            ("喰べる", MatchKind::Normalized),
        ]
    );

    let overridden = build_lookup_candidates(&token(), true, &[]).unwrap();
    assert_eq!(overridden[0].kind(), MatchKind::Surface);
    assert_eq!(overridden[1].kind(), MatchKind::OverrideReading);
    assert_eq!(overridden[1].key(), "たべた");
    assert_eq!(overridden[2].kind(), MatchKind::Lemma);
    assert_eq!(overridden.len(), 3, "override reading is not queried twice");
}
