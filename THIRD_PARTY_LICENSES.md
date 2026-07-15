# Third-Party Dependency Ledger

Record every direct code dependency, SDK, code generator, build tool and copied/adapted shared skill before adoption. Each entry must include an exact version or commit, upstream URL, license, purpose, distribution status, selection rationale and material alternatives.

Transitive package versions are captured by committed lockfiles (`Cargo.lock`, `app/pubspec.lock`) and will be audited with automated license/SBOM tooling; they are not duplicated manually here. OCR models and dictionary datasets use separate resource manifests with their own license files and checksums.

System build tools (Clang, CMake, Ninja, pkg-config, GTK) are recorded with a documented compatibility minimum plus the observed version rather than an exact Ubuntu package pin.

## Development skills

### Hermes Agent test-driven-development skill

- Version: Hermes Agent commit `6409a31a2afd4d49303f39cef8e3a978692d4a95`
- Upstream: https://github.com/NousResearch/hermes-agent
- Earlier source: https://github.com/obra/superpowers
- License: MIT
- Purpose: repository-local RED-GREEN-REFACTOR workflow for production behavior
- Distribution: adapted source is stored at `.agents/skills/test-driven-development/`; retained notices are in its adjacent `LICENSE`
- Rationale: provides a shared TDD workflow for agents that do not ship with an equivalent skill
- Alternatives considered: inline-only rules in `AGENTS.md`; requiring each agent's private TDD workflow

## Direct product dependencies

### flutter_rust_bridge (Rust crate)

- Version: `=2.12.0`
- Upstream: https://github.com/fzyzcjy/flutter_rust_bridge
- License: MIT
- Purpose: runtime support for the generated Rust side of the Dart↔Rust bridge (`crates/gla-ffi`)
- Distribution: compiled into `libgla_ffi.so`, bundled with the app; source from crates.io, locked in `Cargo.lock`
- Rationale: mature, Flutter-Favorite FFI bridge with codegen; matches the design's chosen boundary
- Alternatives considered: hand-written `dart:ffi` + C ABI; `cxx`/`flutter_rust_bridge` v1

### flutter_rust_bridge (Dart package)

- Version: `2.12.0` (exact)
- Upstream: https://pub.dev/packages/flutter_rust_bridge
- License: MIT
- Purpose: runtime support for the generated Dart bindings under `app/lib/src/rust`
- Distribution: pub dependency, locked in `app/pubspec.lock`; version must equal the codegen version
- Rationale / alternatives: as above (Dart counterpart of the runtime crate)

### flutter_lints (Dart, dev)

- Version: `^6.0.0`
- Upstream: https://pub.dev/packages/flutter_lints
- License: BSD-3-Clause
- Purpose: recommended analyzer lint set for the Flutter app (`app/analysis_options.yaml`)
- Distribution: dev-only pub dependency, locked in `app/pubspec.lock`; not shipped
- Alternatives considered: `lints` (Dart core) only; a hand-maintained ruleset

`flutter_test` and `integration_test` are part of the Flutter SDK (below), not separate dependencies. `app/rust_builder/` is project-owned glue generated from the flutter_rust_bridge template and then rewritten for a rustup-free Linux build; it carries the project MIT license.

## Code generators

### flutter_rust_bridge_codegen

- Version: `2.12.0` (exact; equals the runtime version)
- Upstream: https://github.com/fzyzcjy/flutter_rust_bridge
- License: MIT
- Purpose: generates the committed bridge sources (`app/lib/src/rust/*`, `crates/gla-ffi/src/frb_generated.rs`) via `just generate`
- Distribution: project-scoped install into `./.tooling` (git-ignored); not shipped and not required to build/run
- Alternatives considered: global `cargo install`; hand-written bindings

### cargo-expand

- Version: `1.0.123`
- Upstream: https://github.com/dtolnay/cargo-expand
- License: MIT OR Apache-2.0
- Purpose: macro expansion required by `flutter_rust_bridge_codegen generate` (it auto-installs this if absent)
- Distribution: project-scoped install into `./.tooling` (git-ignored); codegen-time only
- Alternatives considered: allowing FRB's automatic global install into `~/.cargo/bin`

## SDKs and build tools

### Flutter SDK

- Version: `3.44.6` (stable channel; pinned in `.flutter-version`)
- Upstream: https://github.com/flutter/flutter
- License: BSD-3-Clause
- Purpose: UI framework and Linux desktop build/runner for `app/`
- Distribution: user-local SDK on `PATH`; not vendored
- Alternatives considered: older stable patches on the 3.44 line (3.44.5 / 3.44.4)

