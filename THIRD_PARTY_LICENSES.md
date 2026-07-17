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

- Version: `=2.0.18`
- Upstream: https://github.com/dtolnay/thiserror
- License: MIT OR Apache-2.0
- Purpose: typed domain and SQLite error definitions without a public runtime abstraction
- Distribution: derive-time/product dependency compiled into the Rust core; source from crates.io, locked in `Cargo.lock`
- Rationale: idiomatic zero-cost `std::error::Error` derives with explicit error variants; upgraded from 2.0.12 because the adopted `opencc-rs 0.5.2` requires 2.0.18 or newer
- Alternatives considered: manual `Display`/`Error` implementations; `anyhow` (not suitable for typed library errors)

### uuid (Rust crate)

- Version: `=1.16.0`
- Upstream: https://github.com/uuid-rs/uuid
- License: MIT OR Apache-2.0
- Purpose: strongly typed entity identifiers and canonical UUID v4 generation/serialization; fixed scheduler-config UUID parsing in `gla-application` tests
- Distribution: compiled into the Rust core and app; source from crates.io, locked in `Cargo.lock`
- Rationale: established UUID implementation with explicit v4 and Serde features
- Alternatives considered: project-owned random identifier encoding; integer SQLite identifiers

### chrono (Rust crate)

- Version: `=0.4.42`
- Upstream: https://github.com/chronotope/chrono
- License: MIT OR Apache-2.0
- Purpose: validated UTC timestamps, fixed-millisecond SQLite timestamp
  conversion and Phase 6 local study-day derivation in `gla-domain`; injected
  review-session clocks in `gla-application` tests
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
- Purpose: validate and persist versioned JSON object/array fields at the
  SQLite boundary and parse the frozen Phase 6 conformance fixtures in
  `gla-srs` and `gla-domain` tests
- Distribution: compiled into the Rust core and app; source from crates.io, locked in `Cargo.lock`
- Rationale: canonical Serde JSON implementation with strict parse errors
- Alternatives considered: unchecked JSON strings; `simd-json` (unnecessary complexity and mutable-input API)

### vibrato (Rust crate)

- Version: `=0.5.2`
- Upstream: https://github.com/daac-tools/vibrato
- License: MIT OR Apache-2.0
- Purpose: local Japanese morphological analysis using a separately installed,
  checksum-verified IPADIC resource
- Distribution: compiled into the Rust core and app; source from crates.io,
  locked in `Cargo.lock`; analyzer data is not embedded in the executable
- Rationale: selected by the Phase 5 protocol v2 benchmark with 100.0000%
  boundary F1, passing lemma/reading/range/latency gates, a smaller installed
  resource and complete resource notices
- Alternatives considered: `lindera 4.0.0` with its IPADIC release resource
  (passed corrected quality but was larger, slower when warm and omitted the
  resource license notice); a project-owned tokenizer
- Advisory assessment (2026-07-16): the exact dependency graph includes three
  unmaintained-only advisories with no fixed Vibrato release:
  `RUSTSEC-2025-0141` for `bincode 2.0.1`, `RUSTSEC-2024-0384` for
  `instant 0.1.13`, and `RUSTSEC-2024-0436` for `paste 1.0.15`. GLA does not
  accept bincode input from users or resources and does not invoke Vibrato's
  CRF training/argmin optimization path; it only loads the checksum-pinned
  Vibrato dictionary format and tokenizes local text. `deny.toml` ignores only
  these three advisory IDs. Reassess them when upgrading or replacing Vibrato.

### zstd (Rust crate)

- Version: `=0.13.3`
- Upstream: https://github.com/gyscos/zstd-rs
- License: MIT
- Purpose: stream-decompress the selected Vibrato `system.dic.zst` resource
  into the analyzer engine
- Distribution: compiled into the Rust core and app; source from crates.io,
  locked in `Cargo.lock`
- Rationale: the selected upstream Vibrato resource is distributed in zstd
  format and Vibrato's documented loader accepts a streaming reader
- Alternatives considered: shipping an expanded dictionary; invoking a system
  `zstd` executable; project-owned zstd bindings

### sha2 (Rust crate)

- Version: `=0.11.0`
- Upstream: https://github.com/RustCrypto/hashes
- License: MIT OR Apache-2.0
- Purpose: streaming SHA-256 verification of analyzer and dictionary resources
  before parsing or activation, Phase 6 content-addressed retained-media
  promotion in `gla-application` and Phase 6 scheduler-configuration identity
  hashing in `gla-srs`
- Distribution: compiled into the Rust core and app; source from crates.io,
  locked in `Cargo.lock`
- Rationale: established pure-Rust implementation already present in the locked
  transitive graph, with a streaming digest API and no external runtime
- Alternatives considered: `ring`; invoking `sha256sum`; a project-owned SHA-256
  implementation

### lzma-rust2 (Rust crate)

