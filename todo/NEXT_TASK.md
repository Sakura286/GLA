# Next Task: Phase 0 Bootstrap Only

Status: **completed** (2026-07-15)

Phase 0 delivered and verified on the reference machine: Flutter Linux shell
(`app/`, exe `gla`, id `dev.gla.GLA`) wired to `crates/gla-ffi` through
`flutter_rust_bridge` 2.12.0, with a typed `health_check()`, Rust unit test,
Flutter widget tests (loading/result/error), and a Linux integration test that
loads the real `libgla_ffi.so`. See `todo/HANDOFF.md` for the factual state and
verification results. No Phase 1 scope is authorized yet; the repository is back
in the "no authorized implementation task" state until the user approves one.

## Objective

Create the smallest tested Flutter Linux + Rust workspace for GLA on Ubuntu 26.04. Do **not** implement OCR, Portal capture, dictionaries, FSRS, AI, application screens or later phases yet.

CI workflow creation is outside this task because the repository has no configured remote. Add CI later as an independently verified task.

## Required reading

- `AGENTS.md`
- `todo/HANDOFF.md`
- `todo/initial-design.md`, especially sections 3, 10, 11 Phase 0, and 14

## Before changing files

### Gate 1: read-only prerequisite audit

1. Inspect the live toolchain and Git status; do not assume the handoff snapshot is current.
2. Report every missing prerequisite and propose the narrowest versioned installation commands.
3. Do not install or upgrade system packages, user-local SDKs, `cargo install` tools or other global tooling.
4. Stop and wait for explicit approval of the listed installation actions.

### Gate 2: approved bootstrap

Proceed with installation and implementation only after the user approves the exact Gate 1 plan. Full-auto or unrestricted execution mode does not bypass this gate. Normal project dependencies may be downloaded after approval when they are declared and locked by the repository.

## Deliverable after prerequisites are approved

Use these working identifiers consistently:

- Product display name: `GLA`
- Dart package: `gla_app`
- Linux executable: `gla`
- Linux application ID: `dev.gla.GLA`
- Rust FFI crate: `gla-ffi`

- Flutter Linux shell under `app/`.
- Cargo workspace at repository root.
- Only `crates/gla-ffi/` for the first bridge; do not create empty crates or implementation code for later phases.
- `gla-ffi` exposing a typed `health_check()` through `flutter_rust_bridge`.
- A Flutter screen that invokes and visibly renders the real Rust health result.
- Rust unit test for `health_check()`, Flutter widget tests for loading/result/error presentation, and a Linux integration test that calls the real generated binding and asserts the Rust result is rendered.
- `rust-toolchain.toml` pinned to Rust `1.93.1`.
- A repository version file and documentation pinning one exact Flutter stable patch selected during Gate 1; `scripts/doctor.sh` must check it.
- Exactly matching pinned versions for the `flutter_rust_bridge` runtime and code generator; pre-release versions require separate user approval with rationale.
- Commit deterministic generated Dart/Rust bridge source, mark it as generated and expose `just generate` as the only regeneration entry point. Do not hand-edit generated files.
- Committed `Cargo.lock` and `pubspec.lock`. System tools such as Clang, CMake, Ninja and pkg-config use documented compatibility minimums plus observed versions rather than exact Ubuntu package pins.
- `justfile` with narrowly scoped `doctor`, `generate`, `test`, `analyze` and `run` commands.
- `scripts/doctor.sh` that reports required versions and checks Portal interface availability without changing the system.
- `.gitignore` that excludes build outputs, local secrets, downloaded models/dictionaries and the entire `fixtures/ocr-local/` tree used for copyrighted screenshots, crops, truth text, per-sentence output and dialogue-bearing manifests.
- Minimal README with real bootstrap/test commands.
- `THIRD_PARTY_LICENSES.md` updated for every adopted direct dependency, SDK and build/codegen tool; transitive versions remain in lockfiles and model/dataset packages remain in resource manifests.

## Verification

Run and report actual results for:

- `just doctor`
- Rust formatting/lint/tests
- Flutter format/analyze/tests
- `flutter test integration_test -d linux` against the real Rust library; mocks/fakes do not count as bridge proof
- Linux debug build
- Manual startup proving Dart calls the real Rust library
- Run `just generate` twice after bridge changes; the second run must leave no generated-file diff.

If a command cannot run, leave the workspace coherent and report the exact blocker. Do not claim Phase 0 complete until the bridge is exercised.

## Stop condition

Stop after Phase 0 is verified. Mark this task `completed`, update factual status/handoff material, and summarize changed files, dependency/license additions, actual commands/results and unresolved issues. Do not replace this file with an authorized Phase 1 task. Until the user explicitly approves a new task, the repository has no authorized implementation scope.

## Suggested agent prompt

```text
Read AGENTS.md and todo/NEXT_TASK.md. Perform only the prerequisite inspection first. Do not install tools or modify system packages without approval. Report what is missing and stop if approval is required.
```
