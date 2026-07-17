# Phase 6 Vocabulary, FSRS, Backup and Restore Plan

Status: **Implementation authorized and in progress (2026-07-17): Gates 0-2
complete, Gate 3 mostly complete, Gate 4 collection services, Gate 5 FSRS
conformance, Gate 6 queue/quota/atomic review, Gate 7 FFI plus localized
collection/review UI and Gate 8 rotating SQLite backups implemented and
tested; the Data tab ships with Gates 9-10; per-gate detail in
`todo/NEXT_TASK.md`**

## Outcome

Phase 6 completes the first durable learning loop on Ubuntu 26.04 GNOME
Wayland:

1. select one dictionary sense for a token in the corrected reader text;
2. confirm the lemma, reading and sense before explicitly collecting it;
3. preserve the selected definition, source provenance, sentence, game,
   speaker when present, and the cropped dialogue image;
4. merge an exact repeated collection into the existing note/card while
   appending the new example;
5. introduce collected cards into a bounded daily review queue;
6. reveal the answer, grade it with Again/Hard/Good/Easy and persist the FSRS
   result atomically;
7. show the actual next-review time in the local timezone; and
8. protect user data with private rotating SQLite backups plus a versioned,
   checksummed manual export/restore archive.

The complete real acceptance loop is:

```text
Fate capture -> OCR -> correction -> token -> dictionary sense -> collect
-> review today -> restart -> review state retained -> export -> isolated restore
```

Phase 6 is divided into two gated delivery groups, but remains one product
phase:

- **Phase 6A:** vocabulary collection, retained media, FSRS scheduling and
  review UI;
- **Phase 6B:** rotating database backups, manual archive export and restore.

Phase 6A passing does not waive Phase 6B. Both groups and the combined real
acceptance must pass before Phase 6 is complete.

## Scope boundaries

Phase 6 includes:

- exact lexeme/sense identity and user confirmation;
- definition and attribution snapshots;
- content-addressed private screenshot storage;
- one recognition card type;
- deterministic FSRS scheduling with four ratings;
- configurable new-card and review limits;
- localized review, vocabulary status and data-management UI;
- private rotating SQLite backups; and
- a versioned manual export/restore format.

It does not include:

- AI-generated definitions, translation or grammar explanation;
- FSRS parameter optimization from user history;
- minute-scale learning/relearning steps outside FSRS;
- sibling burying, leeches, custom card templates or additional card types;
- Anki/APKG/CSV export or synchronization;
- audio, TTS or game-audio capture;
- cloud backup, accounts, encryption or password-protected archives;
- semantic/AI merging of differently worded senses;
- full vocabulary library editing beyond collect, uncollect and recollect; or
- support commitments outside Ubuntu 26.04 GNOME Wayland.

Phase 7 remains the first phase allowed to add an AI provider or keyring
secret. Phase 8 remains responsible for the final diagnostics/privacy audit
and full MVP endurance acceptance.

## Fixed product semantics

These choices are part of the Phase 6 implementation contract. A materially
different choice requires a plan revision before implementation.

### Collection and sense identity

- Collection is always explicit. Looking up a token never creates a note or
  card.
- The user selects exactly one dictionary sense/gloss row, then confirms the
  proposed lemma and reading. Multi-sense cards are outside the MVP.
- The application revalidates the persisted token, revision and dictionary
  sense in Rust. It never trusts a definition string returned by Flutter.
- The exact source identity is
  `dictionary_id + entry_key + sense_ordinal`. Dictionary version, original
  and displayed glosses, attribution URL, license and transform metadata are
  snapshots, not identity fields.
- Current Phase 5 entry keys are content-derived. If an upstream update changes
  the entry content, it may produce a new exact source identity. Phase 6 does
  not pretend to infer that two changed definitions are semantically equal.
- A user-edited/custom definition gets a separate project-owned sense key and
  is marked as user modified. It is never attributed as verbatim dictionary
  text.
- Note identity is the confirmed normalized `lemma + reading`. Unknown reading
  remains the existing empty-string representation.
- Recollecting the same exact sense restores a soft-deleted card and preserves
  its card ID, review state, review log and original card definition snapshot.
- Recollecting from another utterance appends an example. It does not create a
  second recognition card.
- Uncollecting soft-deletes the card; it does not erase immutable review
  history, the lexeme note or examples that may still be referenced.

### Card presentation

- The recognition-card front shows the Japanese term and collected sentence.
  Reading, definition and furigana are hidden until answer reveal.
