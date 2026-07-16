# Phase 6 Dependency and Prerequisite Audit

Date: 2026-07-17

Status: **Gate 0 passed; no tool installation or upgrade is required.**

## Environment

`just doctor` passed every build and capture prerequisite on the reference
Ubuntu 26.04 GNOME Wayland machine. The verified pins are Rust/Cargo 1.93.1,
Flutter 3.44.6, Dart 3.12.2 and GTK 3.24.52. The audit did not install or
upgrade a system package, SDK, global tool or project-scoped tool.

## Scheduler decision

Adopt `fsrs =6.6.1` with `default-features = false` behind the project-owned
`gla-srs` contract.

- Upstream: <https://github.com/open-spaced-repetition/fsrs-rs>
- Release source commit: `85df5bec9e2e8c50fece9bd7821fec52371ae20e`
- License: BSD-3-Clause
- Algorithm/API fit: 21-parameter FSRS-6, `MemoryState` and one
  `next_states()` call returning all four rating outcomes
- Compatibility: a release build using that API passed on pinned Rust 1.93.1
- Normal graph: 42 resolved packages in the isolated audit, including
  `ndarray 0.17.2`, `rayon 1.12.0`, `priority-queue 2.7.0`, `rand 0.10.2`,
  `serde 1.0.228`, `snafu 0.9.1` and `strum 0.28.0`; the optimizer's `burn`
  graph is dev-only and is not linked into a consumer
- Size check: with strip, LTO, one codegen unit and panic abort, a minimal
  release binary calling `next_states()` was 348,920 bytes versus a
  320,248-byte empty baseline, a 28,672-byte increase on this toolchain
- Advisory audit: cargo-deny 0.20.2 reported advisories and sources clean for
  the isolated locked normal graph

`priority-queue 2.7.0`, pinned by `fsrs`, is dual-licensed
`LGPL-3.0-or-later OR MPL-2.0`. GLA selects MPL-2.0. It is unmodified and GLA's
MVP distribution is source-build only. A future prebuilt distribution must
retain the MPL notice, identify the covered source and make that source
available as required by MPL 2.0 section 3.2. Modifying covered files requires
a fresh review.

Reject `rs-fsrs 1.2.1` as the scheduler-only alternative. It compiled on the
pinned toolchain and its direct graph is much smaller, but its published code
uses 19 default weights and a fixed `-0.5` decay, which is FSRS-5 behavior. It
cannot satisfy the plan's versioned FSRS-6 conformance/replay contract and may
not be substituted silently.

## Native file selection decision

Adopt the Flutter-published `file_selector 1.1.0` package, BSD-3-Clause. Pub
resolved the endorsed Linux implementation `file_selector_linux 0.9.4`, also
BSD-3-Clause, plus `file_selector_platform_interface 2.7.0` and
`cross_file 0.3.5+4`. The exact temporary dependency graph completed a real
Flutter Linux debug build on Flutter 3.44.6/Dart 3.12.2/GTK 3.24.52.

Flutter will only select an open/save path. Rust retains responsibility for
archive validation and I/O. The alternative is a project-owned GTK chooser or
new Portal adapter; both add platform code without improving the supported
Linux flow.

## Archive dependency decision

Reuse `zip =8.6.0` with `default-features = false` and only
`deflate-flate2-zlib-rs`. The current feature graph contains Deflate support
and no ZIP crypto or unrelated codec. The existing API exposes bounded entry
metadata and streaming readers/writers; production restore will still reject
encrypted entries, unsafe names, duplicate normalized paths, symlinks,
unsupported compression and size-limit violations before extraction.

Existing pinned `sha2 0.11.0`, `chrono 0.4.42`, `tempfile 3.27.0` and
`rusqlite 0.39.0` cover hashing, time, tests/staging and SQLite Backup API.
Phase 6 expands their documented purpose but requires no new system runtime.

## Commands and observed results

- `just doctor`: passed all checks
- isolated `cargo build --release` for `fsrs 6.6.1`: passed
- isolated `cargo tree --locked --edges normal`: 42-package scheduler graph
- isolated cargo-deny advisories/sources: passed; license policy identified
  the documented MPL-2.0 choice for `priority-queue 2.7.0`
- temporary `flutter pub get`: resolved `file_selector 1.1.0` and
  `file_selector_linux 0.9.4`
- temporary `flutter build linux --debug`: built `bundle/gla` successfully

Project manifests and lockfiles are updated only when the corresponding
authorized implementation slice begins. The full workspace license/SBOM gates
must be rerun after those updates.
