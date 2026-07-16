# Phase 5 Local Japanese Analysis and Dictionary Plan

Status: **Complete; Gates 0–8, production resources and interactive Fate
acceptance passed (2026-07-16)**

## Outcome

Phase 5 turns the corrected OCR revision from the Phase 4 reader into an
offline, interactive Japanese-learning view on Ubuntu 26.04 GNOME Wayland:

1. analyze the current corrected revision into ordered Japanese tokens;
2. show readings and aligned furigana without inventing uncertain alignments;
3. let the user click a token and query by surface, lemma and reading;
4. show Simplified-Chinese definitions from an installed, audited production
   dictionary, with dictionary identity, version, source and attribution;
5. support multiple installed dictionaries, priority and target-language
   filtering, while treating English and Japanese production data as optional;
6. let the user add, replace and remove deterministic reading overrides; and
7. keep the complete analyze-and-query path local after resources are installed.

The release gate is not satisfied by a fixture or user-imported dictionary. It
requires the audited Chinese Wiktionary candidate to pass the real download,
checksum, install, normalization, index, query, upgrade and attribution flow.

## Scope boundaries

Phase 5 includes local morphology, readings, furigana, dictionary resource
management, secure Yomitan-compatible term-dictionary import, production
Chinese Wiktionary ingestion, lookup, generated FFI and reader UI.

It does not include vocabulary collection, definition snapshots on cards,
FSRS, review UI, AI translation/explanation, OCR language-model correction,
English/Japanese production datasets, executable plugins, cloud services,
screenshots in dictionary requests or support commitments outside the MVP
platform. Those remain in later phases or post-MVP.

## Fixed evidence and inputs

- Design sections 1.4, 1.5, 6, 7 and 11 Phase 5 remain the product source of
  truth.
- Phase 1A selected Chinese Wiktionary Japanese entries as the only audited,
  legally clean MVP JA-to-ZH candidate. Its verdict is conditional on Phase 5
  normalization and production integration.
- The production input is the two disjoint `日语` and `日語` JSONL buckets in
  `resources/manifests/dict-ja-zh-wiktionary.json`, dump date 2026-07-06. Both
  checksums must match before parsing.
- The frozen 380-word Phase 1A evaluation list remains the production quality
  regression set. Its original results and thresholds are not rewritten.
- Phase 2 schema v1 already reserves analysis, token, dictionary, resource and
  reading-override concepts. Phase 5 must add a migration rather than mutate
  old migrations.
- Phase 4 already provides immutable OCR originals, corrected revisions,
  bounded background work and stale-result rejection. Analysis always targets
  a specific revision; it never silently changes OCR text.

An upstream read-only refresh on 2026-07-16 confirmed that Vibrato and Lindera
both load separately distributed dictionary data, that OpenCC provides the
`t2s.json` conversion profile, and that Yomitan dictionaries are imported
resources rather than a stable public plugin ABI. This refresh does not adopt
or pin any dependency. Exact versions, archives, checksums, licenses and
distribution decisions are Gate 1 deliverables and must be recorded in
`THIRD_PARTY_LICENSES.md` before product adoption.

Upstream references inspected for this plan:

- Vibrato: <https://github.com/daac-tools/vibrato>
- Lindera: <https://github.com/lindera/lindera>
- OpenCC: <https://github.com/BYVoid/OpenCC>
- Yomitan dictionaries: <https://yomitan.wiki/dictionaries/>

## Architecture

### Portable Japanese analysis

A new `gla-japanese` crate is created only after the analyzer Spike passes. It
owns:

- the narrow `JapaneseAnalyzer` contract;
- validated analyzer descriptors and analyzed-sentence output;
- UTF-8 byte ranges and token ordering/coverage rules;
- katakana-to-hiragana normalization;
- furigana alignment and `alignment_uncertain` semantics;
- user-reading-override matching; and
- the selected Vibrato-or-Lindera adapter.

Analyzer dictionaries are external, checksum-verified resources. They are not
embedded in the executable merely because the Rust engine is permissively
licensed. No tokenizer work runs on the Flutter isolate or FFI call thread.

### Dictionary pipeline

A new `gla-dictionary` crate owns:

- versioned resource manifests and acquisition contracts;
- streaming checksum and size enforcement;
- staging, validation, normalization and index building;
- independent adapters for Yomitan ZIP and Chinese Wiktionary JSONL inputs;
- the portable lookup contract and deterministic result ranking; and
- install, upgrade, rollback, enable/disable and attribution behavior.

