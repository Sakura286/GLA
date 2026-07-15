"""Tests for the rescore tool's v1→v2 sentence-span remapping."""
from rescore import content_normalize_v1, remap_spans_v1_to_current

from scoring import content_normalize


class TestContentNormalizeV1:
    def test_keeps_v2_punct_as_content(self):
        # Under scoring v1, curly quotes and 〜 were content characters.
        assert content_normalize_v1("あ“い”う〜。") == "あ“い”う〜"

    def test_matches_current_for_v1_punct(self):
        s = "「こんにちは、世界。」…"
        assert content_normalize_v1(s) == content_normalize(s)


class TestRemapSpans:
    def test_span_shrinks_by_removed_quotes(self):
        gold = "あ“い”う。かき。"
        # v1 content: あ“い”うかき (len 7); two v1 sentences
        v1_spans = [(0, 5), (5, 2)]
        new = remap_spans_v1_to_current(gold, v1_spans)
        assert new == [(0, 3), (3, 2)]
        v2 = content_normalize(gold)
        assert v2[0:3] == "あいう"
        assert v2[3:5] == "かき"

    def test_spans_without_v2_chars_unchanged(self):
        gold = "あい、うえ。かきく！"
        v1_spans = [(0, 4), (4, 3)]
        assert remap_spans_v1_to_current(gold, v1_spans) == v1_spans