- The answer shows reading, selected definition snapshot, game, optional
  speaker, source attribution and the private cropped image when available.
- The first collected example is the card's primary example. Later examples
  remain attached and may be viewed, but Phase 6 does not rotate them
  automatically.
- Dictionary removal or upgrade cannot make an existing card unreviewable.

### Review and time behavior

- A newly collected active card has no FSRS memory state and is due
  immediately. It can therefore be introduced and reviewed on the collection
  day.
- Phase 6 has no minute-scale learning/relearning queue. After a rating, the
  FSRS interval is rounded to the nearest whole day, clamped to at least one
  day and at most the configured maximum.
- Due instants are exact UTC instants calculated from the accepted review time
  plus the scheduled whole-day interval. Display uses the current local
  timezone.
- The default desired retention is `0.90`; the default maximum interval is
  `36500` days. Phase 6 exposes daily limits, but not parameter optimization or
  arbitrary FSRS parameter editing.
- Default limits are 20 new cards and 200 due reviews per local study day.
  Values from 0 through 9999 are accepted; zero disables that queue class.
- Due reviews are selected before new cards. Due-review ordering is
  `due_at, card_id`; new-card ordering is `created_at, card_id`.
- The new-card limit counts accepted first reviews, not collections, previews
  or answer reveals. The review limit counts accepted ratings for cards whose
  review count was already nonzero before the rating. One card consumes at most
  one slot in the Phase 6 daily queue because there are no intraday steps.
- A review session freezes its local `study_day`, UTC offset and card list.
  Crossing local midnight invalidates the remaining session and rebuilds it
  under the new day before another answer is accepted.
- SQLite stores canonical UTC timestamps. Each immutable review log also stores
  the frozen local `study_day` and UTC offset used for quota accounting, so a
  later timezone change cannot reclassify historical reviews.

### Backup behavior

- The SQLite database remains the only source of truth for structured user
  data. Active databases are never copied with a generic filesystem copy.
- Automatic backup uses the SQLite Backup API, runs at most once per local day
  after the first successful user-data mutation, and retains the newest seven
  valid daily backups.
- A mandatory safety backup is made before a restore, independent of the
  seven-file daily rotation.
- Manual export is not encrypted. Before writing, the UI explicitly warns that
  the archive may contain dialogue, screenshots, learning history and imported
  personal dictionary content.
- The manual archive contains a SQLite snapshot, referenced collected media,
  active game-profile configuration, user-imported personal dictionaries and a
  manifest. It excludes cache/runtime data, logs, API keys/keyring material and
  downloadable built-in OCR/analyzer/dictionary resources.
- After restore, excluded downloadable resources may be reported as missing
  and require reinstall. Collected cards remain reviewable from their
  snapshots.
- Export/restore uses an allowlisted, versioned format. It never invokes a
  system `zip`, `unzip`, shell command or executable archive member.

## Fixed inputs and current gaps

- The product source of truth is `todo/initial-design.md` sections 1.4, 1.6,
  1.8, 8.1, Phase 6 and the test matrix.
- Phase 2 created preliminary lexeme, sense, example, media, card, review-state
  and review-log types and repositories. They are foundations, not the final
  Phase 6 application semantics.
- The latest main-database migration is v3. Phase 6 must add migration v4 and
  must not edit v1-v3.
- Phase 5 dictionary indexes already store per-entry sense ordinals, original
  glosses and displayed glosses, but the FFI currently flattens them into two
  string arrays. Phase 6 must expose paired sense rows.
- The Phase 5 FFI caches tokens only in process memory. Collection must resolve
  the persisted token and its revision from SQLite instead of depending on that
  cache.
- The reader currently discards the OCR input frame after recognition and emits
  only OCR text/metadata. It cannot satisfy the collection screenshot contract
  without a new bounded retained-crop path.
- `cards.media_asset_id` can represent the primary image, while repeated
  examples need their own optional media association.
- Existing review repositories can append a log and upsert a state separately.
  Phase 6 requires one atomic review application service.
- Existing `backup_database()` is an online SQLite snapshot primitive only. It
  does not provide permissions, rotation, manifests, archive validation or
  coordinated restore.

## Upstream candidates; no adoption yet

A read-only refresh on 2026-07-16 identified these implementation candidates:

- `fsrs` `6.6.1`, upstream `open-spaced-repetition/fsrs-rs`, BSD-3-Clause,
  with default features empty. It exposes `next_states()` for the four rating
  outcomes but brings normal dependencies including `ndarray`, `rayon`,
  `priority-queue`, `rand`, `serde`, `snafu` and `strum`.
