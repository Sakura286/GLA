"""Unit tests for Phase 1B-R scoring implementation.

Tests cover:
- Content normalization (ー as content, punctuation removal, NFKC, dash collapse)
- Punctuation class table and event extraction
- Content micro CER (corpus-level)
- Content-exact sentence accuracy (global alignment + sentence span attribution)
- Class-normalized punctuation micro F1
"""
import pytest

from scoring import (
    PUNCT_TABLE_VERSION,
    content_chars,
    content_micro_cer,
    content_normalize,
    levenshtein,
    punct_class_name,
    punct_event_stream,
    punct_micro_f1,
    punct_micro_f1_corpus,
    sentence_accuracy,
)


# ── Content normalization ──


class TestContentNormalize:
    def test_nfkc_normalization(self):
        # Fullwidth A -> ASCII A
        assert content_normalize("Ａ") == "A"

    def test_strip_whitespace(self):
        assert content_normalize("あ い　う") == "あいう"

    def test_strip_ui_glyphs(self):
        assert content_normalize("▼テスト⬇") == "テスト"

    def test_keep_prolonged_sound_mark(self):
        """ー (katakana-hiragana prolonged sound mark) is content, not punctuation."""
        assert content_normalize("ゲームー") == "ゲームー"

    def test_remove_punctuation(self):
        assert content_normalize("「こんにちは。」") == "こんにちは"

    def test_cjk_punctuation_removed(self):
        assert content_normalize("あ、い。う！") == "あいう"

    def test_ascii_punctuation_removed(self):
        assert content_normalize("Hello, world!") == "Helloworld"

    def test_dash_run_collapsed(self):
        """Consecutive dash variants collapse to single ― before punct removal."""
        # Dashes are punctuation, so they get removed after collapse
        assert content_normalize("―――") == ""
        # But dash in content context
        assert content_normalize("あ―――い") == "あい"

    def test_dash_variant_normalization(self):
        """All dash variants normalize to same form before removal."""
        # ―—─–‐− are all dashes, get collapsed then removed
        for d in "―—─–‐−":
            result = content_normalize(f"あ{d}い")
            assert result == "あい", f"dash variant {d!r} not handled"

    def test_keep_kanji_hiragana_katakana(self):
        assert content_normalize("漢字とひらがなとカタカナ") == "漢字とひらがなとカタカナ"

    def test_keep_iteration_marks(self):
        assert content_normalize("々〻") == "々〻"

    def test_empty_after_punct_only(self):
        """Punctuation-only text normalizes to empty."""
        assert content_normalize("。「」！？") == ""

    def test_preserves_ideographic_comma_in_content(self):
        """After punct removal, content chars survive."""
        assert content_normalize("あ、い。") == "あい"


# ── Punctuation class table ──


class TestPunctClassTable:
    def test_version_exists(self):
        assert isinstance(PUNCT_TABLE_VERSION, int)
        assert PUNCT_TABLE_VERSION >= 1

    def test_class_name_known_punct(self):
        assert punct_class_name("。") == "fullstop_ja"
        assert punct_class_name(",") == "comma_ascii"
        assert punct_class_name("、") == "comma_ja"
        # After NFKC, fullwidth ！→ ! which maps to exclamation_ascii
        assert punct_class_name("!") == "exclamation_ascii"
        assert punct_class_name("?") == "question_ascii"

    def test_class_name_ellipsis(self):
        assert punct_class_name("…") == "ellipsis"
        # ・・・ (katakana middle dots) are middot, not ellipsis
        assert punct_class_name("・") == "middot"

    def test_class_name_dash(self):
        assert punct_class_name("―") == "dash"
        assert punct_class_name("—") == "dash"

    def test_class_name_quotes(self):
        assert punct_class_name("「") == "quote_open_ja"
        assert punct_class_name("」") == "quote_close_ja"
        assert punct_class_name("『") == "quote_open_ja_double"
        assert punct_class_name("』") == "quote_close_ja_double"

    def test_class_name_kaomoji_not_punct(self):
        """ー is NOT punctuation."""
        assert punct_class_name("ー") is None

    def test_class_name_unknown(self):
        assert punct_class_name("漢") is None


# ── Punctuation event stream ──


