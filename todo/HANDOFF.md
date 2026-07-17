# Project Handoff

## Project

Working codename: **Galgame Language Assistant (GLA)**

Repository root: `/home/infinity/Project/GLA`

The repository contains the Phase 0 Flutter+Rust bridge, completed Phase 1
Spike evidence, the Phase 2 pure Rust domain/SQLite core, the Phase 3 GNOME
Wayland capture adapter, the completed Phase 4 reader side panel and Phase 5
local-language pipeline, plus the reviewed Phase 6 execution plan.

Primary design: `todo/initial-design.md`

Immediate task: `todo/NEXT_TASK.md`

## Current status

- **Phase 0 (minimal bridge) is complete and verified** on the reference machine (2026-07-15). The repository now has a Flutter Linux shell (`app/`, Dart package `gla_app`, executable `gla`, application id `dev.gla.GLA`) wired to a Rust core (`crates/gla-ffi`) through `flutter_rust_bridge` 2.12.0.
- **Phase 1A (Chinese dictionary Spike) is complete (2026-07-15): conditional GO** for Chinese Wiktionary as the MVP JA→ZH production dictionary. See `docs/dictionary-spike.md`.
- **The original Phase 1B run is now historical baseline evidence.** Its conditional GO was signed off and then reopened by the user on 2026-07-15. Preserve `docs/ocr-spike.md`, its frozen 60-frame data and all raw results unchanged. Best historical candidate rapidocr (PP-OCRv4 japan ONNX, CPU-only): normal-dialogue median CER 0.069, overall mean CER 0.1505, no-punctuation macro mean CER 0.0438, post-hoc per-sentence relaxed accuracy 42.8%, warmed P50 0.32s/frame. Because the old holdout and its errors have been inspected, all 60 frames are development/regression data and cannot serve as final Phase 1B-R evidence.
- **Phase 1B-R completed (2026-07-15); result: NO-GO; accepted as MVP baseline.** Full protocol executed: scoring module, postprocessing, 102-frame blind holdout (eval-v2), gold annotation via mimo-v2.5 + Codex cross-verification + user proofreading. Best engine: meikiocr (custom VN model, LGPL-3.0 weights — see `resources/manifests/ocr-meikiocr-v0.json`). A 2026-07-16 review fixed two scoring defects (scoring v2) and rescored the frozen outputs: content CER 2.21% (≤1% FAIL), sentence accuracy 82.78% (≥90% FAIL), punct F1 90.57% (≥80% PASS; the v1 figure 37.21% was a scoring artifact). Still NO-GO overall; user accepted as MVP baseline; gate improvements deferred to post-MVP. Sanitized report: `docs/ocr-spike-phase1b-r-results.md`.
- **Phase 2 (domain models and SQLite) is complete and verified (2026-07-16).** Added `gla-domain` and `gla-storage-sqlite`: validated private-field domain aggregates, canonical UUID/fixed-millisecond UTC codecs, 23-table migration v1 with 5 immutability/append-only triggers, concrete repositories, typed Immediate-writer contention, AI usage aggregation and WAL-safe SQLite Backup API. `rusqlite 0.39.0` is used because planned `0.40.1`/`libsqlite3-sys 0.38.1` does not compile on pinned Rust 1.93.1 (`cfg_select!` is still unstable there); built bundled SQLite is verified as 3.51.3.
- **Phase 3 (Wayland capture Spike and adapter) is complete and verified (2026-07-16).** The direct PipeWire and GStreamer Spikes both captured real 2560x1440 BGRA frames; direct `pipewire 0.10.0` was selected with `ashpd 0.13.12`. Added `gla-capture` (validated packed frames, normalized mapping, bounded flow, generation IDs, stability monitor) and `gla-capture-linux` (window-only ScreenCast Portal, restore token, owned-FD PipeWire worker, explicit stop/join/close, GlobalShortcuts and button fallback). Real retained-code tests selected/restored the Fate window, passed the post-stop FD bound, and received a real `Ctrl+Alt+Shift+R` shortcut activation. Evidence: `docs/capture-spike.md`.
- **Phase 4 (reader side panel) is complete and verified (2026-07-16).** It includes the retained Rust meiki OCR adapter, bounded latest-only reader orchestration with stale rejection/deduplication/manual recognition, OCR provenance and revision history, generated FFI, strict profile JSON, XDG-private paths, GlobalShortcuts plus button fallback, and the localized resizable Flutter side panel. The real Fate Portal → region → OCR → edit → history → stop loop passed without recording dialogue in repository evidence. Scope and criteria are in `docs/phase4-plan.md`.
- **Phase 5 is complete and verified (2026-07-16).** Vibrato 0.5.2 + pinned
  IPADIC, migration v3, furigana/reading overrides, secure Yomitan import,
  OpenCC, the direct Chinese Wiktionary transform, immutable indexes,
  cancellable acquisition/install, coordinated atomic resource-set activation,
  deterministic lookup, generated FFI and localized token/dictionary UI are
  retained. The exact production files passed a real offline install → load →
  analyze → SQLite token persistence → Chinese lookup → attribution loop. The
  real Fate Portal → OCR → correction → tokenize/furigana → token click →
  Chinese definition/attribution → selectable newline-preserving copy → stop
  loop also passed; the stopped session and SQLite integrity were verified
  without reading or printing dialogue content.