- Flutter `file_selector` `1.1.0`, published by `flutter.dev`, BSD-3-Clause,
  with the endorsed Linux implementation `file_selector_linux` `0.9.4`. It
  supplies open/save dialogs while Rust remains responsible for archive I/O.
- Existing pinned `zip` `8.6.0`, `sha2`, `chrono`, `tempfile` and `rusqlite`
  capabilities appear sufficient for the archive, hashing, time, test and
  SQLite primitives.

This refresh does not add or approve a dependency. Gate 0 must verify the exact
resolved graph, pinned Rust 1.93.1 and Flutter 3.44.6 compatibility, Linux
build behavior, licenses and distribution posture. Every adopted direct
dependency or newly expanded purpose must be recorded in
`THIRD_PARTY_LICENSES.md` before production code uses it.

References inspected:

- <https://github.com/open-spaced-repetition/fsrs-rs>
- <https://docs.rs/fsrs/6.6.1/fsrs/>
- <https://pub.dev/packages/file_selector>
- <https://pub.dev/packages/file_selector_linux>

## Architecture

### `gla-srs`

Create a new portable `gla-srs` crate after Gate 0 passes. It owns:

- the narrow scheduler contract used by the application;
- rating-to-upstream mapping;
- conversion between validated GLA state and upstream `MemoryState`;
- desired-retention and maximum-interval validation;
- interval rounding/clamping policy;
- deterministic four-option preview generation;
- scheduler descriptor/version/config hashing; and
- conformance fixtures and replay tests.

Only the wrapper depends on the selected upstream scheduler. `gla-domain`,
storage, FFI and Flutter do not expose upstream scheduler types. Optimization,
simulation, fuzzed intervals and training APIs remain unused.

### Vocabulary application service

`gla-application` owns collection orchestration. Its input is a persisted token
ID, revision ID, exact dictionary identity/version/entry/sense ordinal and
confirmed lemma/reading. The service:

1. loads the token and follows `token -> analysis_run -> revision`;
2. rejects a mismatched or stale revision;
3. opens the requested still-installed immutable dictionary version;
4. resolves the exact entry and sense again in Rust;
5. prepares the definition/provenance snapshot;
6. promotes an optional retained crop into content-addressed private media;
7. opens one `Immediate` SQLite transaction;
8. creates or reuses the note and exact sense;
9. creates or reuses the example and media association;
10. creates, restores or returns the recognition card;
11. creates the due-now new-card review state when necessary; and
12. commits and returns an explicit `created`, `restored`, `example_added` or
    `already_collected` result.

File and SQLite changes cannot form one filesystem transaction. The media file
is therefore finalized first with content-addressed idempotency. If the SQLite
transaction fails, the unreferenced file is safe and is removed by bounded
orphan reconciliation. A committed SQLite row never points at a partially
written file.

### Review application service

`gla-application` owns a bounded in-memory review session. Rust creates each
prompt and retains the exact four scheduler outcomes behind an opaque prompt
ID. Flutter receives display DTOs, not mutable scheduler state.

Submission supplies the prompt ID and rating. The service:

1. verifies that the prompt belongs to the active review session and study
   day;
2. begins an `Immediate` transaction;
3. reloads the card and state and compares the expected state revision;
4. rejects soft-deleted, already-answered or concurrently changed cards;
5. appends one immutable review log containing the accepted scheduler config
   and before/after state;
6. upserts the new review state and increments its state revision;
7. commits both changes atomically; and
8. invalidates the prompt before returning the accepted next due time.

Buttons are disabled while a submission is pending. Retrying after an unknown
transport/UI outcome returns the already-accepted result for the same prompt
rather than recording a second review.

### Retained crop and media store

The Rust reader worker crops only the selected dialogue region. After a
non-empty accepted OCR result, it produces a bounded deterministic PNG payload
alongside the OCR result inside Rust. Full frames and image bytes never cross
the FFI merely for collection.

When the utterance is persisted, the crop is written with `0600` permissions
under a private XDG cache path keyed by utterance ID. Collection hashes the
encoded bytes with SHA-256 and promotes them atomically to a validated path
under `$XDG_DATA_HOME/gla/media/sha256/`.