The two formats share a normalized staging model but never share a parser.
Compatibility with Yomitan means a documented, tested term-dictionary format
subset; it does not copy Yomitan GPL code or claim byte-for-byte compatibility
with every Yomitan feature. HTML/script execution is never supported.

### Storage layout

The main application SQLite database remains the source of truth for user data,
dictionary settings, active resource versions, analysis provenance and reading
overrides. Large third-party dictionary content is rebuildable external data.

Each installed dictionary version therefore gets an immutable, versioned
SQLite index under the Rust path service's private XDG data directory. The
index includes its own schema version and manifest metadata and is opened
read-only for queries. A staged index must pass schema, checksum and
`PRAGMA integrity_check` validation before activation.

Activation is atomic:

1. download or copy into a private cache staging path;
2. verify the source checksum before parsing;
3. build and validate a versioned index in staging;
4. atomically rename the staged directory into the data directory;
5. switch the active version in one main-database `Immediate` transaction; and
6. retain the previous version until the switch succeeds, then remove it only
   after no reader holds it.

Cancellation or failure leaves the previously active dictionary queryable.
Absolute paths are not stored in SQLite; the single Rust path service derives
them from validated resource identity and version components.

### Application and UI composition

`gla-application` gains a bounded analysis worker and a dictionary resource
service. It rejects an analysis result unless its revision identity is still
current. Lookup is cancellable and bounded, but does not block capture/OCR.

`gla-ffi` remains the only Dart/Rust boundary. It exposes serializable token,
furigana, dictionary-result, install-progress and error views, not analyzer
handles, archive readers or SQLite connections. Generated sources remain the
only bridge implementation.

Flutter renders ruby/furigana, token hit targets, dictionary results, resource
state and attribution. It does not tokenize, normalize dictionary content,
construct persistent paths or query SQLite. Chinese is the only required
production data; English and Japanese tabs show an explicit not-installed
state unless the user imports compatible data.

## Gate 0: authorization and prerequisite audit

Implementation was explicitly authorized by the user on 2026-07-16. The
repository TDD skill was loaded before production work began.

Before adding dependencies or downloading resource packages:

1. perform a read-only audit of the current toolchain and system libraries;
2. inspect current upstream releases and the full license/provenance chain for
   each engine plus its Japanese dictionary package;
3. compare OpenCC integration options, preferring deterministic import-time
   conversion without invoking an external executable at runtime;
4. inspect exact Yomitan schemas to freeze the supported term-dictionary subset;
5. propose exact dependency/resource versions, URLs, checksums, licenses,
   purposes, distribution status and rejected alternatives; and
6. stop for approval if any system package, user-local SDK, global tool or
   `cargo install` action is required.

Normal Cargo dependency downloads are allowed only after the corresponding
manifest and dependency-ledger change is part of the authorized implementation.

## Gate 1: analyzer selection Spike

### Frozen corpus

Create a redistributable, project-authored corpus before running candidates:

- at least 40 inflection cases;
- at least 30 mixed-kanji/kana and okurigana cases;
- at least 25 katakana, long-vowel and loanword cases;
- at least 25 proper-noun or unknown-word cases;
- at least 20 punctuation, whitespace and Unicode-boundary cases; and
- at least 20 ambiguous reading/furigana cases.

Each case freezes the input, acceptable token boundaries, lemma, reading and
coarse part of speech where those values are unambiguous. Alternative valid
segmentations must be declared before candidate results are inspected.

Additionally, evaluate at least 50 locally retained, corrected Fate utterances.
Their text and sentence-level results remain gitignored; only non-reconstructive
aggregate error counts and the local set hash may enter the report.

### Candidate unit

Benchmark an engine and its exact Japanese dictionary package as one candidate.
Do not compare crate licenses while ignoring the resource license. Use identical
normalization, thread count and measured inputs where the engines permit it.

Record:

- token-boundary micro precision/recall/F1;
- lemma exact accuracy;
- reading exact accuracy on applicable tokens;
- coarse-POS availability and mapping losses;
- unknown/proper-noun failures;
- UTF-8 range and surface reconstruction failures;
- dictionary load time, warmed sentence P50/P95 and peak/RSS delta;
- binary and installed resource sizes;
- pinned Rust compatibility and dependency graph; and
- source-level portability findings. Android cross-compilation is not a Linux
  MVP gate and is attempted only if an already-approved toolchain exists.

