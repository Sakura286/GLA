"""Phase 1B-R frozen scoring implementation.

Metrics (all computed on content-normalized text unless noted):
- Content micro CER: corpus-level sum(levenshtein) / sum(gold content chars)
- Content-exact sentence accuracy: global alignment → edit attribution to sentence spans
- Class-normalized punctuation micro F1: punctuation event stream comparison

Content normalization: NFKC → strip whitespace/UI glyphs → collapse dash runs
→ strip punctuation (ー is CONTENT, not punctuation).

Version: PUNCT_TABLE_VERSION (increment when punctuation class table changes).
"""
import unicodedata

# ── Versioned punctuation class table ──

PUNCT_TABLE_VERSION = 2
# v2 (2026-07-16): curly quotes (“ ” ‘ ’) and wave dash 〜 (U+301C) added.
# NFKC leaves all five unchanged, and postprocess emits 〜 (from ~) and ”
# (replacement-character recovery), so v1 silently scored them as content.

# Character → class name. Applied AFTER NFKC normalization, so only include
# characters that survive NFKC. Fullwidth ASCII (！→!, ？→?, ，→,, ：→:, ；→;,
# ．→.) are handled by NFKC and should NOT be listed here.
# Open/close roles are preserved in the class name.
_PUNCT_MAP: dict[str, str] = {
    # Japanese comma / fullstop (NFKC does NOT convert these)
    "、": "comma_ja",
    ",": "comma_ascii",
    "。": "fullstop_ja",
    ".": "fullstop_ascii",
    # Question / exclamation (after NFKC: ？→?, ！→!)
    "?": "question_ascii",
    "!": "exclamation_ascii",
    # Ellipsis (runs collapsed in event extraction)
    "…": "ellipsis",
    # Dash / bar / wave-dash variants (runs collapsed; NOT ー)
    "―": "dash",
    "—": "dash",
    "─": "dash",
    "–": "dash",
    "‐": "dash",
    "−": "dash",
    "~": "wave",
    "〜": "wave",
    # Japanese quotes (NFKC does NOT convert these)
    "「": "quote_open_ja",
    "」": "quote_close_ja",
    "『": "quote_open_ja_double",
    "』": "quote_close_ja_double",
    # ASCII quotes / brackets
    '"': "quote_ascii_dq",
    "'": "quote_ascii_sq",
    # Curly quotes (gold uses “ ”; postprocess recovers meikiocr U+FFFD as ”)
    "“": "quote_open_dq",
    "”": "quote_close_dq",
    "‘": "quote_open_sq",
    "’": "quote_close_sq",
    "(": "bracket_open_ascii",
    ")": "bracket_close_ascii",
    "[": "bracket_open_square",
    "]": "bracket_close_square",
    "{": "bracket_open_curly",
    "}": "bracket_close_curly",
    "<": "bracket_open_angle",
    ">": "bracket_close_angle",
    "《": "bracket_open_double_angle",
    "》": "bracket_close_double_angle",
    "〈": "bracket_open_angle",
    "〉": "bracket_close_angle",
    "【": "bracket_open_lenticular",
    "】": "bracket_close_lenticular",
    # Middle dot / colon / semicolon
    "・": "middot",
    ":": "colon_ascii",
    ";": "semicolon_ascii",
}

# Characters classified as punctuation (for content normalization removal)
PUNCT_CHARS = set(_PUNCT_MAP.keys())

# Dash variants for run collapsing
_DASH_CHARS = set("―—─–‐−")

# UI glyphs (continue-arrow / page-advance icons)
_UI_GLYPHS = set("⬇▼▽≡☰↓")


def punct_class_name(ch: str) -> str | None:
    """Return the punctuation class name for a character, or None if not punctuation."""
    return _PUNCT_MAP.get(ch)


# ── Content normalization ──


def content_normalize(s: str) -> str:
    """NFKC → strip whitespace/UI → collapse dash runs → strip punctuation.

    ー (katakana-hiragana prolonged sound mark) is a CONTENT character and
    is never removed by this function.
    """
    s = unicodedata.normalize("NFKC", s)
    # Strip whitespace and UI glyphs
    s = "".join(ch for ch in s if not ch.isspace() and ch not in _UI_GLYPHS)
    # Collapse dash runs to single ―
    out = []
    for ch in s:
        mapped = "―" if ch in _DASH_CHARS else ch
        if mapped == "―" and out and out[-1] == "―":
            continue
        out.append(mapped)
    s = "".join(out)
    # Strip punctuation (but NOT ー)
    return "".join(ch for ch in s if ch not in PUNCT_CHARS)


