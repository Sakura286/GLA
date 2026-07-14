# Codex Handoff

## Project

Working codename: **Galgame Language Assistant (GLA)**

Repository root: `/home/infinity/Project/GLA`

The repository currently contains design/handoff material only. No Flutter or Rust product code has been created yet.

Primary design: `todo/initial-design.md`

Immediate task: `todo/NEXT_TASK.md`

## Product in one paragraph

GLA is a Linux-first Galgame Japanese-learning assistant. It captures a user-selected Steam/Proton game window through Wayland portals, watches a configured dialogue region, runs local Japanese OCR after the text stabilizes, performs local tokenization/dictionary lookup/furigana, lets the user collect vocabulary with sentence and screenshot context, schedules reviews with FSRS, and optionally calls an OpenAI-compatible API for structured translation and grammar analysis under a user-defined cost cap.

## Confirmed MVP boundary

Included:

- Ubuntu 26.04 LTS + GNOME Wayland.
- Sample game: Steam/Proton `Fate/stay night REMASTERED`, App ID `2396980`.
- XDG ScreenCast Portal + PipeWire capture.
- User-selected normalized dialogue region.
- Automatic change/stability detection plus manual GlobalShortcuts hotkey.
- Always-on-top side panel, not an in-game overlay.
- Local OCR, local Japanese analysis, furigana and multi-dictionary lookup.
- User-confirmed vocabulary collection with text/game/screenshot context.
- SQLite history, vocabulary, backup and FSRS four-button review.
- OpenAI-compatible provider, structured JSON result, cache and monetary hard cap.
- Source build only, zero telemetry by default.

Excluded from MVP:

- Text Hook/Textractor/Wine memory injection.
- Transparent game overlay.
- Windows or Android runnable builds.
- Accounts/cloud sync.
- Anki integration.
- TTS or game-audio clipping.
- Online game-profile registry.
- Third-party executable plugins.
- Flatpak/AppImage/deb/rpm packaging.
- Support guarantees for other Linux distributions.

## Architecture constraints

- Flutter/Dart owns UI and presentation state.
- Rust owns domain rules, use cases, OCR/NLP orchestration, SQLite, FSRS, AI budget/cache and backup.
- `gla-ffi` must be the sole Dart/Rust boundary.
- Long-running work must not block the Flutter main isolate or an FFI call thread.
- OCR and AI queues must be bounded; stale generation results must be discarded.
- Platform support is capability-based. Keep Linux implementation separate from portable contracts.
- External backends use internal traits/interfaces in MVP; there is no stable public plugin ABI.

## Current observed development environment

Observed on 2026-07-14:

- OS: Ubuntu 26.04 LTS.
- Desktop: GNOME Shell 50.1.
- Session: Wayland (`wayland-0`), with XWayland display `:0` also present.
- Portal interfaces observed: ScreenCast, Screenshot, GlobalShortcuts.
- Portal services observed: GNOME, GTK and core xdg-desktop-portal services running.
- GPU: AMD Radeon RX 9060 XT; this is optional acceleration, never a requirement.
- Rust/Cargo: 1.93.1.
- CMake: 4.2.3.
- Ninja: 1.13.2.
- pkg-config: 2.5.1.
- Flutter/Dart and Clang were not installed at the time of inspection.
- Steam executable: `/usr/games/steam`.
- User reported purchasing the sample game and starting its download; installation completion and library location must be rechecked before capturing fixtures.
- Codex CLI: 0.144.1 at `/home/infinity/.local/bin/codex`.
- Standalone Codex OAuth file exists at `~/.codex/auth.json`; never print or inspect its secret content.

Environment observations may become stale. Re-run a doctor script rather than assuming them indefinitely.

## Risk-first execution order

Do not start by building every screen.

1. Establish minimal Flutter Linux + Rust workspace and one tested FFI health check.
2. Build an offline OCR benchmark harness.
3. Capture local, non-committed Fate screenshots and transcribe ground truth.
4. Compare legally usable local OCR model candidates on accuracy and CPU latency.
5. Only after the OCR path is viable, proceed to persistence, live Portal capture and full UI.

Candidate acceptance target for the sample game:

- Character error rate (CER) no more than 1%.
- Exact-sentence accuracy at least 90%.
- Stable frame to local OCR/token/furigana result no more than 1.5 seconds on ordinary CPU.

These are candidate thresholds, not fabricated current results. The benchmark may justify revising them, but any change must be documented.

## License status

The main project license is intentionally undecided pending an audit.

Preliminary candidates, not final approval:

- `ashpd`: MIT.
- `flutter_rust_bridge`: MIT.
- `ort`: Apache-2.0 according to GitHub metadata.
- PaddleOCR source: Apache-2.0; each model weight still needs its own model-card audit.
- `manga-ocr` source: Apache-2.0; weight/data terms still need confirmation.
- `vibrato`: Apache-2.0 according to GitHub metadata.
- `lindera`: MIT according to GitHub metadata.
- `fsrs-rs`: BSD-3-Clause.
- JMdict-family/Jitendex data is a CC BY-SA 4.0 candidate and requires correct attribution/share-alike handling.
- Yomitan itself is GPL-3.0. Do not copy its implementation into a potentially permissive core. Format compatibility may be implemented independently or investigated through the MIT-licensed `yomitan-import` project.
- No Chinese-definition or Japanese-definition dictionary has been approved for redistribution yet.

Every adopted item needs a recorded upstream URL, exact version/hash, license text, purpose and redistribution decision.

## Data and security invariants

- Preserve raw OCR text and user-corrected revisions separately.
- Derived analysis records the input revision and engine/model/config version.
- One lexeme/reading/sense note can own multiple examples.
- Review logs are append-only; current schedule is a separate snapshot.
- Money must use integer minor units or decimal, never floating-point accumulation.
- API keys live in the system keyring only.
- AI/model output is untrusted data and must be schema-validated, length-limited and safely rendered.
- Active WAL databases are backed up via SQLite Backup API, not raw file copy.
- Temporary OCR images are deleted; only explicitly collected/marked screenshots persist.

## Communication expectations

- Distinguish verified results from assumptions.
- Show exact build/test/benchmark output summaries.
- If Portal, game installation, model download or licensing blocks the intended route, stop and report the blocker; do not replace it with synthetic success claims.
- Keep the working tree inspectable and avoid broad unrelated edits.