### Go/No-Go

The selected candidate must achieve on the committed frozen corpus:

- token-boundary micro F1 >= 98%;
- lemma exact accuracy >= 97%;
- reading exact accuracy >= 97%;
- zero invalid UTF-8 ranges or surface-reconstruction failures;
- warmed P95 <= 50 ms per sentence on the reference i7-12700F; and
- no license/provenance or pinned-Rust blocker.

The local Fate aggregate must show no systematic blocker in the required
classes. If neither engine clears the hard criteria, Phase 5 stops with a
No-Go; do not quietly select the less-bad candidate. Preserve all candidate
results in `docs/japanese-analyzer-spike.md`.

## Gate 2: domain semantics and SQLite migration v3

Write migration tests before migration v3. The migration must preserve and
round-trip existing Phase 4 data and reject future schema versions.

Required semantic changes:

- tokens gain a deterministic ordinal and explicit `alignment_uncertain`;
- token ranges must be ordered, non-overlapping UTF-8 byte ranges whose slices
  equal `surface`; punctuation tokens are allowed;
- analysis provenance records the selected engine, exact dictionary resource
  revision and normalization/config hash;
- reading overrides have one active value for a deterministic key rather than
  allowing ambiguous competing readings;
- the MVP override key is `surface + optional lemma`; overrides are global,
  replaceable and removable. Game-specific/context rules are deferred;
- dictionary metadata separates logical dictionary identity, installed
  versions, active version, target languages, enabled state and priority;
- resource state distinguishes staging, installed, active, failed and removed
  without treating a partial directory as installed; and
- future lexeme/card snapshots can refer to a stable dictionary id plus entry
  key without requiring an installed third-party index forever.

Do not store 126,967 production entries as opaque JSON arrays in the main
database. Existing pre-production dictionary tables must be migrated safely;
old migrations are immutable.

## Gate 3: analyzer, reading and furigana TDD

Implement behavior in RED-GREEN-REFACTOR slices:

1. analyzer descriptor and resource-load failures;
2. ordered tokens, exact UTF-8 ranges and surface reconstruction;
3. lemma, katakana/hiragana readings, POS and conjugation mapping;
4. furigana alignment for kanji, kana, mixed okurigana and repeated segments;
5. kana-only tokens produce no redundant ruby;
6. ambiguous/ateji/unknown alignment is marked uncertain and never fabricated;
7. create, replace, remove and reload reading overrides;
8. override precedence and reanalysis provenance; and
9. bounded application orchestration, cancellation and stale-revision rejection.

The analyzer result is persisted atomically with all of its tokens. A partial
analysis is never presented or left in the database. Correcting an utterance
creates a new analysis run; historical analyses remain associated with their
original revisions.

## Gate 4: secure Yomitan term-dictionary importer

Freeze a compatibility document from the official schemas before coding. The
first supported subset must include `index.json`, ordered `term_bank_*.json`
files, text headwords/readings, plain-text glosses and the tags required to
preserve source meaning. Structured content is accepted only when every node
is explicitly allowlisted and converted to inert presentation data. Scripts,
HTML execution, external media fetches and archive-provided code are forbidden.

Use only synthetic project-owned ZIP fixtures. Tests must cover:

- a valid multi-bank import and deterministic duplicate handling;
- missing/duplicate `index.json`, malformed JSON and schema mismatch;
- unknown or unsupported format versions with actionable errors;
- absolute paths, `..`, backslash ambiguity, NUL and normalized-path collision;
- symlinks or other non-regular entries;
- duplicate ZIP member names and case/Unicode-normalization collisions;
- encrypted entries, truncated archives and checksum mismatch;
- bounded compressed bytes, total expanded bytes, member count, per-member
  bytes, JSON nesting and string length;
- cancellation, disk-full/write failure and process-safe cleanup; and
- no executable content or unescaped HTML reaching Flutter.

Production limits are versioned constants, enforced while streaming and shown
in errors. Tests use lower injected limits so bomb behavior is exercised without
large fixtures. Import builds in staging and becomes visible only after the
complete index passes validation.

## Gate 5: Chinese Wiktionary production pipeline

The production adapter consumes the two manifest-listed JSONL files directly;
it is not routed through the Yomitan parser.

### Deterministic transform

