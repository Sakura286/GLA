# Phase 1B — OCR feasibility Spike (Fate/stay night REMASTERED)

Status: **historical Phase 1B baseline (2026-07-15)** — the original verdict
was **conditional GO**, signed off by the user on 2026-07-15. On the same date,
the user reopened Phase 1B and approved the stricter Phase 1B-R protocol in
`docs/ocr-spike-phase1b-r-protocol.md`. This report and its original verdict
remain unchanged as historical evidence but no longer unblock Phase 2.

This report contains only sanitized aggregates. Raw frames, gold transcriptions
and per-frame OCR outputs contain copyrighted dialogue and live exclusively in
git-ignored `fixtures/ocr-local/`.

## Benchmark protocol (frozen before any model was downloaded)

- **Eval set**: 60 frames captured from the sample game (2560×1440 window,
  XDG ScreenCast portal + PipeWire), deterministically curated (scene
  clustering → per-scene equal-spaced sampling → neighbor-replacement for
  no-text frames). Gold transcriptions drafted by the assistant and proofread
  by the user before any OCR model ran.
- **Fixture-set hash**: `b257ff6c06868fd82099a45862a1e27c33052ec7f156fe0b07b6dd4f2c4eb1aa`
  (sha256 over the sorted per-crop sha256 list; full per-frame hashes in the
  git-ignored `fixtures/ocr-local/eval/manifest.json`).
- **Crop rule**: fixed engine NVL text-layout box (380,100)–(2260,1300) in raw
  window coordinates, native scale, identical for all frames; excludes all
  window chrome (title bar = rows 0–28).
- **Split**: tuning 20 / holdout 40, stratified largest-remainder allocation in
  raw-frame-sha256 order; the 61st usable frame (highest raw sha256) was
  deterministically dropped. Preprocessing/pipeline choices are compared on the
  tuning split only; each candidate gets exactly one holdout run.
- **Strata** (deterministic rules recorded in the manifest):
  ① normal narration/dialogue 26 ② bright background 2 ③ multi-line NVL block 23
  ④ dense punctuation 3 ⑤ busy background 4 ⑥ transition/semi-transparent 2.
- **Metrics**: primary CER = Levenshtein / gold length after NFKC,
  whitespace-strip, UI-glyph strip, dash-run collapse; secondary CER
  additionally removes punctuation; strict sentence accuracy = exact match
  after primary normalization; relaxed = exact match after punctuation
  removal. Latency = preprocessing + inference only, CPU only.
- **Gates (1B Go/No-Go)**: normal-dialogue (stratum ①) median CER ≤ 0.10;
  overall mean CER ≤ 0.15; relaxed sentence accuracy ≥ 60% overall and ≥ 80%
  on normal dialogue. Latency is reported (cold + warmed P50/P95) but is not
  a 1B gate.
- Known scoring factor: the remaster renders furigana ruby over some words;
  ruby is excluded from gold, so detection-based engines take insertion hits
  on ruby-bearing frames. Recorded, not compensated.

## Candidates

| Candidate | Models (all Apache-2.0, manifests in `resources/manifests/`) |
|---|---|
| `rapidocr` | PP-OCRv4 mobile det (ch) + rec (japan), ONNX, rapidocr_onnxruntime 1.4.4 |
| `manga_ocr` | kha-white/manga-ocr-base fed the whole frame crop |
| `manga_ocr_det` | PP-OCRv4 det → per-line crops → manga-ocr-base |

Reference machine: Intel i7-12700F (20 threads), CPU-only (CUDA disabled),
Linux; Python 3.11 spike venv (git-ignored `.tooling/`).

## Tuning-split comparison (20 frames, preprocessing selection)

Single repetition per frame (CER selection only; latency for orientation).
`down2` = 0.5× bicubic; `binv` = global threshold 200 + invert; `autoc` =
PIL autocontrast (cutoff 1%); `clahe` = OpenCV CLAHE (clip 3.0, 8×8).