- cache names and media paths are derived internally, never supplied by Dart;
- duplicate content reuses one `media_assets` row/file;
- only the selected dialogue crop is retained, never the entire game window;
- clean session stop never promotes an uncollected crop, but the private cache
  remains eligible for a later collection for at most 24 hours;
- startup and bounded periodic cleanup remove cache entries older than that
  fixed limit;
- cleanup is bounded and never follows symlinks; and
- media deletion occurs only when no card/example references the asset.

### `gla-backup`

Create a new portable `gla-backup` crate after Gate 0. It owns:

- rotating-backup naming, validation and retention;
- archive schema v1 and canonical manifest serialization;
- streaming file hashing and size enforcement;
- allowlisted ZIP creation and parsing;
- export staging and destination-safe replacement;
- restore validation, staging journal and crash recovery; and
- reconciliation reports for excluded/missing rebuildable resources.

The Rust path service supplies XDG roots. Flutter may pass a path returned by a
native user file dialog for manual import/export, but it does not construct an
application persistence path or read/write archive content.

### Flutter composition

The app gains localized Reader, Review and Data destinations. Navigation keeps
the reader/capture owner above an `IndexedStack` or equivalent persistent shell
so opening Review does not dispose the reader and stop an active Portal
session.

Flutter owns presentation, answer reveal, keyboard handling, dialogs and file
selection. Rust owns collection validation, queue selection, quota accounting,
scheduling, SQLite, media, backup and archive behavior.

## Gate 0: authorization and prerequisite/dependency audit

The user authorized writing this execution plan on 2026-07-16 and separately
authorized Phase 6 implementation on 2026-07-17.

After separate implementation authorization and before manifest changes:

1. load the repository TDD skill;
2. run a read-only toolchain/doctor audit without installing anything;
3. verify `fsrs 6.6.1` on pinned Rust 1.93.1 and inspect its exact normal
   dependency graph, advisories, licenses and binary-size effect;
4. compare the current full `fsrs` crate with the maintained scheduler-only
   alternative, recording why the selected implementation matches the planned
   FSRS version and conformance requirements;
5. verify `file_selector 1.1.0` and its resolved Linux implementation with the
   pinned Flutter/Dart/GTK environment;
6. confirm whether existing `zip 8.6.0` features support bounded creation and
   parsing without broadening codec/crypto features;
7. record exact versions, upstream URLs, licenses, purposes, distribution
   status, rationale and material alternatives in `THIRD_PARTY_LICENSES.md`;
8. update lockfiles only as part of the authorized implementation; and
9. stop for explicit approval if any system package, SDK, global tool or
   `cargo install` action is required.

A scheduler compile/license/advisory failure is a Gate 0 blocker. Do not
silently substitute an algorithm version or hand-write FSRS.

Gate 0 passed on 2026-07-17. The selected versions, rejected scheduler-only
alternative, compatibility builds, dependency/size/license findings and
distribution obligations are recorded in `docs/phase6-dependency-audit.md`
and `THIRD_PARTY_LICENSES.md`. No tool installation or upgrade was required.

## Gate 1: freeze conformance and security fixtures

Before production behavior, commit project-owned or properly attributed
fixtures that freeze:

- exact source-sense identity and snapshot canonicalization;
- repeated collection, different reading, different sense and user-modified
  definition cases;
- selected-gloss ordinals and dictionary-upgrade behavior;
- FSRS new-card outcomes for all four ratings;
- multi-review rating sequences, overdue elapsed days, retention changes and
  interval cap/rounding;
- local study-day boundaries for positive/negative UTC offsets and DST-like
  offset changes using an injected clock;
- archive v1 manifests and checksums;
- valid minimal export archives; and
- hostile archives with traversal, absolute paths, backslash ambiguity,
  symlinks/non-regular entries, duplicate names, Unicode/case collisions,
  oversized members, excessive member count, truncated data, malformed
  manifests and checksum mismatches.

FSRS expected numeric values must come from the pinned upstream release's
documented example/reference behavior and record the source tag/commit and
license. Comparisons use explicit tolerances for upstream `f32` values; tests
must not merely compare the wrapper to another call into the same wrapper.

Archive limits are versioned production constants and injected at smaller
values in tests. No large bomb fixture is committed.

The project-owned collection, FSRS 6.6.1 numeric, study-day and archive
security fixture specifications were frozen under `fixtures/phase6/` on
2026-07-17. Actual archive bytes remain generated through the future bounded
archive implementation so the checked-in hostile cases never require a large
bomb payload.

## Gate 2: domain semantics and SQLite migration v4