- **Phase 6 is complete and verified (2026-07-17).** All gates are
  implemented (exact-sense collection with provenance snapshots,
  content-addressed private crops with startup orphan reconciliation, FSRS
  6.6.1 conformance, atomic queue/quota review, generated FFI plus localized
  collection/review UI, rotating SQLite backups, archive v1 export with
  hostile-input validation, journaled restore with crash recovery, and the
  Data tab). The full verification matrix and all twelve real-acceptance
  steps passed: the interactive Fate loop (collect → example merge →
  same-day review → restart persistence → backups → warned export) and the
  isolated-XDG restore of the real exported archive were verified with
  sanitized evidence only. Acceptance also found and fixed the stale
  review/data tabs. Per-gate detail and acceptance evidence are recorded in
  `todo/NEXT_TASK.md` ("Phase 6 progress and handoff"). `docs/phase6-plan.md` freezes exact sense identity,
  definition/provenance snapshots, retained private crops, atomic collection
  and review transactions, deterministic FSRS/day-limit semantics, migration
  v4, localized review UI, rotating SQLite backups and a journaled versioned
  archive restore. It divides delivery into Phase 6A collection/review and
  Phase 6B backup/restore while requiring both for phase completion.
- Git remote `origin` is configured for the project repository. No CI workflow
  exists yet; Phase 0 intentionally deferred CI setup.
- Project-owned code and documentation use MIT; every adopted dependency, SDK and tool is recorded in `THIRD_PARTY_LICENSES.md`. Dataset/model audits: JA→ZH dictionary (`resources/manifests/dict-ja-zh-wiktionary.json`), OCR models (`resources/manifests/ocr-ppocrv4-japan-onnx.json`, `resources/manifests/ocr-manga-ocr-base.json`, both Apache-2.0; `resources/manifests/ocr-meikiocr-v0.json`, LGPL-3.0 weights). Phase 4 adopts the unmodified meiki weights only as separately installed, checksum-verified, replaceable data; they are not bundled, and any future bundling/modification requires a fresh review. The 1B Python venv/tooling remains dev-only and git-ignored.

### Phase 0 verification (all passed, 2026-07-15)

- `just doctor`: all build prerequisites and Linux capture prerequisites green.
- `cargo test`: Rust `health_check()` unit test passes (TDD RED→GREEN observed).
- `cargo fmt --all --check` and `cargo clippy --all-targets -- -D warnings`: clean.
- `flutter test`: 3 widget tests (loading / result / error) pass.
- `flutter analyze` + `dart format --set-exit-if-changed`: clean.
- `flutter test integration_test -d linux`: real bridge loads `libgla_ffi.so` and renders the Rust result; mocks not used.
- `flutter build linux --debug`: builds `build/linux/x64/debug/bundle/gla`; `libgla_ffi.so` bundled in `lib/` (RUNPATH `$ORIGIN/lib`).
- `just generate` run twice: no generated-file diff (deterministic).

### Phase 0 pins

- Flutter `3.44.6` (stable, Dart `3.12.2`) — `.flutter-version`; Rust `1.93.1` — `rust-toolchain.toml`; `flutter_rust_bridge` runtime + codegen `2.12.0`. Details and rationale in `docs/toolchain.md`.
- Generated bridge sources (`app/lib/src/rust/**`, `crates/gla-ffi/src/frb_generated.rs`) are committed and regenerated only via `just generate`. cargokit was replaced by a direct system-`cargo` build (no rustup) in `app/rust_builder/linux/CMakeLists.txt`.

### Phase 1A results (Chinese dictionary Spike, 2026-07-15)