def content_chars(s: str) -> str:
    """Return content-normalized string. Alias for clarity in metric code."""
    return content_normalize(s)


# ── Punctuation event stream ──


def punct_event_stream(s: str) -> list[str]:
    """Extract class-normalized punctuation events from text.

    Ellipsis and dash runs each produce a single event.
    NFKC converts … (U+2026) to ... (three periods); three+ consecutive
    periods are treated as a single ellipsis event.
    """
    s = unicodedata.normalize("NFKC", s)
    events: list[str] = []
    prev_class: str | None = None
    period_run = 0
    for ch in s:
        # Track consecutive periods for ellipsis detection
        if ch == ".":
            period_run += 1
            continue
        # Flush period run: 3+ periods = one ellipsis, 1-2 = individual fullstops
        if period_run > 0:
            if period_run >= 3:
                events.append("ellipsis")
            else:
                events.extend(["fullstop_ascii"] * period_run)
            period_run = 0
            prev_class = None  # reset after flush
        cls = _PUNCT_MAP.get(ch)
        if cls is None:
            prev_class = None
            continue
        # Collapse runs: consecutive dashes → one "dash"
        if cls == "dash" and cls == prev_class:
            continue
        events.append(cls)
        prev_class = cls
    # Flush trailing period run
    if period_run > 0:
        if period_run >= 3:
            events.append("ellipsis")
        else:
            events.extend(["fullstop_ascii"] * period_run)
    return events


# ── Levenshtein ──


def levenshtein(a: str, b: str) -> int:
    """Standard Levenshtein edit distance."""
    if len(a) < len(b):
        a, b = b, a
    prev = list(range(len(b) + 1))
    for i, ca in enumerate(a, 1):
        cur = [i]
        for j, cb in enumerate(b, 1):
            cur.append(min(prev[j] + 1, cur[j - 1] + 1, prev[j - 1] + (ca != cb)))
        prev = cur
    return prev[-1]


# ── Needleman-Wunsch alignment ──


def needleman_wunsch(a: str, b: str) -> list[tuple[int | None, int | None]]:
    """Global alignment returning list of (a_idx, b_idx) pairs.

    None means a gap in that sequence.
    """
    n, m = len(a), len(b)
    # dp[i][j] = score
    dp = [[0] * (m + 1) for _ in range(n + 1)]
    for i in range(n + 1):
        dp[i][0] = -i
    for j in range(m + 1):
        dp[0][j] = -j
    for i in range(1, n + 1):
        for j in range(1, m + 1):
            match = dp[i - 1][j - 1] + (1 if a[i - 1] == b[j - 1] else -1)
            gap_a = dp[i - 1][j] - 1
            gap_b = dp[i][j - 1] - 1
            dp[i][j] = max(match, gap_a, gap_b)

    # Traceback
    align: list[tuple[int | None, int | None]] = []
    i, j = n, m
    while i > 0 or j > 0:
        if i > 0 and j > 0:
            score = dp[i][j]
            match_score = dp[i - 1][j - 1] + (1 if a[i - 1] == b[j - 1] else -1)
            if score == match_score:
                align.append((i - 1, j - 1))
                i -= 1
                j -= 1
                continue
        if i > 0 and dp[i][j] == dp[i - 1][j] - 1:
            align.append((i - 1, None))
            i -= 1
        else:
            align.append((None, j - 1))
            j -= 1
    align.reverse()
    return align


# ── Content micro CER ──


def content_micro_cer(
    gold: dict[str, str], cand: dict[str, str]
) -> tuple[float, int]:
    """Corpus-level content micro CER.

    Returns (cer, total_gold_content_chars).
    Frames where gold normalizes to empty are excluded from the denominator.
    """
    total_dist = 0
    total_chars = 0
    for fid in gold:
        g = content_normalize(gold[fid])
        c = content_normalize(cand.get(fid, ""))
        if not g:
            continue  # punct-only frame excluded
        total_dist += levenshtein(g, c)
        total_chars += len(g)
    cer = total_dist / max(1, total_chars)
    return cer, total_chars


