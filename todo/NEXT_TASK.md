# Next Task

Status: **Phase 1B complete — conditional GO signed off by the user
(2026-07-15); no further implementation task authorized yet**

Completing a phase does not authorize the next one. The repository is in the
"no authorized implementation scope" state until the user explicitly approves a
new task (AGENTS.md → Task authorization).

## Completed

- **Phase 0 — toolchain & minimal bridge (2026-07-15).** Flutter Linux shell
  (`app/`, exe `gla`, id `dev.gla.GLA`) wired to `crates/gla-ffi` through
  `flutter_rust_bridge` 2.12.0 with a tested `health_check()`. See `todo/HANDOFF.md`.
- **Phase 1A — Chinese dictionary feasibility/license/quality Spike (2026-07-15).**
  Verdict: **conditional GO** for Chinese Wiktionary as the MVP JA→ZH production
  dictionary. Full report: `docs/dictionary-spike.md`; provenance/checksums:
  `resources/manifests/dict-ja-zh-wiktionary.json`; frozen eval set:
  `fixtures/dictionaries/phase1a-eval-list.json`. No product code was added.
- **Phase 1B — risk-first OCR Spike benchmark (2026-07-15).** Frozen 60-frame
  eval (user-proofread gold, git-ignored `fixtures/ocr-local/`), tuning/holdout
  discipline honored. Best candidate rapidocr (PP-OCRv4 japan ONNX, CPU):
  normal-dialogue median CER 0.069 (gate ≤0.10 ✓), overall mean CER 0.1505
  (gate ≤0.15, missed by 0.0005 — fully punctuation-glyph-class attributable),
  whole-frame relaxed accuracy 25% (gate ≥60% ✗), warmed P50 0.32s/frame.
  Report + **conditional-GO recommendation**: `docs/ocr-spike.md`; model
  provenance: `resources/manifests/ocr-ppocrv4-japan-onnx.json`,
  `resources/manifests/ocr-manga-ocr-base.json`. **Verdict: conditional GO,
  signed off by the user 2026-07-15.** Named follow-ups (mandatory in product
  phases): punctuation-class normalization, ruby filtering by det-box
  geometry, dictionary-assisted post-correction, transient-frame suppression.

## Proposed next tasks (NOT yet authorized)

Both risk Spikes (1A, 1B) have now passed conditionally; the design-ordering
precondition for Phase 2+ is met. Starting any of these still requires
explicit user authorization:

- **Phase 2+ (full application layers)** per `todo/initial-design.md` §16,
  carrying the 1A and 1B follow-up obligations.
- **Phase 5 groundwork (dictionary importer)** — Chinese Wiktionary importer/
  index plus the Phase-1A normalization pipeline (OpenCC, gloss cleanup,
  bucket merge, variant/lemma/reading lookup) and the full
  download/checksum/install/index/query/upgrade/attribution integration tests
  that constitute the MVP dictionary release gate (§1.5).

## Gate reminders

- Prerequisite audits are read-only; no installs without explicit approval
  (AGENTS.md → Toolchain approval gate). Full-auto does not bypass this.
- Do not commit or push unless the user explicitly asks.
- Keep changes narrowly scoped to the authorized task; do not implement later
  phases opportunistically.
