# Third-Party Dependency Ledger

Record every direct code dependency, SDK, code generator, build tool and copied/adapted shared skill before adoption. Each entry must include an exact version or commit, upstream URL, license, purpose, distribution status, selection rationale and material alternatives.

Transitive package versions are captured by committed lockfiles (`Cargo.lock`, `app/pubspec.lock`) and will be audited with automated license/SBOM tooling; they are not duplicated manually here. OCR models and dictionary datasets use separate resource manifests with their own license files and checksums.

Rust dependency audit status (2026-07-16): `.tooling/bin/cargo-deny 0.20.2 --locked check advisories bans licenses sources` reports all four checks `ok`. The sole metadata warning is the existing Phase 0 transitive `allo-isolate 0.1.27`, whose manifest uses `license-file` rather than an SPDX expression; cargo-deny identifies its bundled `LICENSE` as Apache-2.0. Phase 4 explicitly permits `CDLA-Permissive-2.0` for the Mozilla/CCADB certificate data in transitive `webpki-roots 1.0.8`, used by the `ort-sys` build-time HTTPS downloader; the license text requires preservation when that data is shared. `.tooling/bin/cargo-cyclonedx 0.5.9 cyclonedx --format json --spec-version 1.5 --license-strict` generated and validated a non-empty CycloneDX 1.5 JSON SBOM for every Rust workspace crate. Some transitive manifests use the deprecated `MIT/Apache-2.0` separator; CycloneDX preserves those as named licenses while cargo-deny resolves and approves their actual license alternatives.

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

### serde (Rust crate)

- Version: `=1.0.228`
- Upstream: https://github.com/serde-rs/serde
- License: MIT OR Apache-2.0
- Purpose: derives stable serialization support for Phase 2 domain value types
- Distribution: compiled into the Rust core and app; source from crates.io, locked in `Cargo.lock`
- Rationale: ecosystem-standard, compile-time serialization with no runtime reflection
- Alternatives considered: hand-written serialization; `miniserde` (smaller feature set and ecosystem reach)

### thiserror (Rust crate)

- Version: `=2.0.12`
- Upstream: https://github.com/dtolnay/thiserror
- License: MIT OR Apache-2.0
- Purpose: typed domain and SQLite error definitions without a public runtime abstraction
- Distribution: derive-time/product dependency compiled into the Rust core; source from crates.io, locked in `Cargo.lock`
- Rationale: idiomatic zero-cost `std::error::Error` derives with explicit error variants
- Alternatives considered: manual `Display`/`Error` implementations; `anyhow` (not suitable for typed library errors)

### uuid (Rust crate)

- Version: `=1.16.0`
- Upstream: https://github.com/uuid-rs/uuid
- License: MIT OR Apache-2.0
- Purpose: strongly typed entity identifiers and canonical UUID v4 generation/serialization
- Distribution: compiled into the Rust core and app; source from crates.io, locked in `Cargo.lock`
- Rationale: established UUID implementation with explicit v4 and Serde features
- Alternatives considered: project-owned random identifier encoding; integer SQLite identifiers

### chrono (Rust crate)

- Version: `=0.4.42`
- Upstream: https://github.com/chronotope/chrono
- License: MIT OR Apache-2.0
- Purpose: validated UTC timestamps and fixed-millisecond SQLite timestamp conversion
- Distribution: compiled into the Rust core and app; source from crates.io, locked in `Cargo.lock`
- Rationale: mature UTC date/time arithmetic and RFC 3339 parsing without platform-specific APIs
- Alternatives considered: `time`; storing unchecked timestamp strings

### rusqlite (Rust crate)

- Version: `=0.39.0`
- Upstream: https://github.com/rusqlite/rusqlite
- License: MIT
- Purpose: Phase 2 SQLite connections, transactions, migrations, repositories and Backup API
- Distribution: compiled into the Rust core and app with `default-features = false` and the `bundled,backup` features; source from crates.io, locked in `Cargo.lock`
- Rationale: direct, well-tested SQLite API with explicit transaction and online-backup support; `0.39.0` is the newest release verified to compile with the pinned Rust 1.93.1 toolchain
- Alternatives considered: `rusqlite 0.40.1` (its `libsqlite3-sys 0.38.1` build script requires the still-unstable `cfg_select!` on Rust 1.93.1); `sqlx` (async/codegen overhead for the serial SQLite worker); `diesel` (ORM/schema machinery beyond the Phase 2 repository design)

