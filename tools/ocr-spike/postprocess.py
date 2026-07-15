"""Phase 1B-R deterministic postprocessing pipeline.

Components (all versioned, deterministic, preserve raw output):
1. Punctuation-class normalization
2. Detection-geometry ruby filtering
3. Dakuten/small-kana deterministic correction
4. Transient-frame suppression (diagnostic, not gating)

Each component is independently testable and versioned.
"""
from __future__ import annotations

import unicodedata
from dataclasses import dataclass

# ── Version ──

POSTPROCESS_VERSION = 1

# ── 1. Punctuation-class normalization ──

# Map NFKC-normalized punctuation variants to canonical forms.
# Applied to OCR output BEFORE content normalization.
_NORM_MAP: dict[str, str] = {
    # Dashes → canonical ―
    "—": "―",
    "─": "―",
    "–": "―",
    "‐": "―",
    "−": "―",
    # Wave variants → canonical 〜
    "~": "〜",
    "～": "〜",
    # Replacement character → closing quote (meikiocr encoding issue)
    "\ufffd": "\u201d",
    # Quotation mark normalizations (ASCII → Japanese where appropriate)
    # Keep ASCII quotes as-is for now; context-dependent
}


def normalize_punctuation(text: str) -> str:
    """Normalize punctuation variants to canonical forms.

    Applied after NFKC. Does NOT remove punctuation — only maps variants
    to the canonical form used in the punctuation class table.
    """
    text = unicodedata.normalize("NFKC", text)
    out = []
    for ch in text:
        out.append(_NORM_MAP.get(ch, ch))
    return "".join(out)


# ── 2. Detection-geometry ruby filtering ──


@dataclass
class DetectionLine:
    """A detected text line with bounding box and recognized text."""

    text: str
    x0: float
    y0: float
    x1: float
    y1: float

    @property
    def height(self) -> float:
        return self.y1 - self.y0

    @property
    def center_y(self) -> float:
        return (self.y0 + self.y1) / 2


def filter_ruby_lines(
    lines: list[DetectionLine],
    height_ratio_threshold: float = 0.6,
) -> list[DetectionLine]:
    """Filter out ruby (furigana) lines by detection-box geometry.

    Ruby text is typically rendered at a smaller font size than body text.
    Lines whose height is below `height_ratio_threshold` of the median
    body-line height are classified as ruby and removed.

    The threshold is based on image/detection geometry, NOT on whether the
    text "looks like" a reading — this is required by the protocol.

    Args:
        lines: Detected text lines with bounding boxes.
        height_ratio_threshold: Lines with height < median_height * this ratio
            are considered ruby. Default 0.6 (ruby is typically ~50% of body).

    Returns:
        Filtered list with ruby lines removed.
    """
    if not lines:
        return lines

    heights = sorted(line.height for line in lines)
    # Use median of upper 50% as body-line estimate (robust against ruby)
    upper_half = heights[len(heights) // 2 :]
    if not upper_half:
        return lines
    median_height = upper_half[len(upper_half) // 2]

    threshold = median_height * height_ratio_threshold
    return [line for line in lines if line.height >= threshold]


# ── 3. Dakuten/small-kana deterministic correction ──

# High-confidence, deterministic corrections for common OCR confusions.
# Only applied when the correction is unambiguous.
# Format: (wrong_char, correct_char, context_hint)
# context_hint is a substring that must be absent for the correction to apply
# (to avoid over-correction in valid contexts).
_DAKUTEN_CORRECTIONS: dict[str, str] = {
    # Common dakuten confusions (hiragana)
    "か": "が",  # か→が (voiced)
    "き": "ぎ",
    "く": "ぐ",
    "け": "げ",
    "こ": "ご",
    "さ": "ざ",
    "し": "じ",
    "す": "ず",
    "せ": "ぜ",
    "そ": "ぞ",
    "た": "だ",
    "つ": "づ",
    "て": "で",
    "と": "ど",
    "は": "ば",
    "ひ": "び",
    "ふ": "ぶ",
    "へ": "べ",
    "ほ": "ぼ",
    # Common small-kana confusions
    "つ": "っ",
    "う": "ぅ",
}

# Reverse: voiced → unvoiced (for cases where OCR adds dakuten)
_DAKUTEN_REVERSE: dict[str, str] = {v: k for k, v in _DAKUTEN_CORRECTIONS.items()}


def correct_dakuten(text: str, confidence_threshold: float = 0.8) -> tuple[str, list[str]]:
    """Apply deterministic dakuten/small-kana corrections.

    Only corrects when the correction is unambiguous and high-confidence.
    Returns (corrected_text, list_of_corrections_applied).
    """
    # For now, this is a placeholder — real correction needs context analysis
    # and OCR confidence scores. The protocol requires it to be deterministic,
    # versioned, and confidence-aware.
    #
    # When integrated with the benchmark CLI, this will receive per-character
    # confidence from the OCR engine and only correct low-confidence characters
    # that match known confusion patterns.
    corrections = []
    return text, corrections


# ── 4. Transient-frame suppression ──


@dataclass
class FrameStability:
    """Stability metrics for a captured frame."""

    frame_id: str
    mad_score: float  # Mean Absolute Difference from previous frame
    is_stable: bool  # Whether frame passed stability threshold
    stratum: int  # Frame stratum (6 = transition)


def classify_transient_frames(
    frames: list[FrameStability],
    mad_threshold: float = 0.6,
) -> tuple[list[str], list[str]]:
    """Classify frames as stable or transient based on stability metrics.

    This is a DIAGNOSTIC tool — it does not modify the scored output.
    Transient frames (transitions, fades) are separated for reporting only.

    Returns:
        (stable_frame_ids, transient_frame_ids)
    """
    stable = []
    transient = []
    for frame in frames:
        if frame.is_stable and frame.stratum != 6:
            stable.append(frame.frame_id)
        else:
            transient.append(frame.frame_id)
    return stable, transient


# ── Full pipeline ──


def apply_pipeline(
    raw_text: str,
    lines: list[DetectionLine] | None = None,
) -> tuple[str, str]:
    """Apply the full deterministic postprocessing pipeline.

    Args:
        raw_text: Raw OCR engine output.
        lines: Optional detection lines with bounding boxes for ruby filtering.

    Returns:
        (raw_text, processed_text) — both preserved per protocol requirement.
    """
    # Step 1: Punctuation normalization
    processed = normalize_punctuation(raw_text)

    # Step 2: Ruby filtering (if detection boxes available)
    if lines:
        filtered_lines = filter_ruby_lines(lines)
        processed = "\n".join(line.text for line in filtered_lines)
        # Re-apply punct normalization after filtering
        processed = normalize_punctuation(processed)

    # Step 3: Dakuten correction (placeholder — needs confidence data)
    processed, _ = correct_dakuten(processed)

    return raw_text, processed
