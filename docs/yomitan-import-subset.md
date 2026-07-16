# Phase 5 Yomitan Term Dictionary Import Subset

Status: **frozen implementation contract (2026-07-16)**

## Upstream reference

The compatibility reference is Yomitan commit
`2eae7e7b66e8dc1851f84f4d210578e094cedb9b`:

- `ext/data/schemas/dictionary-index-schema.json`;
- `ext/data/schemas/dictionary-term-bank-v3-schema.json`.

Those files use JSON Schema draft 7. GLA implements the narrow subset below;
it does not copy Yomitan GPL implementation code and does not claim support for
all Yomitan dictionaries.

## Accepted archive members

- exactly one ASCII, root-level `index.json`;
- one or more root-level `term_bank_N.json` members, where `N` starts at 1 and
  is contiguous;
- Stored or Deflate compression only; and
- normal, unencrypted files only.

All other members are rejected. This first subset intentionally excludes kanji,
frequency, tag and media banks. Member names must be ASCII and use the exact
lowercase spelling, which also eliminates case-folding and Unicode-normalization
collisions. Absolute names, drive prefixes, NUL, backslashes, empty components,
`.` and `..` are rejected before JSON parsing.

## Accepted `index.json`

`title` and `revision` are required non-empty strings. Exactly one or both of
`format` and its alias `version` may be present, but every present value must be
the integer `3`. If both are present they must agree. Optional `author`, `url`,
`description`, `attribution`, `sourceLanguage` and `targetLanguage` strings are
preserved. Language codes must match the upstream two-or-three lowercase-letter
shape. Update URLs are metadata only and are never fetched by this importer.

Unknown index properties are rejected so schema drift is actionable rather
than silently ignored.

## Accepted term row

Every term row has exactly the upstream v3 eight fields:

1. non-empty text headword;
2. reading string, empty only when identical to the headword;
3. nullable or space-separated definition tags;
4. space-separated inflection rules;
5. finite numeric score;
6. non-empty gloss array;
7. integer sequence number; and
8. space-separated term tags.

Gloss items may be strings or objects with exactly `{"type":"text","text":...}`.
`structured-content`, images, deinflection tuples and unknown object fields are
rejected. No HTML, script, CSS, media path or remote URL reaches the normalized
model. Exact duplicate rows are removed deterministically after banks are read
in numeric order; distinct senses and upstream order are preserved.

## Production limits v1

- source ZIP: 512 MiB;
- members: 4,096;
- total declared and observed expanded bytes: 2 GiB;
- one member: 256 MiB;
- JSON nesting: 64;
- one string: 1 MiB UTF-8;
- term rows: 5,000,000.

Tests inject smaller limits. The importer verifies the source SHA-256 before
opening it, enforces declared limits before decompression and observed limits
while reading, and never extracts archive paths to the filesystem.