### bundled SQLite (via libsqlite3-sys)

- Version: SQLite `3.51.3`, bundled by `libsqlite3-sys =0.37.0` through `rusqlite =0.39.0`
- Upstream: https://sqlite.org/ and https://github.com/rusqlite/rusqlite/tree/master/libsqlite3-sys
- License: blessing/public domain dedication (SQLite); MIT (`libsqlite3-sys` Rust wrapper)
- Purpose: deterministic SQLite build with JSON checks, WAL and online Backup API independent of the host SQLite package
- Distribution: SQLite amalgamation is compiled into `libgla_ffi.so`; transitive wrapper/source versions are locked in `Cargo.lock`
- Rationale: avoids host SQLite feature/version drift and is the supported `rusqlite` bundled path
- Alternatives considered: dynamically linking Ubuntu's SQLite; maintaining a project-vendored amalgamation
- Verification: expected bundled version is taken from the upstream `rusqlite 0.39.0` metadata; Phase 2 verification also queries `SELECT sqlite_version()` from the built library

### serde_json (Rust crate)

- Version: `=1.0.140`
- Upstream: https://github.com/serde-rs/json
- License: MIT OR Apache-2.0
- Purpose: validate and persist versioned JSON object/array fields at the SQLite boundary
- Distribution: compiled into the Rust core and app; source from crates.io, locked in `Cargo.lock`
- Rationale: canonical Serde JSON implementation with strict parse errors
- Alternatives considered: unchecked JSON strings; `simd-json` (unnecessary complexity and mutable-input API)

### tempfile (Rust crate, dev)

- Version: `=3.19.1`
- Upstream: https://github.com/Stebalien/tempfile
- License: MIT OR Apache-2.0
- Purpose: isolated filesystem databases for SQLite migration, WAL and backup integration tests
- Distribution: development/test-only dependency; source from crates.io, locked in `Cargo.lock`; not shipped
- Rationale: race-safe temporary files and directories with automatic cleanup
- Alternatives considered: manually named files under `/tmp`; only in-memory SQLite tests (cannot exercise WAL/backup reopen behavior)

### ashpd (Rust crate)

- Version: `=0.13.12`
- Upstream: https://github.com/bilelmoussaoui/ashpd
- License: MIT
- Purpose: typed async clients for the XDG Desktop Portal ScreenCast and GlobalShortcuts interfaces
- Distribution: compiled into the Linux capture adapter and app; source from crates.io, locked in `Cargo.lock`
- Rationale: maintained Rust-native Portal wrapper with typed session, restore-token, PipeWire FD and shortcut APIs; avoids project-owned D-Bus serialization
- Alternatives considered: direct `zbus` calls (more protocol boilerplate and weaker type coverage); GTK/libportal bindings (C/GLib coupling across the Rust core boundary)

### pipewire (Rust crate)

- Version: `=0.10.0` with the `v1_2_0` API feature
- Upstream: https://gitlab.freedesktop.org/pipewire/pipewire-rs
- License: MIT
- Purpose: consume raw video buffers from the Portal-owned PipeWire remote FD and selected node
- Distribution: compiled into `gla-capture-linux`; dynamically links Ubuntu's PipeWire runtime; source from crates.io, locked in `Cargo.lock`
- Rationale: the Phase 3 Spike negotiated packed BGRA directly on GNOME and captured 30 frames without a conversion pipeline, while using fewer dependency nodes and less cold-build memory than GStreamer
- Alternatives considered: GStreamer `0.25.3` plus `gstreamer-app 0.25.2` (also passed the Spike, but added a conversion/plugin layer and 31 more unique dependency nodes); project-owned PipeWire FFI (unsafe maintenance burden)

### futures-util (Rust crate)

- Version: `=0.3.32`
- Upstream: https://github.com/rust-lang/futures-rs
- License: MIT OR Apache-2.0
- Purpose: await the typed GlobalShortcuts activation signal stream
- Distribution: compiled into the Linux capture adapter and app; source from crates.io, locked in `Cargo.lock`
- Rationale: canonical stream combinators used by `ashpd`; pinning it directly avoids relying on a transitive dependency for imported traits
- Alternatives considered: manual polling of the underlying zbus stream; exposing raw signals to Dart

