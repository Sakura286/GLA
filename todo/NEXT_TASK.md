# Next Task

Status: **Phase 2 completed and verified (2026-07-16); no next implementation task is authorized**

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

## Verification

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

## Proposed next task (not authorized)

Phase 3: Wayland capture Spike and production adapter, as defined in
`todo/initial-design.md` section 11:

1. Prove XDG Desktop Portal ScreenCast source selection and restore-token behavior on the
   reference GNOME Wayland environment.
2. Compare the Rust `pipewire` crate with a GStreamer pipeline before adopting either direct
   dependency.
3. Implement only the selected narrow Linux adapter, normalized region mapping, bounded frame
   flow/generation IDs, and GlobalShortcuts fallback.
4. Verify cancellation and release of Portal sessions, PipeWire streams and file descriptors.

Do not start Phase 3 or any later implementation until the user explicitly authorizes it.
Do not adopt the dev-only OCR Spike tooling as product dependencies without the normal
dependency/license review. Do not commit or push without explicit user authorization.