- Version: `=0.16.5`
- Upstream: https://github.com/hasenbanck/lzma-rust2
- License: Apache-2.0
- Purpose: streaming XZ decoding of the selected Vibrato IPADIC release archive
- Distribution: compiled into the Rust core/app with `default-features = false`
  and only `std,xz`; the encoder is enabled only for synthetic test fixtures;
  source and transitive versions are locked in `Cargo.lock`
- Rationale: pure Rust, Rust 1.85 MSRV, and the unsafe optimization feature is
  disabled for the untrusted archive boundary
- Alternatives considered: system `xz`/`tar` processes (external product
  dependency); `xz2`/liblzma (C ABI and host-library coupling); requiring users
  to unpack the archive manually (incomplete download/install flow)

### tar (Rust crate)

- Version: `=0.4.46`
- Upstream: https://github.com/composefs/tar-rs
- License: MIT OR Apache-2.0
- Purpose: streaming inspection of the exact three-file Vibrato IPADIC archive
  layout after XZ decoding and creation of synthetic hostile fixtures
- Distribution: compiled into the Rust core/app with default xattr support
  disabled; source and transitive versions are locked in `Cargo.lock`
- Rationale: Rust 1.63 MSRV and maintained streaming parser; 0.4.46 includes the
  fix for RUSTSEC-2026-0067. GLA does not call generic unpack: it allowlists exact
  paths and regular-file types, then copies bounded bytes itself
- Alternatives considered: generic archive unpack (unnecessary filesystem
  surface); hand-written TAR parsing; external `tar`

### zip (Rust crate)

- Version: `=8.6.0`, upstream tag commit
  `5bb96b8c81df2df48adaf446aa8724d9f4d70461`
- Upstream: https://github.com/zip-rs/zip2
- License: MIT
- Purpose: bounded parsing of the documented Yomitan-compatible dictionary ZIP
  subset, Phase 6 archive v1 creation/validation, and creation of project-owned
  synthetic test archives
- Distribution: compiled into the Rust core and app with
  `default-features = false` and only `deflate-flate2-zlib-rs`; source from
  crates.io, locked in `Cargo.lock`
- Rationale: exposes encrypted/symlink/normal-file metadata and declared sizes
  needed for rejection before streaming, supports pinned Rust 1.93.1 (MSRV
  1.88), and allows the broad default codec/crypto surface to be disabled
- Alternatives considered: `rawzip` (more security policy left to the caller);
  system `unzip` (external process and extraction surface); hand-written ZIP
  central-directory parsing

### unicode-normalization (Rust crate)

- Version: `=0.1.24`
- Upstream: https://github.com/unicode-rs/unicode-normalization
- License: MIT OR Apache-2.0 (manifest writes the deprecated `MIT/Apache-2.0`
  separator); pulls transitive `tinyvec 1.12.0` + `tinyvec_macros 0.1.1`
  (Zlib OR Apache-2.0 OR MIT), locked in `Cargo.lock`
- Purpose: NFC folding for Phase 6 archive v1 ambiguous-path detection, as
  frozen in `fixtures/phase6/archive-cases-v1.json` (Unicode/case collision
  cases); no other normalization use
- Distribution: compiled into the Rust core and app; source from crates.io,
  locked in `Cargo.lock`
- Rationale: canonical unicode-rs implementation of UAX #15; the frozen
  hostile-archive fixtures require real NFC semantics, which cannot be
  approximated safely with ASCII-only folding
