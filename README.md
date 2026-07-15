# GLA — Galgame Language Assistant

Linux-first Japanese-learning assistant for Galgames: capture on-screen text,
tokenize/lookup/furigana locally, collect vocabulary and review it with FSRS,
with optional OpenAI-compatible AI enrichment.

The product design and phased plan live in [`todo/initial-design.md`](todo/initial-design.md).
Repository rules are in [`AGENTS.md`](AGENTS.md).

> **Status: Phase 0 (minimal bridge).** This repository currently contains only
> a tested Flutter Linux shell wired to a Rust core through
> [`flutter_rust_bridge`](https://github.com/fzyzcjy/flutter_rust_bridge). No
> OCR, capture, dictionary, review or AI features exist yet.

## Layout

```
app/                     Flutter Linux shell (Dart package `gla_app`, exe `gla`)
  lib/health_screen.dart  Phase 0 screen: renders the Rust health result
  lib/src/rust/           Generated FRB bindings (do not hand-edit)
  test/                   Widget tests (loading/result/error)
  integration_test/       Real Dart -> Rust bridge test (Linux)
  rust_builder/           Local plugin that builds & bundles libgla_ffi.so
crates/gla-ffi/          Rust FFI crate (the only Dart/Rust boundary)
  src/api/health.rs       health_check() + init
  src/frb_generated.rs    Generated FRB glue (do not hand-edit)
scripts/doctor.sh        Read-only environment check
justfile                 Task runner
```

## Prerequisites (Ubuntu 26.04 LTS + GNOME Wayland)

Pinned versions and rationale: [`docs/toolchain.md`](docs/toolchain.md).

- Flutter **3.44.6** stable (bundles Dart 3.12.2) on `PATH`
- System Rust **1.93.1** with `rustfmt` and `clippy` (`/usr/bin/cargo`)
- `clang`, `cmake` (≥3.13), `ninja`, `pkg-config`, `libgtk-3-dev`, `just`

Verify everything at once:

```bash
just doctor
```

## Bootstrap

```bash
# 1. Confirm the toolchain (read-only).
just doctor

# 2. (Only if you will regenerate the bridge) install project-scoped codegen.
just install-tools        # -> ./.tooling (git-ignored)

# 3. Build the Linux debug bundle (compiles gla-ffi via cargo, bundles the .so).
just build
```

## Test

```bash
just test               # Rust unit tests + Flutter widget tests
just integration-test   # Real Dart -> Rust bridge on Linux (proves the FFI)
just analyze            # cargo fmt --check + clippy, dart format + flutter analyze
```

Or run the app:

```bash
just run                # flutter run -d linux
```

You should see a window titled **GLA** showing “gla-ffi bridge is healthy” and
the crate version, produced by the real Rust `health_check()`.

## Regenerating the bridge

Generated sources are committed. After changing the Rust API surface under
`crates/gla-ffi/src/api/`:

```bash
just generate           # the ONLY supported regeneration entry point
```

Running it twice must produce no diff. Do not hand-edit generated files.

## License

Project-owned code and documentation are MIT (see [`LICENSE`](LICENSE)).
Third-party dependencies, SDKs and tools retain their own licenses; see
[`THIRD_PARTY_LICENSES.md`](THIRD_PARTY_LICENSES.md).