| Engine | Preproc | mean CER | median CER ① | mean CER no-punct | relaxed acc | P50 |
|---|---|---|---|---|---|---|
| rapidocr | none | 0.2012 | 0.0745 | 0.1273 | 0.05 | 1.15s |
| rapidocr | down2 | 0.1776 | 0.0685 | 0.1102 | 0.10 | 0.55s |
| **rapidocr** | **down2_autoc** | **0.1611** | **0.0745** | **0.1248** | **0.05** | **0.51s** |
| rapidocr | down2_clahe | 0.1741 | 0.0745 | 0.1351 | 0.10 | 0.44s |
| rapidocr | binv | 0.6165 | 0.4758 | 0.5722 | 0.05 | 0.70s |
| rapidocr | binv_down2 | 0.6605 | 0.5289 | 0.6258 | 0.00 | 0.30s |
| manga_ocr (whole frame) | none | 0.8922 | 0.8954 | 0.9714 | 0.00 | 0.46s |
| **manga_ocr_det** | **none** | **0.4452** | **0.3867** | **0.4029** | **0.05** | **2.01s** |
| manga_ocr_det | binv | 0.7087 | 0.6302 | 0.7136 | 0.00 | 1.39s |

Frozen winners (bold) for the single holdout run per candidate:
`rapidocr + down2_autoc` (lowest mean CER; also improves the worst frames:
fade-in c12 1.00→0.76, bright-wall 0.66→0.57) and `manga_ocr_det + none`.

Tuning observations (sanitized):

- rapidocr errors concentrate in: two white-on-white frames (fade-in
  transition, undimmed bright wall) that dominate mean CER; dash/ellipsis
  glyph-length differences on short stylistic lines (fully forgiven by the
  no-punct metric); furigana ruby insertions (known factor, gold excludes
  ruby); sporadic dakuten/small-kana confusions (が→か, つ→っ) plus quote
  bracket drops — these keep whole-frame exact-match accuracy near zero even
  when CER is low.
- Binarization destroys the outlined semi-transparent text — the NVL overlay
  dims glyph cores below any global threshold that still removes the bright
  background.
- manga-ocr fed the whole frame hallucinates fluent unrelated Japanese (its
  processor resizes input to 224×224). Detection-assisted per-line crops are
  its intended granularity and its best configuration, but long horizontal
  NVL lines (~25:1 aspect) remain out-of-domain: aspect-destroying resize
  garbles glyphs. Tiling lines into ~3:1 chunks recovers real characters but
  introduces seam errors — still far from competitive, at higher latency.

## Holdout results (40 frames, single run per candidate, 5 warmed reps)

| Metric (gate) | rapidocr + down2_autoc | manga_ocr_det + none |
|---|---|---|
| median CER, normal dialogue ① (**≤ 0.10**) | **0.0686 ✓** | 0.380 ✗ |
| mean CER overall (**≤ 0.15**) | **0.1505 ✗** (by 0.0005) | 0.4767 ✗ |
| mean CER no-punct (report) | 0.0438 | 0.6026 |
| relaxed whole-frame accuracy (**≥ 0.60**) | 0.25 ✗ | 0.075 ✗ |
| — normal dialogue ① (**≥ 0.80**) | 0.2778 ✗ | 0.1667 ✗ |
| strict whole-frame accuracy (report) | 0.025 | 0.05 |
| engine init / cold first inference | 0.29s / 1.22s | 15.1s / 3.1s |
| warmed per-frame P50 / P95 | **0.32s / 0.84s** | 1.65s / 2.60s |

Per-stratum mean CER (rapidocr): ① 0.082 (n=18) ② 0.225 (n=1) ③ 0.139 (n=15)
④ 1.000 (n=2) ⑤ 0.045 (n=3) ⑥ 0.083 (n=1).

Error decomposition (rapidocr, sanitized):

