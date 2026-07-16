# Phase 5 Chinese Gloss Normalization

Status: **OpenCC compatibility passed; candidate adopted (2026-07-16)**

GLA preserves every accepted Chinese Wiktionary definition as `original_gloss`.
A separate `display_gloss` and lookup value is converted at import time with the
OpenCC `t2s` profile. The transformation identity is
`opencc-1.3.1:t2s:gla-cleanup-v1` and is stored in dictionary index metadata.
This is character/phrase conversion under OpenCC's standard profile, not the
regional `tw2sp` idiom rewrite; for example `軟體` becomes `软体`, not `软件`.

The selected candidate is `opencc-rs 0.5.2` with
`opencc-sys 0.4.3+1.3.1`, all from source commit
`c98e2f0f85caf1767a49cb71067fa52101d29859`. The sys crate contains the official
OpenCC 1.3.1 source and binary conversion dictionaries, so the result does not
depend on Ubuntu's OpenCC runtime/data revision. OpenCC and its data are
Apache-2.0; the Rust bindings are MIT OR Apache-2.0.

Input containing NUL is rejected before the binding boundary because the C API
accepts C strings. Conversion errors report only the transformation stage and
never echo dictionary text.

The focused Rust 1.93.1 compatibility build and deterministic conversion tests
passed on the reference machine. This candidate is adopted for the production
Chinese Wiktionary pipeline.