### Dart SDK

- Version: `3.12.2` (bundled with Flutter 3.44.6)
- Upstream: https://github.com/dart-lang/sdk
- License: BSD-3-Clause
- Purpose: language/runtime for the Flutter app
- Distribution: ships inside the Flutter SDK; not separately installed

### Rust toolchain (rustc + cargo)

- Version: `1.93.1` (pinned in `rust-toolchain.toml`)
- Upstream: https://github.com/rust-lang/rust
- License: MIT OR Apache-2.0
- Purpose: compiles `crates/gla-ffi`
- Distribution: distribution (apt) system toolchain; not vendored
- Alternatives considered: rustup-managed toolchain (rejected to keep a single system Rust)

### rustfmt

- Version: `1.93.1` (Ubuntu package `1.93.1ubuntu1`)
- Upstream: https://github.com/rust-lang/rustfmt
- License: MIT OR Apache-2.0
- Purpose: Rust formatting check (`cargo fmt`) in `just analyze`
- Distribution: system package; not shipped

### clippy

- Version: `1.93.1` (Ubuntu package `rust-clippy 1.93.1ubuntu1`)
- Upstream: https://github.com/rust-lang/rust-clippy
- License: MIT OR Apache-2.0
- Purpose: Rust linting (`cargo clippy`) in `just analyze`
- Distribution: system package; not shipped

### just

- Version: `1.45.0`
- Upstream: https://github.com/casey/just
- License: CC0-1.0
- Purpose: task runner (`justfile`)
- Distribution: system package; developer tool, not shipped
- Alternatives considered: `make`; shell scripts

### Clang (system build tool)

- Compatibility minimum: 3.4; observed: `21.1.8`
- Upstream: https://github.com/llvm/llvm-project
- License: Apache-2.0 WITH LLVM-exception
- Purpose: C/C++ toolchain used by the Flutter Linux build
- Distribution: system package; not shipped

### CMake (system build tool)

- Compatibility minimum: 3.13; observed: `4.2.3`
- Upstream: https://gitlab.kitware.com/cmake/cmake
- License: BSD-3-Clause
- Purpose: Flutter Linux desktop build system
- Distribution: system package; not shipped

### Ninja (system build tool)

- Compatibility minimum: 1.10; observed: `1.13.2`
- Upstream: https://github.com/ninja-build/ninja
- License: Apache-2.0
- Purpose: build backend for the Flutter Linux build
- Distribution: system package; not shipped

### pkg-config (system build tool)

- Observed: `2.5.1` (pkgconf)
- Upstream: https://github.com/pkgconf/pkgconf
- License: ISC (pkgconf) / GPL-2.0-or-later (classic pkg-config)
- Purpose: locate GTK and related dev libraries during the Linux build
- Distribution: system package; not shipped

### GTK 3 development files

- Package: `libgtk-3-dev`; observed: `3.24.52`
- Upstream: https://gitlab.gnome.org/GNOME/gtk
- License: LGPL-2.1-or-later
- Purpose: Flutter Linux desktop windowing/toolkit
- Distribution: system package; the app links the system GTK 3 runtime, not vendored

## Resource datasets

Dictionary and model datasets are recorded in resource manifests under
`resources/manifests/`, each carrying its own license, attribution and SHA-256;
those facts are not duplicated here.

### Japanese→Chinese dictionary: Chinese Wiktionary (Phase 1A audited candidate)

- Manifest: `resources/manifests/dict-ja-zh-wiktionary.json`
- Source: Chinese Wiktionary (`zh.wiktionary.org`), machine-readable extraction via
  `wiktextract` (MIT) distributed by kaikki.org; Wiktionary dump `2026-07-06`
- License: `CC-BY-SA-4.0 OR GFDL-1.3-or-later` (Wikimedia dual license; reuse under
  either). Derivatives must be CC BY-SA 4.0-or-later with modifications marked
- Attribution: link/URL to the contributed Wiktionary page (its history lists
  authors); cite kaikki.org / Ylonen 2022 for the extraction. License texts are
  bundled with the dataset, not stored in this ledger
- Status: passed the Phase 1A license/quality Go/No-Go as a conditional GO
  (`docs/dictionary-spike.md`); productization (importer/index) is Phase 5

## Anticipated (not yet adopted)

Record the exact version, upstream, license, purpose and alternatives here when
each is actually added as a dependency.

- **OpenCC** (Apache-2.0): Simplified/Traditional Chinese normalization of the
  Wiktionary glosses (they are Traditional-heavy and script-mixed). To be adopted
  as a direct dependency when the Phase 5 dictionary importer is built.