### tokio (Rust crate, dev)

- Version: `=1.52.3`
- Upstream: https://github.com/tokio-rs/tokio
- License: MIT
- Purpose: run ignored real-Portal smoke tests for the async `ashpd` adapter
- Distribution: development/test-only direct dependency of `gla-capture-linux`; the same version is already locked transitively by `flutter_rust_bridge`
- Rationale: matches `ashpd`'s selected async backend and the existing bridge runtime
- Alternatives considered: ashpd's async-io backend; a test-owned manual Tokio runtime

### ort / ort-sys (Rust crates)

- Version: `=2.0.0-rc.12` with `default-features = false` and the `std,download-binaries,tls-rustls,api-24` features
- Upstream: https://github.com/pykeio/ort/releases/tag/v2.0.0-rc.12
- License: MIT OR Apache-2.0
- Purpose: safe Rust access to CPU ONNX inference for the Phase 4 meiki OCR adapter
- Distribution: compiled into the Rust core and app; the build downloads the upstream attested static ONNX Runtime 1.24.2 CPU artifact selected by `ort-sys` and verifies its pinned SHA-256 from the crate's `dist.txt`; crate sources and transitive versions are locked in `Cargo.lock`
- Rationale: the current maintained `ort` line supports current ONNX Runtime APIs and provides a checksum-verified static Linux artifact, avoiding host runtime drift. A disposable Phase 4 Spike loaded both exact meiki detector/recognizer models successfully. Although this release is an RC, its MSRV is Rust 1.88 (below GLA's pinned 1.93.1), it exposes the required stable inference surface, and pinning the exact release contains API churn.
- Alternatives considered: Ubuntu `libonnxruntime1.23 1.23.2+dfsg-6ubuntu1` (loaded the models but emitted thousands of duplicate ONNX schema errors); `ort 1.16.3` (old inactive stable API/runtime line); `tract` (pure Rust, but model operator compatibility and latency are unproven); a project-owned ONNX Runtime C FFI (unsafe maintenance burden)

### ONNX Runtime (static artifact via ort-sys)

- Version: `1.24.2`, CPU `x86_64-unknown-linux-gnu` artifact SHA-256 `acc1cba79c337594ead1d88ca72516147aa60054c84217b53399a31caa5ba671`
- Upstream: https://github.com/microsoft/onnxruntime/releases/tag/v1.24.2; artifact URL and checksum are pinned in `ort-sys 2.0.0-rc.12/build/download/dist.txt`
- License: MIT
- Purpose: CPU-capable local execution of the pinned meiki ONNX detector and recognizer
- Distribution: downloaded at Cargo build time, checksum-verified by `ort-sys`, and statically linked into `libgla_ffi.so`; it is not a host system prerequisite
- Rationale / alternatives: follows the selected `ort` release and removes the noisy Ubuntu runtime observed in the Phase 4 prerequisite Spike; alternatives are listed in the `ort` entry

### image (Rust crate)

- Version: `=0.25.10` with `default-features = false` and the `png` feature
- Upstream: https://github.com/image-rs/image/releases/tag/v0.25.10
- License: MIT OR Apache-2.0
- Purpose: packed-frame conversion, bounded preview resizing, dialogue-region crops and PNG encoding without introducing OpenCV into the product
- Distribution: compiled into `gla-ocr`/the app; source from crates.io, locked in `Cargo.lock`
- Rationale: Rust-native image buffers and deterministic CPU resize/PNG support with narrowly selected features
- Alternatives considered: OpenCV bindings (large C++ system dependency and much broader API); hand-written resize/PNG encoding; sending full-resolution raw frames to Flutter

### sha2 (Rust crate)

- Version: `=0.11.0` with `default-features = false`
- Upstream: https://github.com/RustCrypto/hashes/tree/sha2-v0.11.0/sha2
- License: MIT OR Apache-2.0
- Purpose: verify installed OCR model files against the committed resource-manifest SHA-256 values before ONNX Runtime loads them
- Distribution: compiled into `gla-ocr`/the app; source from crates.io, locked in `Cargo.lock`
- Rationale: maintained, pure-Rust SHA-2 implementation from RustCrypto with no external runtime
- Alternatives considered: shelling out to `sha256sum` (invalid product dependency/process boundary); trusting path names without integrity verification; a project-owned SHA-256 implementation

### meikiocr algorithm reference (adapted behavior)

- Version: PyPI `meikiocr 0.3.4`, matching the accepted Phase 1B-R runtime
- Upstream: https://github.com/rtr46/meikiocr and https://pypi.org/project/meikiocr/0.3.4/
- License: Apache-2.0 for engine code; model weights are separately LGPL-3.0 and recorded in `resources/manifests/ocr-meikiocr-v0.json`
- Purpose: reference preprocessing, text-line detection/recognition postprocessing, confidence filtering and interval NMS semantics for the retained Rust OCR adapter
- Distribution: no Python package, interpreter or source file is shipped. The Rust implementation is retained with explicit upstream attribution; model files remain separate, unmodified, user-replaceable on-demand resources and are never committed into the executable.
- Rationale: preserves the benchmarked Phase 1B-R behavior while removing the dev-only Python/OpenCV runtime from the product path
- Alternatives considered: embedding the Python Spike environment (not a supported product architecture); invoking the upstream CLI as a child process (MVP executable-plugin/process boundary violation); adopting the lower-accuracy PaddleOCR baseline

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

### cargo-deny

- Version: `0.20.2`
- Upstream: https://github.com/EmbarkStudios/cargo-deny
- License: MIT OR Apache-2.0
- Purpose: automated dependency license, advisory, duplicate and source-policy audit
- Distribution: project-scoped install under `./.tooling/`; development-only and not shipped
- Rationale: one reproducible Cargo-native policy gate over the complete locked dependency graph
- Alternatives considered: `cargo-about` plus `cargo-audit`; manual review of Cargo metadata

### cargo-cyclonedx

- Version: `0.5.9`
- Upstream: https://github.com/CycloneDX/cyclonedx-rust-cargo
- License: Apache-2.0
- Purpose: generate a machine-readable CycloneDX SBOM for the locked Rust workspace
- Distribution: project-scoped install under `./.tooling/`; development-only and not shipped
- Rationale: standard CycloneDX output with Cargo.lock hashes and dependency relationships
- Alternatives considered: Cargo's unstable SBOM precursor; `syft`; a project-owned nonstandard dependency inventory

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

### Flutter localizations SDK component

- Version: `3.44.6` (bundled with the pinned Flutter SDK)
- Upstream: https://github.com/flutter/flutter/tree/3.44.6/packages/flutter_localizations
- License: BSD-3-Clause
- Purpose: generated Simplified Chinese localization resources for the reader UI
- Distribution: ships inside the Flutter SDK; linked into the desktop app
- Alternatives considered: scattered hard-coded UI strings; a project-owned localization framework

### intl (Dart package)

- Version: `0.20.2`
- Upstream: https://pub.dev/packages/intl
- License: BSD-3-Clause
- Purpose: locale-aware message support required by Flutter `gen-l10n`
- Distribution: resolved by Pub and shipped in the Flutter application bundle
- Alternatives considered: hand-written message interpolation; omitting generated localization resources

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

### PipeWire development files

- Package: `libpipewire-0.3-dev`; observed: `1.6.2-1ubuntu1.1` (includes `libspa-0.2-dev` at the same version)
- Upstream: https://pipewire.org
- License: MIT
- Purpose: headers and pkg-config metadata for the Rust `pipewire`/`libspa` system bindings
- Distribution: system build dependency; the app dynamically links the Ubuntu PipeWire runtime

### GStreamer development files (Phase 3 Spike only)

- Packages: `libgstreamer1.0-dev` and `libgstreamer-plugins-base1.0-dev`; observed: `1.28.2-1`
- Upstream: https://gstreamer.freedesktop.org
- License: LGPL-2.1-or-later
- Purpose: build the isolated comparison Spike using `pipewiresrc`, `videoconvert` and `appsink`
- Distribution: system development packages; GStreamer Rust crates are not adopted as product dependencies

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