- Alternatives considered: rejecting non-ASCII member paths outright (cannot
  distinguish the frozen NFC/NFD collision pair as `ambiguous_path`);
  hand-written decomposition tables (error-prone duplication of UAX #15 data)

### fsrs (Rust crate)

- Version: `=6.6.1`, release source commit
  `85df5bec9e2e8c50fece9bd7821fec52371ae20e`
- Upstream: https://github.com/open-spaced-repetition/fsrs-rs
- License: BSD-3-Clause
- Purpose: FSRS-6 four-rating state transitions behind the project-owned
  `gla-srs` wrapper; optimizer, simulator, training and fuzzing are unused
- Distribution: compiled into the Rust core/app with default features disabled;
  source from crates.io and exact transitive versions locked in `Cargo.lock`
- Rationale: exposes the 21-parameter FSRS-6 `MemoryState` and deterministic
  four-outcome `next_states()` API required for versioned conformance/replay;
  it compiled and ran on pinned Rust 1.93.1
- Alternatives considered: `rs-fsrs 1.2.1` (MIT and scheduler-only, but its
  published 19-weight/fixed-decay implementation is FSRS-5 and cannot meet the
  frozen FSRS-6 contract); hand-written FSRS (unacceptable provenance and
  conformance risk)
- Transitive license note: pinned `priority-queue 2.7.0` is
  `LGPL-3.0-or-later OR MPL-2.0`; GLA selects MPL-2.0 and does not modify it.
  The MVP is source-build only. Any future prebuilt distribution must retain
  the MPL notice and source-availability information; modifications require a
  fresh review. See `docs/phase6-dependency-audit.md`.

### file_selector (Dart package)

- Version: `1.1.0` (exact); resolved Linux implementation
  `file_selector_linux 0.9.4`
- Upstream: https://github.com/flutter/packages/tree/main/packages/file_selector
- License: BSD-3-Clause
- Purpose: native open/save location selection for Phase 6 manual archive
  import/export; Rust performs all archive I/O and validation
- Distribution: Pub dependencies shipped with the Flutter application and
  locked in `app/pubspec.lock`
- Rationale: Flutter-published, endorsed Linux implementation; its exact graph
  passed a Linux debug build on pinned Flutter 3.44.6/Dart 3.12.2/GTK 3.24.52
- Alternatives considered: project-owned GTK chooser; a new direct
  FileChooser Portal adapter; text path entry

### opencc-rs / opencc-sys / bundled OpenCC

- Versions: `opencc-rs =0.5.2`; `opencc-sys =0.4.3+1.3.1`; bundled OpenCC
  `1.3.1`; common upstream source commit
  `c98e2f0f85caf1767a49cb71067fa52101d29859`
- Upstream: https://github.com/novel-rs/opencc-rs and
  https://github.com/BYVoid/OpenCC
- Licenses: MIT OR Apache-2.0 (Rust crates); Apache-2.0 (OpenCC code and data)
- Purpose: deterministic import-time `t2s` conversion of a separate display and
  search gloss while preserving the original Chinese Wiktionary gloss
- Distribution: Rust wrapper, statically built OpenCC 1.3.1 C++ core and embedded
  `t2s` config/dictionaries are compiled into the Rust core/app and locked in
  `Cargo.lock`; no host OpenCC executable or data directory is used
- Rationale: builds on pinned Rust 1.93.1 with the already approved Clang/CMake
  toolchain, fixes both implementation and conversion data, and has a typed
  in-process API
- Alternatives considered: Ubuntu `libopencc1.1`/data 1.1.9 (host version drift
  and no development metadata); `opencc-rust 1.1.19` (requires a separately
  installed library); an external `opencc` process; project-owned conversion
  tables

### ureq (Rust crate)

- Version: `=3.3.0`
- Upstream: https://github.com/algesten/ureq
- License: MIT OR Apache-2.0
- Purpose: blocking HTTPS transport behind the injectable resource-download
  boundary, with bounded redirects/timeouts and streamed response bodies
- Distribution: compiled into the Rust core/app with `default-features = false`
  and only `rustls`; exact transitive versions are locked in `Cargo.lock`
- Rationale: Rust 1.85 MSRV is below the pinned Rust 1.93.1 toolchain, the API
  provides HTTPS-only redirect policy and end-to-end timeouts, honors standard
  proxy environment variables, and does not require an async runtime
- Alternatives considered: Dart-only download (would duplicate checksum/staging
  policy across the FFI boundary); `reqwest` (async runtime and broader surface);
  external `curl`/`aria2c` processes (not a reliable product dependency)

### tempfile (Rust crate, dev)

- Version: `=3.27.0`
- Upstream: https://github.com/Stebalien/tempfile
- License: MIT OR Apache-2.0
- Purpose: isolated filesystem databases for SQLite migration, WAL and backup integration tests
- Distribution: direct development/test dependency and transitive runtime support for `opencc-rs`, which materializes its pinned embedded conversion config/data in a private temporary directory while constructing a converter; source from crates.io and locked in `Cargo.lock`
- Rationale: race-safe temporary files and directories with automatic cleanup; upgraded from 3.19.1 because the adopted `opencc-rs 0.5.2` requires 3.27.0 or newer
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

### Japanese→Chinese dictionary: Chinese Wiktionary

- Manifest: `resources/manifests/dict-ja-zh-wiktionary.json`
- Source: Chinese Wiktionary (`zh.wiktionary.org`), machine-readable extraction via
  `wiktextract` (MIT) distributed by kaikki.org; Wiktionary dump `2026-07-06`
- License: `CC-BY-SA-4.0 OR GFDL-1.3-or-later` (Wikimedia dual license; reuse under
  either). Derivatives must be CC BY-SA 4.0-or-later with modifications marked
- Attribution: link/URL to the contributed Wiktionary page (its history lists
  authors); cite kaikki.org / Ylonen 2022 for the extraction. License texts are
  bundled with the dataset, not stored in this ledger
- Status: the Phase 5 direct JSONL adapter, OpenCC transform and production
  quality gate passed; the selected reuse route is CC BY-SA 4.0 and its license
  text is stored at `resources/licenses/CC-BY-SA-4.0.txt`. See
  `docs/wiktionary-transform.md`

### Japanese analyzer dictionary: Vibrato IPADIC

- Manifest: `resources/manifests/analyzer-vibrato-ipadic.json`
- Source: Vibrato upstream v0.5.0 precompiled MeCab IPADIC 2.7.0 resource
- License: NAIST-2003 with the upstream modification notice
- Status: selected by the Phase 5 protocol v2 analyzer Spike; separately
  installed and checksum-verified, not committed or embedded