- Read-only audit; no product code, no importer. Report: `docs/dictionary-spike.md`.
- Every high-quality Yomitan JA→ZH dictionary is derived from a copyrighted commercial dictionary and is not redistributable. **Chinese Wiktionary (JA entries) is the only legally-clean candidate** — `CC-BY-SA-4.0 OR GFDL`.
- Source: kaikki.org `zhwiktionary`, Wiktionary dump `2026-07-06`; two disjoint language-header buckets (`日语` / `日語`) merged to **126,967** unique JA headwords. Checksums in `resources/manifests/dict-ja-zh-wiktionary.json`.
- Coverage vs the frozen 380-word eval set (`fixtures/dictionaries/phase1a-eval-list.json`, `sha256 ca50e79f…`): multi-char content words ~89%, single-char ~76%, Galgame/spoken 82%, hard cases 86%; ~100% of covered headwords carry a Chinese gloss.
- **Verdict: conditional GO** — adequate for MVP, conditional on a Phase 5 normalization pipeline: OpenCC Simplified conversion (glosses are Traditional-heavy/mixed), gloss cleanup, bucket merge/dedupe, variant/lemma/reading-aware lookup. Known limits: weak single-kanji coverage; occasional missing ACG senses (e.g. セリフ lacks 台詞).
- The MVP dictionary release gate (§1.5) is **not** met yet: it needs the Phase 5 importer passing download/checksum/install/index/query/upgrade/attribution tests.

### Phase 2 verification (all passed, 2026-07-16)

- `cargo test --workspace`: 33 Rust tests pass (10 domain, 22 storage, 1 FFI), including migration atomicity/future-version rejection, schema constraints, repository round-trips, typed writer contention and WAL backup consistency.
- `cargo clippy --workspace --all-targets -- -D warnings` and `cargo fmt --all --check`: clean.
- `just test`: Rust suite plus 3 Flutter widget tests pass.
- `just analyze`: Rust Clippy/format, Dart format and Flutter analyzer pass with no issues.
- `just build`: Linux debug bundle built successfully.
- `cargo-deny 0.20.2`: advisories, bans, licenses and sources all `ok`; existing transitive `allo-isolate` emits a license-metadata warning but its bundled license is identified as Apache-2.0.
- `cargo-cyclonedx 0.5.9`: valid non-empty CycloneDX 1.5 JSON generated for all three Rust workspace crates.

## Current observed development environment

Observed and refreshed on 2026-07-14 to 2026-07-16:

- OS: Ubuntu 26.04 LTS.
- Desktop: GNOME Shell 50.1.
- Session: Wayland (`wayland-0`), with XWayland display `:0` also present.
- Portal interfaces observed: ScreenCast, Screenshot, GlobalShortcuts.
- Portal services observed: GNOME, GTK and core xdg-desktop-portal services running.
- GPU: AMD Radeon RX 9060 XT; this is optional acceleration, never a requirement.
- CPU: Intel Core i7-12700F, 12 cores / 20 threads; this is the first benchmark reference machine, not a general support baseline.
- Rust/Cargo: 1.93.1 (system apt toolchain; no rustup). `rustfmt` and `rust-clippy` `1.93.1ubuntu1` now installed.
- CMake: 4.2.3.
- Ninja: 1.13.2.
- pkg-config: 2.5.1.
- Flutter `3.44.6` (Dart `3.12.2`) installed user-local at `~/Programs/flutter`; `clang` 21.1.8, `just` 1.45.0, `libgtk-3-dev` 3.24.52 now installed (Gate 2, user-approved).
- PipeWire/SPA development metadata: `libpipewire-0.3-dev` and
  `libspa-0.2-dev` `1.6.2-1ubuntu1.1` (Phase 3, user-approved).
- Steam executable: `/usr/games/steam`.
- Fate/stay night REMASTERED Ver 1.4.2.391 was installed and running during
  the retained Phase 3 Portal capture test. No real-game frame was written to
  the repository.

Environment observations may become stale. Re-run the repository doctor rather than assuming them indefinitely.

### Phase 3 verification (all passed, 2026-07-16)

- `cargo test --workspace`: 44 tests passed; 2 real-Portal tests are ignored by default and were also run manually against GNOME.
- Real ScreenCast test: Fate selection, packed frame, single-use restore token, second-session restoration, worker join, Portal close and FD bound passed.
- Real GlobalShortcuts test: `dev.gla.GLA` registration and actual `Ctrl+Alt+Shift+R` activation passed; terminal processes without a desktop/systemd app identity correctly use the button fallback.
- Clippy/rustfmt, `just test`, `just integration-test`, `just analyze`, `just build` and `just doctor`: passed.
- cargo-deny checks: all `ok`; CycloneDX 1.5 JSON validated for all five workspace crates.