1. stream both files and validate line/object bounds;
2. select Japanese entries and retain stable source-page attribution data;
3. merge the disjoint language-header buckets;
4. normalize lookup keys without replacing display headwords;
5. deduplicate by a documented stable key while retaining provenance;
6. extract structured senses conservatively;
7. preserve the original Chinese gloss;
8. convert a separate display/search gloss to Simplified Chinese with the
   pinned OpenCC `t2s` profile;
9. mark the output as modified and record transform/config versions; and
10. build headword, lemma/variant and reading lookup indexes.

Cleanup must be allowlist-based. Unknown structures remain preserved in
versioned raw provenance or are reported; they are not silently guessed away.
The importer never treats an example sentence as a definition merely because
both are strings.

### License and attribution

Before activation, choose and document the concrete reuse route for the
dual-licensed Wiktionary input. The planned engineering posture is to comply
with CC BY-SA 4.0 for the derived dictionary artifact, mark OpenCC/cleanup
modifications, preserve upstream and extraction attribution, ship the selected
license text with the installed resource, and expose it in Flutter. This is an
engineering compliance plan, not legal advice; unresolved attribution data is
a No-Go rather than an empty string.

### Production quality gate

Run the full frozen Phase 1A evaluation after normalization and lemma-aware
query. Preserve the earlier raw audit and report the new result separately.
The production path must meet:

- multi-character general headword coverage >= 85%;
- Chinese sense presence among covered entries >= 80%;
- mean Simplified-Chinese quality >= 1.5/2;
- Galgame/spoken coverage >= 70%;
- valid provenance/redistribution/attribution for every installed artifact;
- deterministic entry and index counts from identical inputs; and
- warmed local lookup P95 <= 100 ms on the reference machine.

Record cold and warmed query latency, index size and build time without
generalizing the reference machine. If the real package fails any legal or
quality gate, Phase 5 and the MVP remain No-Go; a fixture or user import cannot
replace it.

## Gate 6: acquisition, install and upgrade lifecycle

Use a fake downloader and temporary XDG roots for ordinary tests, followed by
explicit real-package integration tests.

Required behavior:

- user-initiated on-demand download with progress and cancellation;
- HTTPS-only built-in remote URLs, bounded redirects/timeouts and streaming
  checksum verification;
- offline import of the exact approved resource files;
- private directories/files and safe temporary names;
- no source filename may escape the resource staging root;
- identical installed versions are idempotent;
- an upgrade is built beside the active version and switched atomically;
- failed/cancelled upgrades leave the old version active;
- active readers finish against the old immutable index before cleanup;
- disable does not delete, while remove requires explicit user action;
- restart reconciles abandoned staging directories without activating them;
- missing/corrupt index errors identify reinstall as the recovery path; and
- license text and attribution remain available while the version is installed.

Do not print dictionary bodies, real lookup terms or dialogue-bearing paths in
logs, test output, handoff documents or diagnostics.

## Gate 7: lookup semantics

Lookup builds candidates in this order:

1. exact surface;
2. user override reading plus surface;
3. analyzer lemma;
4. analyzer reading;
5. normalized orthographic/CJK variants.

Results are grouped by logical entry and sense, not flattened into anonymous
strings. Ranking is deterministic: user dictionary/priority first, then match
kind, reading agreement, upstream score/order and stable entry key. The result
always retains dictionary id, title, active version, target language, source
entry key, original gloss, display gloss and attribution handle.

Tests cover inflected surface-to-lemma lookup, kana/kanji alternatives,
multiple readings, duplicate senses across dictionaries, disabled dictionaries,
priority changes, language filtering, missing indexes and stable ordering.
No fuzzy search or OCR autocorrection is added in this phase.

## Gate 8: generated FFI and Flutter reader UI

TDD the Flutter behavior with a fake API before real composition:

1. corrected text renders as ordered token hit targets;
2. furigana is visible by default and globally hideable;
3. uncertain alignment is visibly distinguished and accessible;
4. selecting a token shows loading, results, no-match and error states;
5. a new correction clears stale token/lookup presentation until reanalysis;
6. Chinese results identify dictionary source and license/attribution;
7. English/Japanese tabs show imported results or a clear not-installed state;
8. multiple dictionaries respect priority and language filters;
9. reading overrides can be created, replaced and removed;
10. install/upgrade progress is cancellable and failure preserves the old
    active version; and
