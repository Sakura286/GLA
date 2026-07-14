# Next Task: Phase 0 Bootstrap Only

## Objective

Create the smallest tested Flutter Linux + Rust workspace for GLA on Ubuntu 26.04. Do **not** implement OCR, Portal capture, dictionaries, FSRS, AI, application screens or later phases yet.

## Required reading

- `AGENTS.md`
- `todo/CODEX_HANDOFF.md`
- `todo/initial-design.md`, especially sections 3, 10, 11 Phase 0, and 14

## Before changing files

1. Inspect the live toolchain; do not assume the handoff snapshot is still current.
2. Report missing prerequisites and propose the narrowest installation command.
3. Do not modify system packages or install Flutter/Clang until the user approves that system-level action.
4. Inspect current Git status.

## Deliverable after prerequisites are approved

- Flutter Linux shell under `app/`.
- Cargo workspace at repository root.
- Minimal crates required for the first bridge only; avoid generating all future implementation code.
- `gla-ffi` exposing a typed `health_check()` through `flutter_rust_bridge`.
- A Flutter screen that invokes and visibly renders the real Rust health result.
- Rust unit test and Flutter test for the bridge behavior.
- `rust-toolchain.toml`, pinned Flutter metadata/documentation, and lockfiles.
- `justfile` with narrowly scoped `doctor`, `test`, `analyze` and `run` commands.
- `scripts/doctor.sh` that reports required versions and checks Portal interface availability without changing the system.
- `.gitignore` that excludes build outputs, local secrets, downloaded models/dictionaries and all local copyrighted OCR fixture directories.
- Minimal README with real bootstrap/test commands.
- Third-party dependency ledger started before dependencies proliferate.

## Verification

Run and report actual results for:

- `just doctor`
- Rust formatting/lint/tests
- Flutter format/analyze/tests
- Linux debug build
- Manual startup proving Dart calls the real Rust library

If a command cannot run, leave the workspace coherent and report the exact blocker. Do not claim Phase 0 complete until the bridge is exercised.

## Stop condition

Stop after Phase 0 is verified. Summarize changed files, dependency/license additions, actual commands/results and unresolved issues. Ask before proceeding to the OCR Spike.

## Suggested Codex invocation

From `/home/infinity/Project/GLA`:

```bash
codex exec --full-auto "Read AGENTS.md and todo/NEXT_TASK.md. Perform only the prerequisite inspection first. Do not install system packages without approval. Report what is missing and stop if approval is required."
```
