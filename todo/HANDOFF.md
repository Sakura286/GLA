# Project Handoff

## Project

Working codename: **Galgame Language Assistant (GLA)**

Repository root: `/home/infinity/Project/GLA`

The repository currently contains design/handoff material only. No Flutter or Rust product code has been created yet.

Primary design: `todo/initial-design.md`

Immediate task: `todo/NEXT_TASK.md`

## Current status

- Product design and initial implementation plan exist; no product code has been created.
- Phase 0 has not started.
- No Git remote is configured, so CI cannot yet be run or verified.
- OCR and dictionary feasibility benchmarks have not started; no result may be claimed.
- Project-owned code and documentation use MIT; third-party resource audits are pending.

## Current observed development environment

Observed and refreshed on 2026-07-14 to 2026-07-15:

- OS: Ubuntu 26.04 LTS.
- Desktop: GNOME Shell 50.1.
- Session: Wayland (`wayland-0`), with XWayland display `:0` also present.
- Portal interfaces observed: ScreenCast, Screenshot, GlobalShortcuts.
- Portal services observed: GNOME, GTK and core xdg-desktop-portal services running.
- GPU: AMD Radeon RX 9060 XT; this is optional acceleration, never a requirement.
- CPU: Intel Core i7-12700F, 12 cores / 20 threads; this is the first benchmark reference machine, not a general support baseline.
- Rust/Cargo: 1.93.1.
- CMake: 4.2.3.
- Ninja: 1.13.2.
- pkg-config: 2.5.1.
- Flutter/Dart, Clang and `just` were not installed at the time of inspection.
- Steam executable: `/usr/games/steam`.
- User reported purchasing the sample game and starting its download; installation completion and library location must be rechecked before capturing fixtures.

Environment observations may become stale. Re-run the repository doctor rather than assuming them indefinitely.

## Current blockers

- Flutter/Dart, Clang and `just` are unavailable; installation requires explicit user approval.
- The sample game installation and Steam library location have not been rechecked.
- No OCR model or Chinese-definition dictionary dataset has passed license and quality review.
