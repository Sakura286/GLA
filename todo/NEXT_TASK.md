# Next Task

Status: **no authorized implementation task**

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

## Proposed next tasks (NOT yet authorized)

Design ordering (§11, §16): both risk Spikes (1A and 1B) must pass before the full
application layers (Phase 2+). Phase 1A passed; **Phase 1B has not started.**

- **Phase 1B — risk-first OCR Spike.** Prove "real game screenshot → acceptable
  OCR". Blocked: the sample game (Fate/stay night REMASTERED) must be installed and
  running under Proton, and the Steam library location rechecked, before fixtures
  can be captured. A user-approved benchmark protocol must be frozen before any
  model download or tuning (§11 Phase 1B.2).
- **Phase 5 groundwork (dictionary importer)** could begin only after both Spikes
  pass; it will build the Chinese Wiktionary importer/index plus the Phase-1A-noted
  normalization pipeline (OpenCC, gloss cleanup, bucket merge, variant/lemma/reading
  lookup) and run the full download/checksum/install/index/query/upgrade/attribution
  integration tests that constitute the MVP dictionary release gate (§1.5).

Recommended immediate next step: **Phase 1B** once the sample game is confirmed
runnable — it is the remaining risk gate before full development.

## Gate reminders

- Prerequisite audits are read-only; no installs without explicit approval
  (AGENTS.md → Toolchain approval gate). Full-auto does not bypass this.
- Do not commit or push unless the user explicitly asks.
- Keep changes narrowly scoped to the authorized task; do not implement later
  phases opportunistically.