Write migration and domain RED tests first. Migration v4 must preserve v1-v3
data, be atomic, reject future schema versions and leave old migrations
unchanged.

### Vocabulary and media changes

Rebuild or extend the preliminary tables as necessary to add:

- `lexeme_senses.sense_key`, unique per lexeme note;
- source dictionary ID/version, entry key and sense ordinal snapshots;
- original and displayed definition snapshots;
- source title, license, attribution URL and transform/modified metadata;
- an explicit `user_modified` flag;
- `examples.token_id`, validating the collected occurrence when present;
- `examples.media_asset_id`, so repeated examples retain their own crop;
- `cards.primary_example_id`, while retaining one recognition card per exact
  lexeme sense; and
- validated SHA-256, relative-path and media-type constraints on media assets.

Dictionary provenance fields remain optional only for explicitly user-authored
senses. A source-backed collection cannot use empty provenance to bypass the
snapshot contract.

Add or amend resource-origin metadata so archives distinguish built-in
download/offline-install resources from user-imported personal dictionaries.
Existing Phase 5 production resources migrate to the built-in/rebuildable
classification.

### Scheduler configuration and settings

Add an immutable `scheduler_configs` table containing:

- algorithm and wrapper policy version;
- exact upstream crate version;
- canonical parameters JSON and SHA-256 hash;
- desired retention;
- maximum interval days; and
- creation timestamp.

Add a singleton validated review-settings record for new/review daily limits
and the active scheduler config. Changing settings creates/references a new
immutable scheduler config rather than rewriting history.

Extend/rebuild `review_states` with:

- scheduler config ID;
- monotonic `state_revision`;
- nullable `last_reviewed_at` for a new card;
- due UTC instant;
- stability/difficulty;
- elapsed/scheduled whole days;
- review/lapse counts; and
- updated UTC instant.

Extend/rebuild append-only `review_logs` with:

- prompt/idempotency ID;
- scheduler config ID and parameter hash snapshot;
- state revision before and after;
- due instant before and after;
- post-review stability/difficulty and scheduled days;
- accepted UTC review instant;
- local `study_day` and UTC offset minutes; and
- whether the card consumed a new or due-review quota slot.

Migration maps any preliminary rows to an explicit `legacy_unversioned`
scheduler config instead of inventing a false FSRS version. New Phase 6 reviews
always use a fully versioned config.

Required indexes cover active-card exact identity, examples by note/time,
media hash, active due reviews, new-card ordering, study-day quota counts and
review logs by card/time.

## Gate 3: retained crop and content-addressed media TDD

Implement in small RED-GREEN-REFACTOR slices:

1. crop only the configured normalized dialogue region;
2. associate the accepted crop with the exact OCR generation/utterance;
3. deterministic PNG encoding and SHA-256;
4. private cache creation with safe names and `0600` files;
5. atomic promotion into the private content-addressed media store;
6. duplicate-content reuse;
7. missing-cache collection that succeeds without an image and reports that
   fact rather than attaching the wrong frame;
8. clean-stop and stale-startup cache cleanup;
9. orphan media reconciliation after an injected SQLite failure; and
10. reference-aware deletion that never removes shared media.

Queues and retained bytes remain bounded. A slow PNG write cannot create an
unbounded frame backlog or make a stale generation visible.

## Gate 4: exact sense selection and atomic collection TDD

First change the dictionary lookup contract to return paired sense records:

```text
entry identity + term + reading
  -> sense ordinal + original gloss + displayed gloss
```

Then implement:

1. persisted token/revision/source-chain validation;
2. exact dictionary version, entry and sense re-resolution;
3. confirmed lemma/reading validation and normalization;
4. canonical source and user-modified sense keys;
5. source/license/attribution snapshots;
6. note/sense/example/card/new-state creation in one `Immediate` transaction;
7. exact duplicate idempotency;
8. same sense plus new utterance adds an example;
9. different reading or sense creates a distinct note/sense/card as specified;
10. soft-delete and recollect restores the original card and schedule;
11. dictionary upgrade/removal leaves existing cards readable; and
12. concurrent duplicate collection returns one card without leaking a
    partially created graph.

The collection command is allowed after the capture session stops because it
uses persisted token/revision data. An expired in-memory lookup is never the
only copy of information required to validate a collection.

## Gate 5: FSRS wrapper conformance TDD

Adopt the Gate 0 selected exact scheduler release behind `gla-srs` and test:

- `Again=1`, `Hard=2`, `Good=3`, `Easy=4` mapping;
- new state represented as upstream `None`, never fake zero-valued memory;
- conversion of reviewed stability/difficulty with finite/range checks;
- elapsed days as completed nonnegative UTC 24-hour periods since the accepted
  prior review;
- all four next states from the same current state and evaluation instant;
- nearest-whole-day rounding, minimum one day and maximum interval clamp;
- default desired retention and immutable parameter config hash;
- fixed rating-sequence conformance fixtures;
- deterministic repeated output with fuzzing disabled;
- invalid parameters, upstream errors and numeric overflow; and
- replay from stored logs/config to the stored post-review state within the
  declared floating-point tolerance.

Do not store or expose an upstream scheduler object in SQLite/FFI. Persist only
validated project-owned values and the exact config identity needed to explain
or replay them.

## Gate 6: queue, quota and atomic review TDD

Use an injected UTC/local study clock and temporary SQLite databases to test:

1. due reviews precede new cards;
2. deterministic ordering and frozen queue membership;
3. new/review limits including 0, defaults and upper bound;
4. soft-deleted cards and future-due cards are excluded;
5. collection, preview and reveal do not consume a new slot; only the accepted
   first rating does;
6. one opaque prompt produces the same four displayed intervals as the state
   retained for submission;
7. answer reveal is required before rating;
8. log append and state update commit atomically;
9. injected failure leaves neither a log nor a changed state;
10. state-revision conflict and double-submit cannot produce two logs;
11. a retry of an accepted prompt returns its accepted outcome;
12. Again increments lapse count only for a previously reviewed card;
13. local midnight invalidates/rebuilds the remaining queue;
14. timezone changes do not reclassify stored study-day usage; and
15. restart preserves due order, limits, settings and scheduler provenance.

The service returns the accepted `next_due_at`, not a client-side estimate.
Flutter formats it locally.

## Gate 7: generated FFI and localized Flutter UI

TDD Flutter behavior against fake APIs before real composition.

### Reader collection UI

- Dictionary entries render individually selectable sense rows.
- A collect action opens a confirmation sheet/dialog showing editable
  lemma/reading/definition, the selected sense, source and
  screenshot-availability state. Editing the definition marks the snapshot as
  user modified while retaining source provenance separately.
- Loading, success, already-collected, example-added, restored and error states
  are distinct.
- Collected state survives token reselection and app restart.
- Uncollect requires confirmation; recollect restores rather than duplicates.
- Dynamic non-button text and snapshots remain selectable with line breaks.

### Review UI

- Empty, loading, front, answer, submitting, completed and error states are
  covered.
- Space reveals the answer. After reveal, keys 1/2/3/4 select
  Again/Hard/Good/Easy; shortcuts are ignored while focus is in an editable
  text field or a submission is pending.
- Each rating button shows its localized actual next interval/due preview.
- The front hides reading/definition/furigana; the answer reveals them.
- Optional speaker/image/source states do not break narrow layouts.
- Daily progress shows new and due-review consumption separately.
- Limit settings validate and persist through Rust.

### App shell and data UI

- Reader, Review and Data navigation preserves an active reader session.
- Data UI shows last automatic backup, backup failure, export progress,
  restore validation and actionable reconciliation results.
- Export and restore cancellation leave current data untouched.
- Export uses a native save location; restore uses a native open dialog.
- The unencrypted-sensitive-content warning is shown before export and restore.

After Rust and widget tests pass, regenerate the bridge with `just generate`,
run it twice and require no second-run generated diff.

## Gate 8: rotating SQLite backups

Build on the existing SQLite Backup API primitive:

1. serialize backup jobs so only one runs at a time;
2. write into a private state-directory temporary file;
3. run Backup API to completion with bounded progress/cancellation behavior;
4. run `integrity_check` and `foreign_key_check` on the closed result;
5. set file mode `0600`, fsync the file and parent directory, then atomically
   rename to its final UTC-timestamped name;
6. update backup metadata only after validation/rename;
7. retain the newest seven valid daily backups and never delete the only valid
   backup because a new attempt failed;
8. recover/remove abandoned temporary files on startup; and
9. surface backup failures without rolling back the successful user action
   that triggered a background daily backup.

Tests cover concurrent WAL writes, a snapshot corresponding to a complete
commit, busy destination, disk/write failure, corrupt prior backups, rotation,
permissions and deterministic retention ordering.

## Gate 9: archive v1 export

The archive is a ZIP container with an allowlisted root layout such as:

```text
manifest.json
database/gla.sqlite3
config/active-game-profile-v1.json          # when present
media/sha256/<validated-hash>.png           # referenced only
personal-dictionaries/<validated-id>/...    # user-imported only
```

`manifest.json` contains:

- archive schema version;
- application/database schema version;
- creation UTC timestamp;
- app/build version when available;
- every member's relative path, kind, byte length and SHA-256;
- explicit included/excluded category declarations; and
- no absolute source paths, API keys, dialogue excerpts or dictionary bodies.

Export behavior:

1. take and validate an online SQLite snapshot;
2. query that snapshot for the exact referenced media inventory;
3. inventory allowlisted configuration and user-imported resources;
4. reject symlinks, special files, unsafe components and inventory changes;
5. write canonical manifest plus bounded regular files into a private staging
   archive;
6. reopen and fully verify the staged archive;
7. create a non-clobbering random temporary file in the user-selected
   destination directory, stream-copy, fsync and atomically rename;
8. set restrictive permissions where the destination filesystem supports
   them; otherwise show the platform limitation in the pre-export warning; and
9. never overwrite an existing destination without a distinct confirmed
   replace flow.

No cache, runtime, logs, automatic backups, keyring data or downloadable
built-in third-party resource body is discovered by recursive whole-root
walking.

## Gate 10: archive v1 restore and crash recovery

Restore is allowed only when capture, OCR, collection, review, backup and other
restore operations are stopped. It performs no mutation until the entire
archive passes:

- exact supported schema/version checks;
- canonical unique safe paths;
- regular-file-only and no-symlink policy;
- member count, per-member and total expanded-size bounds;
- manifest completeness and no unlisted members;
- byte length and SHA-256 verification;
- SQLite `integrity_check`, `foreign_key_check` and supported migration path;
- media hash/path agreement; and
- personal-resource structural validation.

Before switching data, create and verify a mandatory safety backup. Extract
allowlisted members into private staging without using generic `unpack`.

Config, data and state may be separate filesystems, so Phase 6 must not claim
that one rename can atomically replace all XDG roots. Use a coordinated restore
journal with explicit `prepared`, `switching`, `committed` and cleanup states:

1. stage and validate every target;
2. write/fsync the `prepared` journal;
3. close all database connections;
4. atomically exchange/rename each same-filesystem target while retaining the
   previous target;
5. fsync each parent and advance the journal after every switch;
6. reopen, migrate if supported, and validate the restored database;
7. mark committed, then remove replaced targets; and
8. on startup, deterministically finish or roll back an interrupted switch
   according to the journal and validation state.

Restore never silently skips an invalid member. Rebuildable resources excluded
from the archive are reconciled into an actionable reinstall-required state.
Unknown future archive/database versions are rejected without changing current
data.

## TDD implementation order

After separate implementation authorization and Gate 0 approval, use these
independently verifiable RED-GREEN-REFACTOR slices:

1. committed conformance/security fixtures;
2. migration v4 and domain invariants;
3. retained crop and private media store;
4. paired dictionary sense DTOs and exact resolution;
5. atomic vocabulary collection service;
6. reader collect/uncollect UI;
7. `gla-srs` wrapper and conformance vectors;
8. atomic review service, queue and quotas;
9. generated FFI and review UI;
10. rotating SQLite backup coordinator;
11. archive manifest/export;
12. restore validation/journal/recovery;
13. data-management UI and file selection;
14. combined automated verification; and
15. real Fate collection/review plus isolated export/restore acceptance.

Generated bridge sources, lockfiles, declarative manifests and license text do
not need artificial RED tests. Every behavior consuming them does.

## Error, privacy and security requirements

- Collection failure never modifies OCR text or dictionary resources.
- A stale token/revision/sense produces an actionable reanalyze/relookup error;
  it never collects a nearby result by ordinal alone.
- No dialogue, definition body or screenshot bytes appear in logs, errors,
  handoff evidence or test names.
- Real-game crops remain private user data and never enter Git fixtures.
- Media and archive paths are project-derived validated relative paths; user
  input cannot escape an XDG root.
- Missing media degrades to a text-only card and an explicit state; it never
  substitutes another image.
- Scheduler errors do not append logs or advance state.
- Review logs remain append-only and state updates are conflict checked.
- Backup/export tasks are bounded, cancellable between safe units and never
  run concurrently with restore.
- Archive parsing is streaming/bounded and rejects duplicate or ambiguous
  normalized paths before extraction.
