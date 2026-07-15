# GLA: build the Rust FFI crate (crates/gla-ffi) into libgla_ffi.so and bundle
# it with the Flutter Linux app.
#
# This intentionally replaces flutter_rust_bridge's default cargokit
# integration, which shells out to `rustup run <toolchain> cargo ...`. GLA uses
# the distribution's system Rust toolchain (no rustup), so we invoke `cargo`
# directly. MVP targets Linux only; other platforms are out of scope.
cmake_minimum_required(VERSION 3.10)

set(PROJECT_NAME "gla_ffi")
project(${PROJECT_NAME} LANGUAGES CXX)

# Locate the Cargo workspace / crate relative to this file: repo_root/crates.
# Flutter builds plugins through a symlink under linux/flutter/ephemeral, so
# resolve the real path (REALPATH dereferences the symlink) before walking up
# to the repository root (app/rust_builder/linux -> repo root).
get_filename_component(GLA_PLUGIN_LINUX_DIR "${CMAKE_CURRENT_LIST_DIR}" REALPATH)
get_filename_component(GLA_REPO_ROOT "${GLA_PLUGIN_LINUX_DIR}/../../.." ABSOLUTE)
set(GLA_FFI_MANIFEST "${GLA_REPO_ROOT}/crates/gla-ffi/Cargo.toml")
set(GLA_CARGO_TARGET_DIR "${GLA_REPO_ROOT}/target")

# Map the Flutter/CMake build type to a Cargo profile.
if(CMAKE_BUILD_TYPE STREQUAL "Debug")
  set(GLA_CARGO_FLAGS "")
  set(GLA_CARGO_PROFILE_DIR "debug")
else()
  set(GLA_CARGO_FLAGS "--release")
  set(GLA_CARGO_PROFILE_DIR "release")
endif()

set(GLA_FFI_LIB "${GLA_CARGO_TARGET_DIR}/${GLA_CARGO_PROFILE_DIR}/libgla_ffi.so")

# Build the crate on every Flutter build. Cargo is incremental, so this is
# cheap when nothing changed.
add_custom_target(gla_ffi_cargo ALL
  COMMAND cargo build ${GLA_CARGO_FLAGS}
          --manifest-path "${GLA_FFI_MANIFEST}"
          --target-dir "${GLA_CARGO_TARGET_DIR}"
  BYPRODUCTS "${GLA_FFI_LIB}"
  COMMENT "Building gla-ffi (${GLA_CARGO_PROFILE_DIR}) with system cargo"
  VERBATIM
  USES_TERMINAL
)

# Tell the Flutter plugin tooling which shared library to bundle into lib/.
set(gla_ffi_bundled_libraries
  "${GLA_FFI_LIB}"
  PARENT_SCOPE
)
