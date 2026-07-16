use gla_japanese::align_furigana;

fn view(surface: &str, reading: &str) -> (Vec<(String, Option<String>)>, bool) {
    let alignment = align_furigana(surface, reading);
    (
        alignment
            .segments()
            .iter()
            .map(|segment| {
                (
                    segment.surface().to_owned(),
                    segment.reading().map(str::to_owned),
                )
            })
            .collect(),
        alignment.uncertain(),
    )
}

#[test]
fn kana_only_tokens_do_not_get_redundant_ruby() {
    assert_eq!(
        view("ゲーム", "げーむ"),
        (vec![("ゲーム".into(), None)], false)
    );
}

#[test]
fn mixed_kanji_and_okurigana_use_verified_kana_anchors() {
    assert_eq!(
        view("お祝い", "おいわい"),
        (
            vec![
                ("お".into(), None),
                ("祝".into(), Some("いわ".into())),
                ("い".into(), None),
            ],
            false,
        )
    );
    assert_eq!(
        view("見に行きに戻る", "みにいきにもどる"),
        (
            vec![
                ("見".into(), Some("み".into())),
                ("に".into(), None),
                ("行".into(), Some("い".into())),
                ("きに".into(), None),
                ("戻".into(), Some("もど".into())),
                ("る".into(), None),
            ],
            false,
        )
    );
}

#[test]
fn ambiguous_or_impossible_alignment_keeps_only_whole_word_ruby() {
    assert_eq!(
        view("明日", "あした"),
        (vec![("明日".into(), Some("あした".into()))], true)
    );
    assert_eq!(
        view("食べる", "くう"),
        (vec![("食べる".into(), Some("くう".into()))], true)
    );
}
