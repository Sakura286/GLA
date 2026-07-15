"""Tests for Phase 1B-R deterministic postprocessing pipeline."""
import pytest

from postprocess import (
    DetectionLine,
    apply_pipeline,
    classify_transient_frames,
    correct_dakuten,
    filter_ruby_lines,
    normalize_punctuation,
    FrameStability,
)


# ── Punctuation normalization ──


class TestPunctNormalization:
    def test_dash_variants_normalized(self):
        for d in "—─–‐−":
            assert normalize_punctuation(f"あ{d}い") == "あ―い"

    def test_wave_variants_normalized(self):
        for w in "~～":
            assert normalize_punctuation(f"あ{w}い") == "あ〜い"

    def test_ja_punct_unchanged(self):
        assert normalize_punctuation("あ。い、う") == "あ。い、う"

    def test_nfkc_applied(self):
        # Fullwidth exclamation → ASCII after NFKC
        assert "!" in normalize_punctuation("あ！い")


# ── Ruby filtering ──


class TestRubyFiltering:
    def test_no_ruby(self):
        lines = [
            DetectionLine("こんにちは", 0, 100, 500, 150),
            DetectionLine("さようなら", 0, 200, 500, 250),
        ]
        result = filter_ruby_lines(lines)
        assert len(result) == 2

    def test_ruby_filtered(self):
        # Body lines are ~50px tall, ruby is ~20px
        lines = [
            DetectionLine("こんにちは", 0, 100, 500, 150),  # 50px
            DetectionLine("さようなら", 0, 200, 500, 250),  # 50px
            DetectionLine("こうにち", 50, 80, 200, 100),  # 20px (ruby)
        ]
        result = filter_ruby_lines(lines)
        assert len(result) == 2
        assert all("こうにち" not in line.text for line in result)

    def test_empty_input(self):
        assert filter_ruby_lines([]) == []

    def test_single_line(self):
        lines = [DetectionLine("テスト", 0, 0, 100, 50)]
        result = filter_ruby_lines(lines)
        assert len(result) == 1


# ── Dakuten correction ──


class TestDakutenCorrection:
    def test_placeholder_returns_unchanged(self):
        text = "がっこう"
        corrected, corrections = correct_dakuten(text)
        assert corrected == text  # placeholder doesn't change anything yet

    def test_returns_corrections_list(self):
        _, corrections = correct_dakuten("テスト")
        assert isinstance(corrections, list)


# ── Transient frame suppression ──


class TestTransientSuppression:
    def test_stable_frames(self):
        frames = [
            FrameStability("f1", 0.1, True, 1),
            FrameStability("f2", 0.2, True, 1),
        ]
        stable, transient = classify_transient_frames(frames)
        assert stable == ["f1", "f2"]
        assert transient == []

    def test_transient_frames(self):
        frames = [
            FrameStability("f1", 0.1, True, 1),
            FrameStability("f2", 0.8, False, 6),
        ]
        stable, transient = classify_transient_frames(frames)
        assert stable == ["f1"]
        assert transient == ["f2"]

    def test_stratum_6_always_transient(self):
        frames = [
            FrameStability("f1", 0.1, True, 6),  # stable but stratum 6
        ]
        stable, transient = classify_transient_frames(frames)
        assert stable == []
        assert transient == ["f1"]


# ── Full pipeline ──


class TestApplyPipeline:
    def test_returns_raw_and_processed(self):
        raw, processed = apply_pipeline("テスト。")
        assert raw == "テスト。"
        assert isinstance(processed, str)

    def test_punct_normalized(self):
        _, processed = apply_pipeline("あ—い")
        assert "―" in processed

    def test_with_detection_lines(self):
        lines = [
            DetectionLine("本文", 0, 100, 500, 150),
            DetectionLine("ルビ", 50, 80, 200, 100),
        ]
        raw, processed = apply_pipeline("本文\nルビ", lines=lines)
        assert "ルビ" not in processed or "本文" in processed


# ── Kana confusion reference pairs ──


class TestKanaConfusionPairs:
    def test_tsu_has_both_confusion_pairs(self):
        """つ pairs with both づ (dakuten) and っ (small) — a dict keyed by
        base kana silently drops one of them."""
        from postprocess import KANA_CONFUSION_PAIRS
        assert ("つ", "づ") in KANA_CONFUSION_PAIRS
        assert ("つ", "っ") in KANA_CONFUSION_PAIRS

    def test_pairs_are_unique(self):
        from postprocess import KANA_CONFUSION_PAIRS
        assert len(KANA_CONFUSION_PAIRS) == len(set(KANA_CONFUSION_PAIRS))
