# Project Handoff

## Project

Working codename: **Galgame Language Assistant (GLA)**

Repository root: `/home/infinity/Project/GLA`

The repository currently contains design/handoff material only. No Flutter or Rust product code has been created yet.

Primary design: `todo/initial-design.md`

Immediate task: `todo/NEXT_TASK.md`

## Current status

- **Phase 0 (minimal bridge) is complete and verified** on the reference machine (2026-07-15). The repository now has a Flutter Linux shell (`app/`, Dart package `gla_app`, executable `gla`, application id `dev.gla.GLA`) wired to a Rust core (`crates/gla-ffi`) through `flutter_rust_bridge` 2.12.0.
- No implementation task is currently authorized. Completing Phase 0 did not authorize Phase 1; the next Spike (Chinese dictionary or OCR) requires explicit user approval.
- No Git remote is configured, so CI cannot yet be run or verified. Phase 0 intentionally created no CI workflow.
- OCR and dictionary feasibility benchmarks have not started; no result may be claimed.
- Project-owned code and documentation use MIT; every adopted dependency, SDK and tool is recorded in `THIRD_PARTY_LICENSES.md`. Third-party model/dataset resource audits are still pending.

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

## Current observed development environment

Observed and refreshed on 2026-07-14 to 2026-07-15:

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
- Steam executable: `/usr/games/steam`.
- User reported purchasing the sample game and starting its download; installation completion and library location must be rechecked before capturing fixtures.

Environment observations may become stale. Re-run the repository doctor rather than assuming them indefinitely.

## Current blockers

- Phase 0 toolchain is fully installed; no build-tool blockers remain.
- Regenerating the bridge (`just generate`) requires the project-scoped tools from `just install-tools` (`flutter_rust_bridge_codegen` 2.12.0 and `cargo-expand` 1.0.123 under git-ignored `.tooling/`). Building and running do not need them.
- The sample game installation and Steam library location have not been rechecked (Phase 1B).
- No OCR model or Chinese-definition dictionary dataset has passed license and quality review (Phase 1A/1B).