# ── Content-exact sentence accuracy ──


def sentence_accuracy(
    gold_text: str,
    cand_text: str,
    sentence_spans: list[tuple[int, int]],
) -> tuple[int, int]:
    """Content-exact sentence accuracy via global alignment + span attribution.

    Args:
        gold_text: raw gold text (will be content-normalized)
        cand_text: candidate output (will be content-normalized)
        sentence_spans: list of (offset, length) in the content-normalized gold text

    Returns:
        (passed_count, total_count) where total excludes punct-only sentences.
    """
    g = content_normalize(gold_text)
    c = content_normalize(cand_text)

    align = needleman_wunsch(g, c)

    # For each gold position, determine if it's a substitution/deletion
    gold_has_error = [False] * len(g)
    cand_insertions_by_gold_pos: list[bool] = [False] * len(g)

    # Track the last seen gold position for insertion attribution
    last_gold_pos = -1
    for ai, bi in align:
        if ai is not None and bi is not None:
            if g[ai] != c[bi]:
                gold_has_error[ai] = True
            last_gold_pos = ai
        elif ai is not None:
            # deletion in candidate
            gold_has_error[ai] = True
            last_gold_pos = ai
        elif bi is not None:
            # insertion in candidate — attribute to nearest gold position
            if last_gold_pos >= 0:
                cand_insertions_by_gold_pos[last_gold_pos] = True

    # Evaluate each sentence span
    passed = 0
    total = 0
    for offset, length in sentence_spans:
        span_g = g[offset : offset + length]
        if not span_g:
            continue  # punct-only sentence excluded
        total += 1
        has_error = any(gold_has_error[offset + i] for i in range(length))
        has_insertion = any(
            cand_insertions_by_gold_pos[offset + i] for i in range(length)
        )
        if not has_error and not has_insertion:
            passed += 1
    return passed, total


# ── Punctuation micro F1 ──


def _lcs_length(a: list[str], b: list[str]) -> int:
    """Length of the longest common subsequence of two event lists."""
    if len(a) < len(b):
        a, b = b, a
    prev = [0] * (len(b) + 1)
    for x in a:
        cur = [0]
        for j, y in enumerate(b, 1):
            cur.append(prev[j - 1] + 1 if x == y else max(prev[j], cur[j - 1]))
        prev = cur
    return prev[-1]


def _punct_counts(gold_text: str, cand_text: str) -> tuple[int, int, int]:
    """Return (tp, fp, fn) for one text pair.

    tp = order-preserving maximum matching (LCS) of the two event streams;
    an insertion or swap costs only itself, never the following matches.
    """
    g_events = punct_event_stream(gold_text)
    c_events = punct_event_stream(cand_text)
    tp = _lcs_length(g_events, c_events)
    return tp, len(c_events) - tp, len(g_events) - tp


def _prf(tp: int, fp: int, fn: int) -> tuple[float, float, float]:
    if tp + fp + fn == 0:
        return 1.0, 1.0, 1.0
    precision = tp / max(1, tp + fp)
    recall = tp / max(1, tp + fn)
    f1 = (
        2 * precision * recall / (precision + recall)
        if (precision + recall) > 0
        else 0.0
    )
    return precision, recall, f1


def punct_micro_f1(
    gold_text: str, cand_text: str
) -> tuple[float, float, float]:
    """Class-normalized punctuation micro F1 for one text pair.

    Returns (precision, recall, F1).
    If both streams are empty, returns (1.0, 1.0, 1.0).
    """
    return _prf(*_punct_counts(gold_text, cand_text))


def punct_micro_f1_corpus(
    gold: dict[str, str], cand: dict[str, str]
) -> tuple[float, float, float]:
    """Corpus-level punctuation micro F1: per-frame counts summed.

    Matching within each frame only — concatenating the corpus into one
    stream would let events from different frames match each other.
    """
    tp = fp = fn = 0
    for fid in gold:
        t, p, n = _punct_counts(gold[fid], cand.get(fid, ""))
        tp += t
        fp += p
        fn += n
    return _prf(tp, fp, fn)