class TestPunctEventStream:
    def test_basic_stream(self):
        # After NFKC: ！→ ! (exclamation_ascii), 。 unchanged, 、 unchanged
        events = list(punct_event_stream("あ。い、う！"))
        assert events == ["fullstop_ja", "comma_ja", "exclamation_ascii"]

    def test_ellipsis_run_as_one_event(self):
        # Use actual ellipsis character … (U+2026)
        events = list(punct_event_stream("あ…い"))
        assert events == ["ellipsis"]

    def test_ellipsis_triple_dots_run(self):
        # Three consecutive … collapse to one event
        events = list(punct_event_stream("あ………い"))
        assert events == ["ellipsis"]

    def test_dash_run_as_one_event(self):
        events = list(punct_event_stream("あ―――い"))
        assert events == ["dash"]

    def test_no_punct_returns_empty(self):
        events = list(punct_event_stream("あいう"))
        assert events == []

    def test_mixed_punct(self):
        # After NFKC: ？→ ? (question_ascii)
        events = list(punct_event_stream("「あ。」い？"))
        assert events == [
            "quote_open_ja",
            "fullstop_ja",
            "quote_close_ja",
            "question_ascii",
        ]


# ── Levenshtein ──


class TestLevenshtein:
    def test_identical(self):
        assert levenshtein("abc", "abc") == 0

    def test_empty(self):
        assert levenshtein("", "") == 0

    def test_insertion(self):
        assert levenshtein("abc", "abcd") == 1

    def test_deletion(self):
        assert levenshtein("abcd", "abc") == 1

    def test_substitution(self):
        assert levenshtein("abc", "axc") == 1

    def test_symmetric(self):
        assert levenshtein("abc", "xyz") == levenshtein("xyz", "abc")


# ── Content micro CER ──


class TestContentMicroCER:
    def test_perfect_match(self):
        gold = {"f1": "こんにちは"}
        cand = {"f1": "こんにちは"}
        cer, total_chars = content_micro_cer(gold, cand)
        assert cer == 0.0
        assert total_chars == 5

    def test_one_error(self):
        gold = {"f1": "こんにちは"}
        cand = {"f1": "こんいちは"}  # swap に and い
        cer, total_chars = content_micro_cer(gold, cand)
        assert total_chars == 5
        # levenshtein("こんにちは", "こんいちは") = 2 (swap)
        assert cer > 0.0

    def test_corpus_level_micro(self):
        """Micro CER sums edits and chars across all frames."""
        gold = {"f1": "あいう", "f2": "かきく"}
        cand = {"f1": "あいう", "f2": "かxく"}  # 1 sub in f2
        cer, total_chars = content_micro_cer(gold, cand)
        assert total_chars == 6
        # edits = 0 + 1 = 1, chars = 3 + 3 = 6
        assert abs(cer - 1 / 6) < 1e-9

    def test_punct_only_frame_excluded(self):
        """Frames that are punctuation-only (empty after content norm) excluded from denominator."""
        gold = {"f1": "。！？", "f2": "あいう"}
        cand = {"f1": "。？！", "f2": "あいう"}
        cer, total_chars = content_micro_cer(gold, cand)
        assert total_chars == 3  # only f2 contributes
        assert cer == 0.0

    def test_empty_candidate(self):
        gold = {"f1": "あいう"}
        cand = {"f1": ""}
        cer, total_chars = content_micro_cer(gold, cand)
        assert total_chars == 3
        assert abs(cer - 1.0) < 1e-9


# ── Content-exact sentence accuracy ──


class TestSentenceAccuracy:
    def test_perfect_match(self):
        gold_text = "こんにちは。さようなら。"
        cand_text = "こんにちは。さようなら。"
        # After content norm: "こんにちはさようなら" (10 chars)
        # Sentence spans are (offset, length) in content-normalized coordinates
        spans = [(0, 5), (5, 5)]
        passed, total = sentence_accuracy(gold_text, cand_text, spans)
        assert total == 2
        assert passed == 2

    def test_one_sentence_fails(self):
        gold_text = "こんにちは。さようなら。"
        cand_text = "こんにちは。さようら。"  # error in second sentence
        spans = [(0, 5), (5, 5)]
        passed, total = sentence_accuracy(gold_text, cand_text, spans)
        assert total == 2
        assert passed == 1

    def test_punct_only_sentence_excluded(self):
        """Punctuation-only sentences (empty after content norm) excluded."""
        gold_text = "。こんにちは。"
        cand_text = "。こんにちは。"
        # After content norm: "こんにちは" (5 chars)
        # First sentence "。" normalizes to empty → excluded
        # Second sentence "こんにちは" → offset 0, length 5 in normalized text
        spans = [(0, 0), (0, 5)]  # first span is empty (punct-only)
        passed, total = sentence_accuracy(gold_text, cand_text, spans)
        assert total == 1  # only second sentence counts
        assert passed == 1

    def test_insertion_counts_as_fail(self):
        gold_text = "こんにちは。"
        cand_text = "こんにちは。あ"  # extra content inserted
        spans = [(0, 5)]
        passed, total = sentence_accuracy(gold_text, cand_text, spans)
        assert total == 1
        assert passed == 0