- API keys/keyring secrets are structurally outside every backup inventory.
  Tests place sentinel secrets in excluded roots/providers and verify their
  bytes and names are absent from archives.
- Export warnings state that MVP archives are unencrypted.
- No network request is needed for collection, review, backup or restore.
- Restored third-party personal dictionary material retains its original
  license/attribution; the archive does not relicense it as MIT.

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
- pinned cargo-deny advisories, bans, licenses and sources checks; and
- strict CycloneDX 1.5 JSON for every workspace crate, validated then removed.

Required Rust/domain/storage/application coverage:

- migration v4 upgrade/preservation/rollback/future-version rejection;
- note/sense/example/card identity and concurrent idempotency;
- crop generation, private media, deduplication and cleanup;
- FSRS mapping, numeric conformance, replay and invalid-state handling;
- due/new ordering, quota/day/timezone and double-submit behavior;
- atomic review log/state commit under injected failure/contention;
- WAL-safe rotation and backup validation;
- archive round trip, hostile input, cancellation and crash-journal recovery;
- restore to older/current/future schema fixtures as applicable; and
- secret/cache/runtime/downloaded-resource exclusion.

Required Flutter/widget coverage:

- sense selection and collect confirmation;
- created/already-collected/example-added/restored/error states;
- front/answer privacy and optional metadata/media states;
- four rating buttons, interval labels and keyboard navigation;
- queue-empty/progress/limit/midnight refresh states;
- persistent app navigation during an active reader session;
- export/restore warnings, cancellation, progress and reconciliation; and
- simplified-Chinese localization, accessibility and narrow/wide layouts.

Explicit real/environment acceptance:

1. run the real installed production analyzer/dictionary offline;
2. start a Fate Portal session and recognize a dialogue crop;
3. correct if needed, select a token and one Chinese sense, then collect it;
4. verify privately that the card snapshot, example, game/optional speaker and
   content-addressed crop exist without printing their contents;
5. collect the same exact sense from another utterance and verify one card plus
   two examples;
6. review the new card the same day, reveal the answer, choose one rating and
   verify one log plus the returned due instant;
7. restart the app and verify the accepted state/due time persists;
8. create a rotating backup and validate it;
9. manually export an unencrypted archive after acknowledging the warning;
10. restore that archive into an isolated temporary XDG root, not destructively
    over the reference user's live data;
11. verify counts, hashes, references, review due state, private permissions,
    SQLite integrity and excluded-resource reconciliation; and
12. stop the reader cleanly and confirm no stale crop cache remains.

Real acceptance evidence records only hashes, counts, sizes, timestamps,
permissions and invariants. It never records dialogue, definitions,
screenshots, speaker names or reconstructive manifests.

## Completion criteria

Phase 6 is complete only when all of the following are true:

- Gate 0 dependency/toolchain/license decisions are recorded and approved;
- migration v4 preserves all earlier data and establishes final Phase 6
  invariants;
- exact sense selection and collection are source-validated and idempotent;
- each repeated context appends an example without duplicating the card;
- definition/provenance snapshots survive dictionary upgrade/removal;
- collected crops use private bounded content-addressed storage and cleanup;
- the pinned FSRS wrapper passes attributed conformance vectors;
- review submission atomically appends one log and advances one state;
- new/review limits, local days, UTC due instants and midnight behavior pass;
- localized collection/review UI and keyboard navigation pass widget tests;
- rotating SQLite backups pass WAL, permission, validation and retention tests;
- archive export/restore passes security, secret exclusion and crash-recovery
  tests;
- the combined real Fate collection/review and isolated restore loop passes;
- the full verification matrix passes with actual output; and
- factual handoff/status documents are updated without authorizing Phase 7.

Do not commit, push or begin Phase 7 without separate explicit user direction.

## Planned decision records

Implementation must leave these decisions explicit rather than buried in code:

- selected FSRS crate/version, upstream commit, dependency graph and rejected
  scheduler alternative;
- FSRS wrapper policy version, default parameters, desired retention,
  interval rounding and maximum interval;
- exact note/sense identity and dictionary-upgrade limitation;
- migration v4 schema and legacy-row mapping;
- retained-crop encoding, cache lifetime and media GC rules;
- daily queue/limit/study-day semantics;
- archive schema v1, limits, inventory and exclusion policy;
- rotating-backup trigger/retention behavior;
- coordinated restore journal and crash-recovery protocol; and
- sanitized real acceptance results.
