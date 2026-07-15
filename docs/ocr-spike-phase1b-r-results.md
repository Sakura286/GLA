# Phase 1B-R OCR Spike — Final Results (sanitized aggregate)

Protocol: `docs/ocr-spike-phase1b-r-protocol.md` (frozen 2026-07-15).
This report contains only aggregate metrics, hashes and configuration; all
frames, crops, gold transcriptions and per-frame OCR output remain under
git-ignored `fixtures/ocr-local/` and cannot be reconstructed from this file.

## Verdict

**NO-GO.** No candidate passed all three gates simultaneously. On
2026-07-15 the user accepted the best candidate (meikiocr) as the MVP
baseline and deferred gate improvements to post-MVP work. Phase 2 remains
subject to separate user authorization.

## Evaluation set

| Item | Value |
|---|---|
| Eval set | `fsn-remastered-ocr-eval-v2` (frozen 2026-07-15) |
| Frames | 102 blind holdout frames (disjoint from the historical 60) |
| Scored sentence units | 273 (user-proofread, non-empty content) |
| Fixture-set hash | `4f2c44a7663a9b2edb629a745a76816d082a845b845ec52e77f4f4522182a886` (sha256 over sorted per-crop sha256) |
| Gold procedure | mimo-v2.5 draft → Codex gpt-5.6-terra cross-verification → user proofreading |
| Capture | XWayland `ximagesrc` capture of Fate/stay night REMASTERED, MAD stability detection, perceptual-hash dedup against the historical eval set |

## Machine configuration

12th Gen Intel Core i7-12700F (20 logical cores), Linux 7.0.0-27-generic
x86_64, glibc 2.43, CPU-only inference, `OMP_NUM_THREADS=20`.

## Scoring versions

The 2026-07-15 decision used scoring v1 (`PUNCT_TABLE_VERSION 1`,
`POSTPROCESS_VERSION 1`). A 2026-07-16 code review found two scoring
defects, fixed as scoring v2:

1. The punctuation-F1 matcher was greedy with a non-resetting cursor: one
   unmatched candidate event discarded all later matches, so a single
   inserted punctuation mark zeroed a frame's F1. v2 uses order-preserving
   maximum matching (LCS) per frame.
2. Curly quotes (`“ ” ‘ ’`) and the wave dash `〜` were absent from the
   punctuation class table, so postprocess canonical forms were scored as
   content characters. v2 classifies them as punctuation.

All eval-v2 runs were rescored with v2 from the preserved raw engine
outputs (`tools/ocr-spike/rescore.py`) — the same frozen outputs, corrected
measurement, no re-inference. Recomputed postprocess output matched the
stored output on all 102 frames for every run (drift 0). Manifest sentence
spans were remapped from the v1 content space (28 curly-quote characters
reclassified; content denominator 6176 → 6148).

## meikiocr (best candidate, MVP baseline)

Engine meikiocr 0.3.4, models `rtr46/meiki.text.detect.v0` +
`rtr46/meiki.txt.recognition.v0` (LGPL-3.0; see
`resources/manifests/ocr-meikiocr-v0.json`), preproc `none`.

| Metric | Gate | Scoring v1 (decision basis) | Scoring v2 (corrected) | Gate result (v2) |
|---|---|---|---|---|
| Content micro CER | ≤ 1.00% | 2.56% | **2.21%** | FAIL |
| Content-exact sentence accuracy | ≥ 90.00% | 79.85% (218/273) | **82.78%** (226/273) | FAIL |
| Punctuation micro F1 | ≥ 80.00% | 37.21% | **90.57%** (P 96.36% / R 85.43%) | **PASS** |

The v1 punctuation number was dominated by the matcher defect; punctuation
recognition was never the primary weakness. The operative baseline for
post-MVP comparisons is the scoring-v2 column. The NO-GO verdict is
unchanged: the protocol requires all three gates to pass together.

Latency (unchanged by rescoring): warmed P50 0.066 s/frame, P95 0.086 s,
cold first inference 0.091 s, engine init 1.9 s.

## Other candidates (scoring v2)

| Engine | Preproc | Content CER | Sentence acc | Punct F1 |
|---|---|---|---|---|
| rapidocr (PP-OCRv4 japan) | none | 8.25% | 53.48% | 70.65% |
| rapidocr (PP-OCRv4 japan) | down2 | 5.51% | 51.28% | 74.74% |
| rapidocr (PP-OCRv4 japan) | down2_autoc | 6.69% | 46.15% | 73.60% |
| manga_ocr_det | none | 39.20% | 31.14% | 75.43% |

## Known error sources (post-MVP items)

- Content CER 2.21% vs ≤ 1% gate; residual errors include NVL-accumulation
  frames and Latin spell text unrecognized by local engines.
- Sentence accuracy 82.78% vs ≥ 90% gate.
- meikiocr emits U+FFFD for curly quotes; deterministic recovery maps all
  of them to `”`, so recovered opening quotes still count as punctuation
  errors (close-quote class emitted where gold has open-quote).
- Ruby (furigana) is read into OCR output; the detection-geometry ruby
  filter exists (`tools/ocr-spike/postprocess.py`) but is not wired into
  the benchmark because engines currently return plain text without
  detection boxes.

## Data-hygiene note

The eval-v2 holdout and its per-frame errors have been inspected after the
final run. All 102 frames are now development/regression data: any future
candidate claiming blind-holdout evidence must capture and freeze a new
disjoint holdout per the protocol's leakage rules.