# ── Punctuation micro F1 ──


class TestPunctMicroF1:
    def test_perfect_match(self):
        gold = "あ。い。"
        cand = "あ。い。"
        p, r, f1 = punct_micro_f1(gold, cand)
        assert p == 1.0
        assert r == 1.0
        assert f1 == 1.0

    def test_missing_punct(self):
        gold = "あ。い。"
        cand = "あい。"  # missing first 。
        p, r, f1 = punct_micro_f1(gold, cand)
        assert r < 1.0  # recall drops
        assert p == 1.0  # precision ok

    def test_extra_punct(self):
        gold = "あ。い"
        cand = "あ。い。"  # extra 。
        p, r, f1 = punct_micro_f1(gold, cand)
        assert p < 1.0  # precision drops
        assert r == 1.0  # recall ok

    def test_substitution(self):
        gold = "あ。い。"
        cand = "あ！い！"  # wrong punct class
        p, r, f1 = punct_micro_f1(gold, cand)
        assert f1 < 1.0

    def test_no_punct(self):
        gold = "あいう"
        cand = "あいう"
        p, r, f1 = punct_micro_f1(gold, cand)
        # No events -> perfect by convention
        assert f1 == 1.0

    def test_ellipsis_run_as_one(self):
        gold = "あ…い"
        cand = "あ…い"  # same ellipsis
        p, r, f1 = punct_micro_f1(gold, cand)
        # Both have one "ellipsis" event
        assert f1 == 1.0

    def test_ellipsis_different_forms(self):
        # Single … vs triple …… — both collapse to one "ellipsis" event
        gold = "あ………い"
        cand = "あ…い"
        p, r, f1 = punct_micro_f1(gold, cand)
        assert f1 == 1.0


# ── Regression: greedy matcher bugs (fixed by LCS matching) ──


class TestPunctF1Alignment:
    def test_leading_insertion_keeps_partial_credit(self):
        """One spurious event at the start must not zero out the frame."""
        gold = "「こんにちは。」"
        cand = "・「こんにちは。」"
        p, r, f1 = punct_micro_f1(gold, cand)
        assert r == 1.0
        assert p == pytest.approx(3 / 4)

    def test_mid_insertion_keeps_following_matches(self):
        gold = "あ、い。"
        cand = "あ、・い。"
        p, r, f1 = punct_micro_f1(gold, cand)
        assert r == 1.0
        assert p == pytest.approx(2 / 3)

    def test_out_of_order_matches_use_lcs(self):
        # Swapped events: only one can match while preserving order.
        gold = "あ。い、う"
        cand = "あ、い。う"
        p, r, f1 = punct_micro_f1(gold, cand)
        assert p == pytest.approx(1 / 2)
        assert r == pytest.approx(1 / 2)


# ── Punct table v2: postprocess canonical forms are punctuation ──


class TestPunctTableV2:
    def test_wave_dash_is_punctuation(self):
        assert punct_class_name("〜") == "wave"

    def test_curly_double_quotes_are_punctuation(self):
        assert punct_class_name("“") == "quote_open_dq"
        assert punct_class_name("”") == "quote_close_dq"

    def test_curly_single_quotes_are_punctuation(self):
        assert punct_class_name("‘") == "quote_open_sq"
        assert punct_class_name("’") == "quote_close_sq"

    def test_content_normalize_strips_v2_punctuation(self):
        assert content_normalize("あ“い”う〜") == "あいう"

    def test_curly_quotes_produce_events(self):
        assert punct_event_stream("“あ”") == ["quote_open_dq", "quote_close_dq"]


# ── Corpus punctuation F1: per-frame micro sums, no cross-frame matches ──


class TestPunctMicroF1Corpus:
    def test_no_cross_frame_matching(self):
        # Concatenating frames would let 。 in frame a match 。 in frame b.
        gold = {"a": "あ。", "b": "い、"}
        cand = {"a": "あ、", "b": "い。"}
        p, r, f1 = punct_micro_f1_corpus(gold, cand)
        assert f1 == 0.0

    def test_missing_candidate_frame_counts_as_misses(self):
        gold = {"a": "あ。", "b": "い、"}
        cand = {"a": "あ。"}
        p, r, f1 = punct_micro_f1_corpus(gold, cand)
        assert r == pytest.approx(1 / 2)
        assert p == 1.0

    def test_empty_corpus_is_perfect(self):
        p, r, f1 = punct_micro_f1_corpus({"a": "あいう"}, {"a": "あいう"})
        assert (p, r, f1) == (1.0, 1.0, 1.0)
