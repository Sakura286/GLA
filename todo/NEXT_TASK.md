# Next Task

Status: **Phase 4 complete; no implementation task currently authorized (2026-07-16)**

## Completed Phase 2

Phase 2 fixed the portable data semantics before UI work:

- `crates/gla-domain`: private-field validated types for games/capture, utterance/revision,
  analysis/token, dictionary/lexeme/example, media/card/review, AI usage, resources and
  reading overrides;
- canonical lowercase hyphenated UUIDs and fixed-millisecond UTC RFC 3339 timestamps;
- `crates/gla-storage-sqlite`: WAL/foreign-key connection setup, atomic migration runner,
  migration v1 with exactly 23 tables and 5 immutability/append-only triggers;
- concrete repositories with revision 0, lexeme/sense identity, token-to-revision validation,
  card soft-delete/restore, append-only review logs and AI request/provider/model/session/lifetime
  token aggregation;
- Immediate writer transactions return typed `Busy` without an application-level retry loop;
- SQLite Backup API produces a consistent recoverable snapshot during concurrent WAL writes.

The reviewed plan requested `rusqlite 0.40.1`, but its `libsqlite3-sys 0.38.1` build script
uses `cfg_select!`, which is still unstable on the pinned Rust 1.93.1 toolchain. Phase 2 uses
the newest verified compatible release, `rusqlite 0.39.0` / `libsqlite3-sys 0.37.0`, with
bundled SQLite 3.51.3. The exact rationale and licenses are recorded in
`THIRD_PARTY_LICENSES.md`.

## Phase 2 verification

All completed on 2026-07-16:

- `cargo test --workspace`: 33 Rust tests passed;
- `cargo clippy --workspace --all-targets -- -D warnings`: passed;
- `cargo fmt --all --check`: passed;
- `just test`: Rust suite and 3 Flutter widget tests passed;
- `just analyze`: Rust/Dart formatting, Clippy and Flutter analyzer passed;
- `just build`: Linux debug bundle built successfully;
- `.tooling/bin/cargo-deny 0.20.2 --locked check advisories bans licenses sources`:
  all checks `ok` (one documented transitive license-metadata warning for `allo-isolate`);
- `.tooling/bin/cargo-cyclonedx 0.5.9 cyclonedx --format json --spec-version 1.5
  --license-strict`: non-empty CycloneDX 1.5 JSON validated for every Rust workspace crate.

## Completed Phase 3

Phase 3 added the portable capture contract and the selected narrow GNOME
Wayland implementation:

- the isolated direct PipeWire and GStreamer Spikes both built and captured 30
  real 2560x1440 BGRA frames; direct `pipewire 0.10.0` was selected over
  GStreamer because it needed 84 rather than 115 unique dependency nodes and
  no format conversion on the supported GNOME environment;
- `gla-capture` validates packed frames/stride, maps normalized regions across
  resizes, bounds frame flow with drop-oldest behavior, rejects stale generation
  results, and emits a changed region only after its configured stability wait;
- `gla-capture-linux` probes ScreenCast/GlobalShortcuts, opens a window-only
  Portal session, consumes the owned PipeWire FD on a stoppable worker thread,
  negotiates packed RGB/BGR formats, and explicitly joins/closes worker, flow
  and Portal session;
- restore-token verification selected and restored the Fate window in a second
  session using GNOME restore data, with a passing post-stop FD bound;
- GlobalShortcuts registered `manual-recognize` under `dev.gla.GLA`, received a
  real `Ctrl+Alt+Shift+R` activation, and closes explicitly; missing/failed
  Portal registration returns the required application-button fallback.

Evidence and the host-app identity constraint are recorded in
`docs/capture-spike.md`. Exact dependencies, system libraries and rejected
GStreamer alternative are recorded in `THIRD_PARTY_LICENSES.md`.

## Phase 3 verification

All completed on 2026-07-16:

- `cargo test --workspace`: 44 tests passed; the 2 real-Portal tests remain
  ignored by default so ordinary automation never opens authorization UI;
- both ignored Portal tests were run manually and passed against the reference
  GNOME session: ScreenCast + single-use restore token + FD bound, and
  GlobalShortcuts registration + real activation;
- `cargo clippy --workspace --all-targets -- -D warnings` and
  `cargo fmt --all --check`: passed;
- `just test`: 44 Rust tests plus 3 Flutter widget tests passed;
- `just integration-test`: the real generated Dart-to-Rust bridge test passed;
- `just analyze`: Rust/Dart formatting, Clippy and Flutter analyzer passed;
- `just build`: Linux debug bundle built successfully;
- `just doctor`: all build and capture prerequisites passed, including
  PipeWire/SPA development metadata;
- cargo-deny advisories, bans, licenses and sources all passed; permissive
  PipeWire build-chain licenses are explicitly allowed, with the existing
  `allo-isolate` metadata warning and duplicate-version warnings for
  `getrandom`, `nom` and `shlex` reported;
- valid non-empty CycloneDX 1.5 JSON was generated and checked for all five
  workspace crates, then the generated reports were removed.

## Completed Phase 4 task

Phase 4 is the reader side panel and the smallest real game-to-editable-text
loop defined in `todo/initial-design.md` section 11. The user explicitly
authorized implementation on 2026-07-16. The reviewed execution plan and
acceptance criteria are in `docs/phase4-plan.md`.

Portable OCR/application,
SQLite migration/history, FFI, generated Dart bindings, simplified-Chinese
reader UI, profile import/export, GlobalShortcuts/button fallback, real-model
smoke tests, dependency audit and Linux build are implemented. The final
interactive Fate Portal → region → OCR → correction → history → stop loop was
observed on 2026-07-16; the persisted session ended cleanly, retained immutable
original OCR text plus revisions and provenance, and passed SQLite integrity
checks without exposing dialogue content.

## Proposed next task (not authorized)

Phase 5 would implement local Japanese analysis and the production dictionary
pipeline described in `todo/initial-design.md`. No Phase 5 implementation is
authorized; stop until the user explicitly approves it.

Do not start Phase 5 or any later implementation without separate explicit
authorization. Do not commit or push without explicit user authorization.