### Phase 4 verification (all passed, 2026-07-16)

- The two pinned meiki ONNX files were checksum-verified and installed as
  private, replaceable data under `$XDG_DATA_HOME/gla/models/meikiocr-v0/` on
  the reference machine; they remain outside Git and the application bundle.
- Both ignored retained-adapter checks passed with the real pinned models,
  including non-empty OCR with confidence against one gitignored Fate fixture.
- Reader/widget coverage includes strict profile versions/fields, private XDG
  paths, bounded priority event delivery, stale rejection, manual/latest-frame
  OCR, shortcut activation, short-window deduplication, capture closure, atomic
  provenance, immutable originals/revisions, narrow layout, low confidence,
  error/loading, history navigation and profile import.
- `cargo test`: 66 Rust tests passed (plus 4 environment/resource tests ignored
  by default); `flutter test`: 10 widget tests passed.
- Real generated bridge integration, Linux debug build, doctor, Clippy/rustfmt,
  Flutter analysis, cargo-deny and seven-workspace-crate CycloneDX validation
  passed.
- The real Fate session persisted one OCR utterance/run plus user revisions,
  kept revision zero equal to the immutable original, stored valid generation,
  engine/model/confidence/latency metadata, ended the capture session cleanly,
  and returned `PRAGMA integrity_check=ok`. Only counts and invariants were
  inspected; dialogue content was not read or printed.

### Phase 5 automated verification (passed, 2026-07-16)

- `cargo test --workspace` and `just test` passed 119 non-ignored Rust tests
  plus 20 Flutter widget tests; resource/network/Portal tests remain explicitly
  ignored by default.
- The exact production Wiktionary inputs were imported twice. Both runs yielded
  119,292 entries and byte-identical 98,271,232-byte indexes. Frozen coverage,
  Chinese-sense, Simplified-quality and spoken gates passed; warmed lookup P95
  was 142 us on the reference machine.
- The exact analyzer archive and both Wiktionary JSONL files passed real offline
  install, coordinated single-marker activation, real Vibrato/index loading,
  synthetic utterance analysis, atomic SQLite analysis/token persistence,
  Chinese lookup and attribution checks. No network retry was needed.
- `just analyze`, `just integration-test`, `just build` and `just doctor`
  passed. `just generate` ran twice with an unchanged generated diff hash.
- cargo-deny advisories/bans/licenses/sources passed. The three exact
  unmaintained-only Vibrato-chain advisory exceptions and their unreachable
  input/training-path rationale are recorded in `THIRD_PARTY_LICENSES.md` and
  `deny.toml`; duplicate-version warnings and the existing `allo-isolate`
  license-metadata warning remain visible.
- Strict CycloneDX 1.5 JSON was generated and validated as non-empty for all
  nine Rust workspace crates, then removed.
- The interactive Fate flow displayed local furigana and a Chinese definition
  with source/version/license attribution. Term, multiline gloss and
  attribution selection copied with preserved line breaks. Stopping the
  session persisted `ended_at`; `PRAGMA integrity_check` returned `ok`.

## Current blockers

- Phase 0 toolchain is fully installed; no build-tool blockers remain.
- Regenerating the bridge (`just generate`) requires the project-scoped tools from `just install-tools` (`flutter_rust_bridge_codegen` 2.12.0 and `cargo-expand` 1.0.123 under git-ignored `.tooling/`). Building and running do not need them.
- Phase 1B-R gates not met (scoring v2: CER 2.21%, Sent Acc 82.78%; Punct F1 90.57% passes). User accepted as MVP baseline; improvements are post-MVP.
- The JA→ZH dictionary MVP release gate is satisfied by the audited Chinese
  Wiktionary production resources and the completed Phase 5 pipeline.
- Phase 5 has no remaining implementation or acceptance blocker.
- Phase 6 is complete and verified under `docs/phase6-plan.md` (all gates,
  full matrix, all twelve real-acceptance steps, sanitized evidence in
  `todo/NEXT_TASK.md`). Phase 7 and all later phases remain unauthorized.
- Terminal/source-build launches may be denied GlobalShortcuts identity and
  correctly retain the application button fallback.
