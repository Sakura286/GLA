# Phase 4 Reader Side Panel Plan

Status: **complete and verified (2026-07-16)**

## Outcome

Phase 4 delivers the smallest real-game-to-editable-text loop on Ubuntu 26.04
GNOME Wayland:

1. launch the resizable GLA side-panel window;
2. start a reader session and select one game window through ScreenCast Portal;
3. preview one captured frame and select a normalized dialogue region;
4. monitor that region and run local OCR only after it becomes stable;
5. show OCR text, confidence availability, latency and exact model revision;
6. preserve the original OCR text while saving user edits as revisions;
7. navigate persisted session history; and
8. export/import a strict, versioned game-profile JSON document.

Dictionary lookup, Japanese tokenization/furigana, vocabulary, FSRS and AI are
later phases. Phase 4 does not add a transparent overlay or promise
always-on-top behavior.

## Architecture

- `gla-ocr` owns the portable OCR contract, validated result metadata and the
  retained meiki ONNX adapter. Inference stays in Rust and is CPU-capable.
- `gla-application` owns reader orchestration, XDG paths, game-profile JSON,
  bounded background work and stale-generation rejection.
- `gla-storage-sqlite` gains an additive migration for OCR provenance and
  reader-history queries. Original utterances remain immutable.
- `gla-ffi` remains the only Dart/Rust boundary. It exposes async commands and
  a reader event stream; it does not expose PipeWire handles, ONNX sessions or
  SQLite connections.
- Flutter owns presentation state, the capture/region wizard, editable reader
  UI and history navigation. Continuous full-resolution frames never cross
  the bridge; only a bounded preview image does.

## OCR adoption decision

Phase 1B-R selected meikiocr as the user-accepted MVP baseline. Phase 4 adopts
the pinned model files from `resources/manifests/ocr-meikiocr-v0.json` as
separate, replaceable, on-demand resources. They are not committed or embedded
in the executable.

The retained product adapter uses `ort 2.0.0-rc.12` with the official verified
static CPU artifact for ONNX Runtime 1.24.2. An isolated disposable Spike on
2026-07-16 proved that it loads the exact pinned detector and horizontal
recognizer. The Ubuntu 26.04 `libonnxruntime1.23 1.23.2+dfsg-6ubuntu1` also
loaded them but printed thousands of duplicate ONNX schema errors, so the
system runtime was rejected. The official static route needs no additional
system package and avoids runtime-library drift.

The meiki engine implementation is Apache-2.0; its model repositories are
marked LGPL-3.0. GLA downloads/uses the unmodified weights as separately
replaceable data, preserves license/attribution/checksums, does not link them
into the MIT program, and does not claim they become MIT. This is the MVP
engineering compliance posture, not legal advice. Any future bundling or model
modification requires a fresh review.

## TDD slices

1. Strict game-profile JSON round-trip and rejection behavior.
2. OCR contract, pixel conversion/cropping and deterministic result
   postprocessing.
3. Model checksum/load failures, followed by an ignored local-model smoke test.
4. SQLite migration and history/revision/provenance repositories.
5. Reader orchestration with fake capture/OCR boundaries, including stability,
   stale results, bounded work, correction and stop behavior.
6. Real Linux composition and generated FFI commands/events.
7. Flutter widget states and region/editor/history interactions.
8. Real Fate acceptance plus the full repository verification baseline.

Each production behavior follows RED-GREEN-REFACTOR. Real Portal/model tests
remain ignored by default so ordinary automation cannot open authorization UI
or require downloaded LGPL model data.

## Acceptance criteria

- Portal cancellation, missing models, invalid profiles, OCR failure and game
  closure produce actionable UI errors without freezing the main isolate.
- Only one current-generation OCR job can be presented; old work cannot replace
  a newer frame.
- Frame and OCR queues are bounded and stop joins all retained workers.
- OCR original text is never overwritten by correction.
- History order is deterministic and previous/next navigation survives reload.
- A profile round-trip preserves region and monitoring parameters; unknown
  schema versions and fields are rejected.
- The side panel remains usable at narrow and wide supported widths.
- Rust tests, Flutter tests, static analysis, real bridge integration and Linux
  debug build all pass. License and SBOM checks cover every new crate.
