# Phase 5 Prerequisite and Adoption Audit

Status: **Gate 0 complete; adopted dependencies verified without system
installation (2026-07-16)**

## Host audit

`just doctor` passed on the reference Ubuntu 26.04 GNOME Wayland machine.
Observed relevant tools are Rust/Cargo 1.93.1, Clang 21.1.8, CMake 4.2.3,
Ninja 1.13.2, pkg-config 2.5.1, Flutter 3.44.6 and Dart 3.12.2. The pinned FRB
code generator, cargo-expand, cargo-deny and cargo-cyclonedx are already present
under the project-private `.tooling/` directory.

Ubuntu already contains `libopencc1.1` and `libopencc-data` 1.1.9, including
`t2s.json`, but it does not contain the OpenCC CLI, development headers or
pkg-config metadata. Phase 5 will not install them and will not make this
unlocked host runtime part of the product contract.

## Analyzer Spike candidates

The comparison unit is an engine plus its exact Japanese dictionary resource:

1. Vibrato `0.5.2` (MIT OR Apache-2.0), upstream
   <https://github.com/daac-tools/vibrato>, with the upstream v0.5.0
   `ipadic-mecab-2_7_0` precompiled resource. Observed archive SHA-256:
   `4764f983b7c3a9e1cb6a5ee945e00558efd812980e0dad61224f63ee3b0475d9`;
   compressed size 7.34 MiB and installed size 7.7 MiB. The archive includes
   the required `COPYING` and `NOTICE` files.
2. Lindera `4.0.0` (MIT), upstream <https://github.com/lindera/lindera>, with
   release asset `lindera-ipadic-4.0.0.zip`, published SHA-256
   `93a6487fb1313194a83ad0d9af13936b21573935d645137282e65118d921703b`.

Both resources derive from MeCab IPADIC 2.7.0-20070801, so segmentation quality
is compared on equivalent lexical data rather than different dictionaries.
IPADIC is distributed under the NAIST-2003 license. Each downloaded archive's
included notices and actual checksum must be inspected before the Spike runs.

The Lindera archive checksum matched upstream and its installed size is 56 MiB,
but the release archive contains no license/notice file. A retained product
using it would need to install the verified upstream NAIST-2003 notice beside
the resource; this omission counts against it in the selection.

The candidate report must record API compatibility with pinned Rust, dependency
counts, load time, warmed P50/P95, resource size and all frozen quality metrics.
No candidate is adopted merely because its crate builds.

## OpenCC integration candidate

The preferred production candidate is `opencc-rs 0.5.2` (MIT OR Apache-2.0),
upstream <https://github.com/novel-rs/opencc-rs>, using `opencc-sys 0.4.3` and
its bundled official BYVoid/OpenCC source. This route builds with existing
Clang/CMake/Python tooling, embeds a fixed OpenCC implementation/data revision
and avoids invoking an external executable or relying on host OpenCC data.

The retained compatibility build confirmed Rust 1.93.1, bundled OpenCC 1.3.1
and deterministic `t2s` conversion. The host runtime and `opencc-rust 1.1.19`
(requires a separately installed OpenCC library) are rejected because their
runtime/data versions are not controlled by `Cargo.lock`.

## Import and acquisition candidates

The retained implementation uses the exact, narrowly featured dependencies
recorded in `THIRD_PARTY_LICENSES.md`: `zip 8.6.0` for the bounded Yomitan
subset, `ureq 3.3.0` with rustls for HTTPS acquisition, `lzma-rust2 0.16.5`
for XZ streaming and `tar 0.4.46` without generic unpack. Their lockfile,
license, advisory and distribution checks passed.

## Gate conclusion

No system package, user-local SDK, global executable or `cargo install` action
is required. Normal manifest-governed Cargo downloads and checksum-verified
analyzer/dictionary resources may proceed under the user's Phase 5
authorization.

The user approved the versioned benchmark protocol correction on 2026-07-16.
Both candidates passed protocol v2 and Vibrato `0.5.2` was selected with the
audited upstream IPADIC resource. Full measurements and the preserved v1 No-Go
are in `docs/japanese-analyzer-spike.md`.