- Both stratum-④ frames score CER 1.0 with **no-punct CER 0.0** — they are
  punctuation-only stylistic lines (long dash rules); the engine emits a
  different punctuation glyph class, zero content-character errors. These two
  frames alone push overall mean CER from ≈0.106 to 0.1505.
- Overall no-punct mean CER 0.0438: primary-CER mass is dominated by
  punctuation glyph classes (dash/ellipsis length variants, quote drops) and
  furigana-ruby insertions (known factor — gold excludes ruby by frozen rule).
- Remaining content errors: sporadic dakuten/small-kana confusions; one
  undimmed bright-wall frame (② 0.225) stays the hardest legitimate case.

### Supplementary diagnostic (explicitly NOT a frozen gate)

The frozen 整句准确率 unit is the whole frame; an NVL page holds several
sentences, so one character error zeroes a 200-character page. The product
performs per-sentence lookups. Post-hoc per-sentence relaxed accuracy
(`tools/ocr-spike/sentence_diag.py`, computed after the holdout runs, gold
sentence must appear verbatim among output sentences):

- rapidocr: 59/138 = **42.8%** overall (① 41.5%)
- manga_ocr_det: 34/138 = 24.6% overall

## Go/No-Go

Frozen decision rule: gates unmet but the gap clearly attributable and
fixable → conditional GO with named follow-ups; otherwise NO-GO.

Gate outcomes for the best candidate (rapidocr, PP-OCRv4 japan ONNX, CPU):
normal-dialogue median CER **passes** with 31% headroom; overall mean CER
misses by 0.0005 and the miss is **fully explained by punctuation-glyph-class
errors on two punctuation-only frames** (their content error rate is zero);
whole-frame exact-match accuracy misses broadly, driven by the same
punctuation classes, ruby insertions and rare kana confusions rather than by
reading failure (no-punct CER 4.4%).

**Recommendation: conditional GO**, with these named follow-ups carried into
the product phases:

1. **Punctuation-class normalization** in the product text pipeline (map
   dash/ellipsis/quote glyph classes before dictionary lookup). Flips the
   mean-CER gate retroactively (≈0.106) and removes the dominant error class.
2. **Ruby filtering by detection-box geometry** (drop rec boxes whose height
   is well under the body-line median before recognition) — deterministic,
   removes the known ruby-insertion factor.
3. **Dictionary/tokenizer-assisted post-correction** (Phase 5 already ships a
   JA dictionary + tokenizer) targeting dakuten/small-kana confusions.
4. **Transient-frame suppression** in the capture pipeline (§3 already
   requires temporal dedup): fade transitions are transient; the remaining
   true hard case is undimmed bright-background text (1 frame in holdout).

manga-ocr (with or without detection assistance) is **not viable** for this
game class: full-frame input is hallucination-prone by construction (224×224
resize), and long horizontal NVL lines are out-of-domain even at line level.
Retain only as a future idea for exotic-font games.

Final Go/No-Go sign-off rests with the user; the frozen gates, original
holdout numbers and this recommendation are preserved above unchanged.

**User decision (2026-07-15): conditional GO accepted.** The four follow-ups
above become mandatory tasks for the corresponding product phases.

## Dev-only spike tooling (not product dependencies)

- Capture: XDG ScreenCast portal + PipeWire via GStreamer (`pipewiresrc`),
  system GStreamer 1.28.2, PyGObject; python-xlib 0.33 (LGPLv2+) for XTEST
  auto-advance during capture. All capture tooling lives in the session
  scratchpad and `fixtures/ocr-local/` support files; none of it ships.
- Benchmark venv (`.tooling/ocr-spike-py311`): torch CPU (BSD-3-Clause),
  transformers (Apache-2.0), onnxruntime (MIT), rapidocr_onnxruntime
  (Apache-2.0), manga-ocr (Apache-2.0), opencv-python (Apache-2.0),
  fugashi (MIT+BSD)/unidic-lite (BSD). Spike-only; adopting any of these in
  the product requires the normal THIRD_PARTY_LICENSES process.
