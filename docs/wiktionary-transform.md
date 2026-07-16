# Phase 5 Chinese Wiktionary Transform

Status: **production input and quality gate passed (2026-07-16)**

## Frozen input

GLA consumes the two Japanese-language header buckets listed in
`resources/manifests/dict-ja-zh-wiktionary.json` directly as JSONL. The
Wiktionary dump is dated 2026-07-06 and the adopted kaikki.org extraction is
dated 2026-07-15. It was produced with `wiktextract` commit
`e62056b1f7954ce7b17730606bfa7707b63af3cd` and `wikitextprocessor` commit
`e7887d54f58ea8a33318dbecb8317bba5e62b933`.

The kaikki.org download URLs are mutable. During Phase 5 the traditional-header
file changed after the Phase 1A audit while retaining the same 57,101 lines.
The old Phase 1A checksum remains in `docs/dictionary-spike.md` as historical
evidence; the manifest now freezes the bytes actually used by the production
pipeline. A download is never accepted from its URL or size alone.

## Accepted schema and bounds

The adapter reads one bounded line at a time and requires a JSON object. The
production ceilings are 256 MiB per source, 8 MiB per line, depth 64, 1 MiB per
string, 500,000 accepted entries, and 4,096 senses/forms per source entry.
Checksums are verified before parsing.

Required fields are non-empty `word`, `lang_code`, `lang`, and an array of
`senses`. Only `lang_code=ja` is accepted, and `lang` must match the manifest
bucket. A sense contributes definitions only through a string-valued
`glosses[]`; `examples`, `raw_glosses`, etymologies and relationship fields are
never guessed into definitions. `forms[].form` contributes an additional lookup
key. The complete allowlists are versioned constants in `wiktionary.rs`.
Fields that are recognized but not transformed are intentionally ignored.
Fields outside the frozen top-level, sense or form allowlist are counted in the
sanitized import report, so schema drift is visible without logging content.

## Deterministic transformation

The transform identity is
`wiktionary-transform-v1+opencc-t2s-gla-cleanup-v1`.

1. Validate source checksum, file/line/object bounds and language bucket.
2. Preserve the display headword and collect distinct headword/form lookup keys.
3. Extract only explicit structured gloss strings and distinct sense IDs.
4. Preserve each definition as `original_gloss`; derive `display_gloss` with
   bundled OpenCC 1.3.1 `t2s`.
5. Derive a stable Chinese Wiktionary page URL by UTF-8 percent-encoding the
   headword. Preserve bucket, source line and sense IDs as provenance.
6. Deduplicate on the canonical tuple `(headword, part-of-speech,
   original-glosses)`, merging lookup keys and provenance in sorted order.
7. Sort output deterministically, compute content-derived entry keys, build a
   new immutable SQLite index, run `integrity_check`, then make it read-only.

The index stores original and display glosses separately, plus per-entry page
attribution and provenance JSON. It never executes HTML, archive content or
external media.

## License and attribution decision

GLA selects the **CC BY-SA 4.0** route from Wiktionary's dual-license offer for
this derived resource. Every installed version carries the CC BY-SA 4.0 license
text, the Chinese Wiktionary contributor attribution, the kaikki.org/wiktextract
extraction credit, the stable entry-page link, and an explicit modified marker.
The OpenCC transformation does not replace or erase the original gloss.

This is an engineering compliance record, not legal advice. Missing license or
attribution material is an installation No-Go.

## Production run (sanitized aggregate)

Reference machine, Rust debug test build, 2026-07-16:

- input: 136,698 lines; accepted 119,292 deterministic entries;
- 925 duplicate records merged; 16,481 records skipped for no explicit gloss;
- unknown frozen-schema fields: 0 at every tracked level;
- import: 6,955 ms; immutable-index build: 8,694 ms;
- index: 98,271,232 bytes;
- warmed lookup P95 over the frozen 380-item evaluation: 142 us;
- a second full import and index build from identical inputs produced an equal
  normalized dictionary and a byte-identical SQLite index.

The Phase 1A evaluation file remained unchanged at SHA-256
`ca50e79fad2627f9a0c45f43c8de4a50fc77d68af0f18fc5acb1df3dca89cfd2`.
The production result was:

| Gate | Result | Threshold | Outcome |
|---|---:|---:|---|
| Multi-character general coverage | 168/189 = 88.89% | >= 85% | pass |
| Chinese sense among covered | 323/323 = 100.00% | >= 80% | pass |
| Simplified display quality | 2.0000/2 | >= 1.5/2 | pass |
| Galgame/spoken coverage | 41/45 = 91.11% | >= 70% | pass |
| Warmed lookup P95 | 0.142 ms | <= 100 ms | pass |

The Simplified score is the frozen script-quality measure: a covered item earns
2 when it has CJK definition content and every stored display gloss is stable
under the pinned `t2s` transform, 1 for mixed output, and 0 without Chinese
content. It does not claim an independent semantic review of every definition.