11. narrow and wide side-panel layouts remain usable with keyboard navigation,
    semantics labels and selectable definition text.

After Rust and widget tests pass, regenerate the bridge only with
`just generate`; run it twice and require the second run to produce no diff.

## TDD implementation order

After Gate 1 and the dependency/resource adoption decisions are approved, use
these independently verifiable slices:

1. migration v3 and domain invariants;
2. analyzer contract plus selected resource loader;
3. token mapping and furigana alignment;
4. deterministic reading overrides;
5. normalized dictionary model and read-only index schema;
6. secure synthetic Yomitan importer;
7. Chinese Wiktionary streaming adapter and OpenCC normalization;
8. lookup/ranking and multiple-dictionary settings;
9. staged resource acquisition/install/upgrade/rollback;
10. bounded application analysis and query orchestration;
11. generated FFI types, commands and events;
12. localized Flutter reader/resource UI;
13. real production-package integration; and
14. real Fate acceptance plus full repository verification.

Each behavior follows RED-GREEN-REFACTOR. Generated sources, manifests and
purely declarative license files do not need artificial RED tests, but the
behavior consuming them does.

## Error and privacy requirements

- Analyzer/dictionary absence is actionable and does not stop capture or OCR.
- Corrupt resources never become active and never silently fall back to stale
  metadata.
- Parse errors report resource id, stage and safe structural location, not
  dictionary body text.
- Lookup and analysis errors do not include corrected dialogue in logs.
- Dictionary download sends only the fixed resource request; no OCR text,
  lookup term, game metadata or telemetry is transmitted.
- No API key or Secret Service work is introduced.
- Local real-game evaluation remains gitignored and only sanitized aggregates
  may be committed.

## Verification matrix

Ordinary deterministic verification:

- `cargo test --workspace`;
- `cargo fmt --all --check`;
- `cargo clippy --workspace --all-targets -- -D warnings`;
- `just test`;
- `just analyze`;
- `just integration-test`;
- `just build`;
- `just doctor`;
- `just generate` twice with no second-run diff;
- pinned `cargo-deny` advisories, bans, licenses and sources checks; and
- strict CycloneDX 1.5 JSON for every workspace crate, validated then removed.

Explicit environment/resource verification:

- both analyzer candidates against the frozen committed and local corpora;
- selected analyzer with its exact installed resource and checksum;
- production Chinese Wiktionary download and offline-import paths;
- full install, query, upgrade, rollback, remove and reinstall lifecycle;
- Phase 1A frozen quality rescore after normalization;
- warm/cold analyzer and query measurements on the reference machine; and
- real Fate Portal -> OCR -> correction -> tokenize -> furigana -> token click
  -> Chinese definition -> attribution -> stop.

Resource/network/Portal tests remain ignored by default so ordinary automation
does not download large data or open desktop authorization UI. Their explicit
commands and real outcomes must be recorded in the final handoff. Acceptance
inspection prints only counts, hashes, timing and invariants, never dialogue or
dictionary bodies.

## Completion criteria

Phase 5 is complete only when all of the following are true:

- the analyzer Spike has a preserved, evidence-backed GO decision;
- every adopted dependency and resource has exact provenance, version,
  checksum, license, purpose and distribution status recorded;
- migration v3 preserves Phase 4 data and all new invariants pass;
- tokenization, readings, furigana and reading overrides work offline;
- the documented Yomitan term-dictionary subset passes hostile ZIP tests;
- the real Chinese Wiktionary production resource passes every legal, quality
  and lifecycle gate;
- multi-dictionary lookup is deterministic and source-preserving;
- generated FFI and localized Flutter interactions pass tests;
- the real Fate offline reading-to-definition loop passes without exposing
  dialogue; and
- the full verification matrix passes with actual output.

At completion, update factual status/handoff material and propose Phase 6, but
do not authorize or implement Phase 6, commit or push without explicit user
direction.

## Planned decision records

Implementation must leave these decisions explicit rather than buried in code:

- selected analyzer and Japanese dictionary package, with rejected candidate;
- tokenizer benchmark protocol and sanitized results;
- selected OpenCC integration/version/config and rejected alternatives;
- supported Yomitan schema/subset and security limits;
- dictionary index schema/version and atomic-upgrade behavior;
- Chinese Wiktionary transformation, deduplication and attribution rules; and
- final production quality and real-machine performance results.
