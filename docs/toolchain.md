# Toolchain pins

GLA targets Ubuntu 26.04 LTS + GNOME Wayland for the MVP. `scripts/doctor.sh`
(`just doctor`) verifies the machine against these pins without changing it.

## Exact pins (enforced by doctor)

| Component | Pin | Source of truth | Notes |
|-----------|-----|-----------------|-------|
| Flutter (stable) | `3.44.6` | `.flutter-version` | Dart `3.12.2` ships inside it. Latest stable patch on the 3.44 line at Gate 1 (released 2026-07-09). |
| Rust toolchain | `1.93.1` | `rust-toolchain.toml` | Distribution (apt) Rust; no rustup on the dev machine, so `rust-toolchain.toml` is advisory and doctor enforces the version. |
| flutter_rust_bridge (runtime + codegen) | `2.12.0` | `app/pubspec.yaml`, `crates/gla-ffi/Cargo.toml`, `just install-tools` | Runtime crate, pub package and code generator are all `=2.12.0`. Pre-releases are not used. |

## System build tools (compatibility minimum + observed)

These are not pinned to an exact Ubuntu package version; doctor checks a
documented minimum and reports the observed version.

| Tool | Minimum | Observed (2026-07-16) |
|------|---------|-----------------------|
| Clang | 3.4 | 21.1.8 |
| CMake | 3.13 | 4.2.3 |
| Ninja | 1.10 | 1.13.2 |
| pkg-config | any | 2.5.1 |
| libgtk-3-dev | 3.24 | 3.24.52 |
| libpipewire-0.3-dev | 1.2.0 | 1.6.2 (`1.6.2-1ubuntu1.1`) |
| libspa-0.2-dev | matching PipeWire | 1.6.2 (`1.6.2-1ubuntu1.1`) |
| just | any | 1.45.0 |

## Why no rustup / cargokit

The development machine uses the distribution's system Rust (`/usr/bin/cargo`)
rather than rustup. flutter_rust_bridge's default `cargokit` Linux integration
shells out to `rustup run <toolchain> cargo …`, which is unavailable here.
`app/rust_builder/linux/CMakeLists.txt` therefore builds the crate by invoking
`cargo` directly. `rustfmt` and `clippy` are provided as the system packages
matching Rust `1.93.1`.

## Regenerating the bridge

The generated Dart/Rust bridge sources under `app/lib/src/rust/` and
`crates/gla-ffi/src/frb_generated.rs` are committed and must not be hand-edited.
`just generate` is the only supported regeneration entry point. It requires the
project-scoped tools from `just install-tools` (the pinned
`flutter_rust_bridge_codegen` and `cargo-expand`). Running `just generate` twice
must leave no diff.
