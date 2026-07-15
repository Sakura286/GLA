# Next Task

Status: **Phase 1B reopened; Phase 1B-R protocol frozen and approved by the
user on 2026-07-15; Phase 1B-R execution is the only authorized scope**

Protocol: `docs/ocr-spike-phase1b-r-protocol.md`

The original Phase 1B conditional GO is retained only as historical baseline
evidence in `docs/ocr-spike.md`. It no longer authorizes Phase 2. Completing
Phase 1B-R will not automatically authorize Phase 2; the user must sign off the
passing result and separately authorize the next implementation phase.

## Completed

- **Phase 0 — toolchain & minimal bridge (2026-07-15).** Flutter Linux shell
  (`app/`, exe `gla`, id `dev.gla.GLA`) wired to `crates/gla-ffi` through
  `flutter_rust_bridge` 2.12.0 with a tested `health_check()`.
- **Phase 1A — Chinese dictionary Spike (2026-07-15).** Conditional GO for
  Chinese Wiktionary. See `docs/dictionary-spike.md`.
- **Original Phase 1B run (2026-07-15).** Conditional GO was accepted, then
  reopened by the user. Preserve its frozen 60-frame data, raw results and
  report unchanged as historical baseline. Because its holdout errors have
  been inspected, all 60 frames are development/regression data for Phase
  1B-R and cannot contribute to the new final gates.

## Authorized task — Phase 1B-R

Execute the approved protocol exactly. In summary:

1. Version and test the new scoring implementation. It must distinguish
   content from punctuation, treat `ー` as content, retain raw and final
   pipeline outputs, compute corpus-level content micro CER, and implement the
   frozen sentence-alignment and punctuation-event metrics.
2. Use only the historical 60 frames for candidate selection and tuning.
3. Develop the CPU-capable deterministic pipeline, carrying forward
   punctuation-class normalization, detection-geometry ruby filtering,
   confidence-aware deterministic correction where justified, and a separate
   transient-frame-suppression diagnostic.
4. Capture and freeze a disjoint blind holdout with at least 60 stable frames
   and at least 150 user-proofread non-empty content sentence units. Follow
   the exact strata, leakage, hashing and local-fixture rules in the protocol.
5. Freeze the candidate/run manifest, then run the new holdout once.
6. Publish only sanitized aggregates and update factual handoff/status docs.

The final run passes only when all gates pass together:

- content micro CER **<= 1.00%**;
- content-exact sentence accuracy **>= 90.00%**;
- class-normalized punctuation micro F1 **>= 80.00%**.

There is no conditional-GO escape clause. On any failure, preserve the result,
leave Phase 1B open/NO-GO and stop before Phase 2.

## Not authorized

- Phase 2 or any later application layer;
- cloud OCR, multimodal review or screenshot upload;
- product adoption of spike tooling without the normal dependency/license
  process;
- changing the frozen protocol, holdout or gates without recording the old
  result and obtaining renewed user approval;
- committing or pushing unless the user explicitly asks.

## Gate reminders

- Prerequisite audits are read-only; no installs without explicit approval.
- Real-game frames, crops, gold, sentence units and per-frame OCR output remain
  under gitignored `fixtures/ocr-local/`.
- Commit only sanitized aggregates that cannot reconstruct dialogue.
