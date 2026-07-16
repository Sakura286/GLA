# GLA developer task runner. Requires: flutter, dart, cargo on PATH.
# See scripts/doctor.sh (`just doctor`) for the full prerequisite check.

# Project-scoped, version-pinned flutter_rust_bridge code generator.
# Installed by `just install-tools`; not committed (see .gitignore).
frb_codegen := justfile_directory() / ".tooling/bin/flutter_rust_bridge_codegen"
frb_version := "2.12.0"
deny := justfile_directory() / ".tooling/bin/cargo-deny"
cyclonedx := justfile_directory() / ".tooling/bin/cargo-cyclonedx"

# List available recipes.
default:
    @just --list

# Report toolchain versions and Linux capture prerequisites (read-only).
doctor:
    ./scripts/doctor.sh

# Install the pinned flutter_rust_bridge code generator into ./.tooling.
# Only needed to run `just generate`; the generated sources are committed.
install-tools:
    cargo install --locked --version {{frb_version}} --root {{justfile_directory() / ".tooling"}} flutter_rust_bridge_codegen

# Regenerate the Dart/Rust bridge. This is the ONLY supported regeneration
# entry point. Do not hand-edit generated files. Running twice must be a no-op.
generate:
    cd app && {{frb_codegen}} generate

# Static analysis: Rust format + clippy, Dart format + flutter analyze.
analyze:
    cargo fmt --all --check
    cargo clippy --all-targets -- -D warnings
    cd app && dart format --output=none --set-exit-if-changed .
    cd app && flutter analyze

# Run Rust unit tests and Flutter widget tests.
test:
    cargo test
    cd app && flutter test

# Run the Linux integration test against the real generated Rust bridge.
integration-test:
    cd app && flutter test integration_test -d linux

# Build the Linux debug bundle.
build:
    cd app && flutter build linux --debug

# Audit the locked Rust dependency graph against deny.toml.
audit-dependencies:
    {{deny}} --locked check advisories bans licenses sources

# Generate strict CycloneDX 1.5 JSON SBOMs for all Rust workspace crates.
sbom:
    {{cyclonedx}} cyclonedx --format json --spec-version 1.5 --license-strict

# Launch the app on the Linux desktop.
run:
    cd app && flutter run -d linux
