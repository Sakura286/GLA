# Next Task

Status: **Phase 1B-R completed (2026-07-15); result: NO-GO; accepted by user
as MVP baseline; Phase 2 pending user authorization**

Protocol: `docs/ocr-spike-phase1b-r-protocol.md`

## Phase 1B-R Final Result (2026-07-15)

Eval set: eval-v2 (102 frames, 273 sentences, user-proofread gold)

### meikiocr (best candidate)

| Metric | Result | Gate | Status |
|--------|--------|------|--------|
| Content CER | 2.56% | ≤ 1.00% | FAIL |
| Sentence Accuracy | 79.85% | ≥ 90.00% | FAIL |
| Punct F1 | 37.21% | ≥ 80.00% | FAIL |

Per the protocol, Phase 1B-R is NO-GO. Phase 2 remains unauthorized.

### rapidocr (PP-OCRv4) baseline

| Metric | Result | Gate |
|--------|--------|------|
| Content CER | 8.51% (5.66% with down2) | ≤ 1.00% |
| Sentence Accuracy | 53.11% | ≥ 90.00% |
| Punct F1 | 5.25% | ≥ 80.00% |

### User decision (2026-07-15)

The user accepted the current meikiocr result as the MVP baseline and
deferred gate improvements to post-MVP work. The three gaps (CER, sentence
accuracy, punctuation F1) are recorded as post-MVP improvement items.

## Completed

- **Phase 0 — toolchain & minimal bridge (2026-07-15).** Flutter Linux shell
  (`app/`, exe `gla`, id `dev.gla.GLA`) wired to `crates/gla-ffi` through
  `flutter_rust_bridge` 2.12.0 with a tested `health_check()`.
- **Phase 1A — Chinese dictionary Spike (2026-07-15).** Conditional GO for
  Chinese Wiktionary. See `docs/dictionary-spike.md`.
- **Original Phase 1B run (2026-07-15).** Conditional GO was accepted, then
  reopened by the user. Preserve its frozen 60-frame data, raw results and
  report unchanged as historical baseline.
- **Phase 1B-R (2026-07-15).** Executed full protocol:
  - Scoring module: content CER, sentence accuracy, punct F1 (48 tests)
  - Postprocessing: punctuation normalization, quote encoding fix (16 tests)
  - Capture: 102 frames via XWayland, dedup, user proofreading
  - Gold: mimo-v2.5 draft + Codex gpt-5.6-terra cross-verification
  - Engines tested: rapidocr, manga_ocr_det, meikiocr
  - Result: NO-GO but accepted as MVP baseline

## Post-MVP improvement items

1. **Content CER 2.56% → ≤ 1%** — need better OCR model or postprocessing
2. **Sentence Accuracy 79.85% → ≥ 90%** — NVL accumulation errors
3. **Punct F1 37.21% → ≥ 80%** — punctuation recognition weak
4. **Quotation mark encoding** — meikiocr outputs replacement characters
5. **Latin spell text** — not recognized by local OCR engines
6. **Ruby/kana annotation** — read into OCR output

## Not authorized

- Phase 2 or any later application layer (until user authorizes);
- cloud OCR, multimodal review or screenshot upload;
- product adoption of spike tooling without the normal dependency/license
  process;
- committing or pushing unless the user explicitly asks.

## Gate reminders

- Real-game frames, crops, gold, sentence units and per-frame OCR output remain
  under gitignored `fixtures/ocr-local/`.
- Commit only sanitized aggregates that cannot reconstruct dialogue.
