# Next Task

Status: **Phase 6 complete and verified (2026-07-17): all gates implemented,
full verification matrix and all twelve real-acceptance steps passed;
awaiting user direction to commit; Phase 7 not authorized**

## Completed Phase 2

Phase 2 fixed the portable data semantics before UI work:

- `crates/gla-domain`: private-field validated types for games/capture, utterance/revision,
  analysis/token, dictionary/lexeme/example, media/card/review, AI usage, resources and
  reading overrides;
- canonical lowercase hyphenated UUIDs and fixed-millisecond UTC RFC 3339 timestamps;
- `crates/gla-storage-sqlite`: WAL/foreign-key connection setup, atomic migration runner,
  migration v1 with exactly 23 tables and 5 immutability/append-only triggers;
- concrete repositories with revision 0, lexeme/sense identity, token-to-revision validation,
  card soft-delete/restore, append-only review logs and AI request/provider/model/session/lifetime
  token aggregation;
- Immediate writer transactions return typed `Busy` without an application-level retry loop;
- SQLite Backup API produces a consistent recoverable snapshot during concurrent WAL writes.

The reviewed plan requested `rusqlite 0.40.1`, but its `libsqlite3-sys 0.38.1` build script
uses `cfg_select!`, which is still unstable on the pinned Rust 1.93.1 toolchain. Phase 2 uses
the newest verified compatible release, `rusqlite 0.39.0` / `libsqlite3-sys 0.37.0`, with
bundled SQLite 3.51.3. The exact rationale and licenses are recorded in
`THIRD_PARTY_LICENSES.md`.

## Phase 2 verification

All completed on 2026-07-16:

- `cargo test --workspace`: 33 Rust tests passed;
- `cargo clippy --workspace --all-targets -- -D warnings`: passed;
- `cargo fmt --all --check`: passed;
- `just test`: Rust suite and 3 Flutter widget tests passed;
- `just analyze`: Rust/Dart formatting, Clippy and Flutter analyzer passed;
- `just build`: Linux debug bundle built successfully;
- `.tooling/bin/cargo-deny 0.20.2 --locked check advisories bans licenses sources`:
  all checks `ok` (one documented transitive license-metadata warning for `allo-isolate`);
- `.tooling/bin/cargo-cyclonedx 0.5.9 cyclonedx --format json --spec-version 1.5
  --license-strict`: non-empty CycloneDX 1.5 JSON validated for every Rust workspace crate.

## Completed Phase 3

Phase 3 added the portable capture contract and the selected narrow GNOME
Wayland implementation:

- the isolated direct PipeWire and GStreamer Spikes both built and captured 30
  real 2560x1440 BGRA frames; direct `pipewire 0.10.0` was selected over
  GStreamer because it needed 84 rather than 115 unique dependency nodes and
  no format conversion on the supported GNOME environment;
- `gla-capture` validates packed frames/stride, maps normalized regions across
  resizes, bounds frame flow with drop-oldest behavior, rejects stale generation
  results, and emits a changed region only after its configured stability wait;
- `gla-capture-linux` probes ScreenCast/GlobalShortcuts, opens a window-only
  Portal session, consumes the owned PipeWire FD on a stoppable worker thread,
  negotiates packed RGB/BGR formats, and explicitly joins/closes worker, flow
  and Portal session;
- restore-token verification selected and restored the Fate window in a second
  session using GNOME restore data, with a passing post-stop FD bound;
- GlobalShortcuts registered `manual-recognize` under `dev.gla.GLA`, received a
  real `Ctrl+Alt+Shift+R` activation, and closes explicitly; missing/failed
  Portal registration returns the required application-button fallback.

Evidence and the host-app identity constraint are recorded in
`docs/capture-spike.md`. Exact dependencies, system libraries and rejected
GStreamer alternative are recorded in `THIRD_PARTY_LICENSES.md`.

## Phase 3 verification

All completed on 2026-07-16:

- `cargo test --workspace`: 44 tests passed; the 2 real-Portal tests remain
  ignored by default so ordinary automation never opens authorization UI;
- both ignored Portal tests were run manually and passed against the reference
  GNOME session: ScreenCast + single-use restore token + FD bound, and
  GlobalShortcuts registration + real activation;
- `cargo clippy --workspace --all-targets -- -D warnings` and
  `cargo fmt --all --check`: passed;
- `just test`: 44 Rust tests plus 3 Flutter widget tests passed;
- `just integration-test`: the real generated Dart-to-Rust bridge test passed;
- `just analyze`: Rust/Dart formatting, Clippy and Flutter analyzer passed;
- `just build`: Linux debug bundle built successfully;
- `just doctor`: all build and capture prerequisites passed, including
  PipeWire/SPA development metadata;
- cargo-deny advisories, bans, licenses and sources all passed; permissive
  PipeWire build-chain licenses are explicitly allowed, with the existing
  `allo-isolate` metadata warning and duplicate-version warnings for
  `getrandom`, `nom` and `shlex` reported;
- valid non-empty CycloneDX 1.5 JSON was generated and checked for all five
  workspace crates, then the generated reports were removed.

## Completed Phase 4 task

Phase 4 is the reader side panel and the smallest real game-to-editable-text
loop defined in `todo/initial-design.md` section 11. The user explicitly
authorized implementation on 2026-07-16. The reviewed execution plan and
acceptance criteria are in `docs/phase4-plan.md`.

Portable OCR/application,
SQLite migration/history, FFI, generated Dart bindings, simplified-Chinese
reader UI, profile import/export, GlobalShortcuts/button fallback, real-model
smoke tests, dependency audit and Linux build are implemented. The final
interactive Fate Portal → region → OCR → correction → history → stop loop was
observed on 2026-07-16; the persisted session ended cleanly, retained immutable
original OCR text plus revisions and provenance, and passed SQLite integrity
checks without exposing dialogue content.

## Completed Phase 5 planning

The user authorized the Phase 5 execution-plan task on 2026-07-16. The completed
plan is `docs/phase5-plan.md`. It defines gated analyzer selection, migration v3,
furigana and reading overrides, separate secure Yomitan and Chinese Wiktionary
import paths, immutable versioned indexes, atomic resource upgrades, lookup,
generated FFI/Flutter work and real production-package/Fate acceptance.

## Completed Phase 5 task

The user authorized Phase 5 implementation on 2026-07-16. The complete scope
and acceptance protocol are recorded in `docs/phase5-plan.md`.

Gate 0 passed without any installation. Analyzer protocol v1's narrow No-Go is
preserved in `docs/japanese-analyzer-spike.md`; the user approved the strictly
versioned five-case boundary correction without lowering the threshold.
Protocol v2 passed (Vibrato 100.0000%, Lindera 99.6825%), the 102-utterance local
Fate aggregate showed no systematic blocker, and Vibrato `0.5.2` plus the
audited upstream IPADIC resource is selected. Migration v3, analyzer behavior,
the secure Yomitan subset, OpenCC normalization, direct Chinese Wiktionary
streaming transform, immutable dictionary index and real production
input/quality gate are complete. Resource download/offline import, cancellable
staged installation, coordinated atomic activation, deterministic
multi-dictionary ranking, bounded analysis/query orchestration, generated FFI
and localized Flutter token/furigana/dictionary UI are implemented. The real
production package passed the automated offline install → load → analyze →
persist → lookup → attribution loop. The interactive Fate Portal → OCR →
correction → tokenize/furigana → token click → Chinese definition/attribution →
selectable newline-preserving copy → stop flow also passed. The stopped session
and SQLite integrity were verified without reading or printing dialogue.

## Completed Phase 6 planning

The user authorized the Phase 6 execution-plan task on 2026-07-16. The
completed plan is `docs/phase6-plan.md`.

It freezes Phase 6A vocabulary collection/private retained crops/FSRS review
and Phase 6B rotating backup/versioned archive restore as one phase with
separate gates. It defines exact source-sense identity, definition and
attribution snapshots, migration v4, atomic collection and review transaction
boundaries, deterministic daily-limit/timezone behavior, generated FFI and
localized UI work, hostile-archive/crash-recovery tests and a real Fate plus
isolated-XDG restore acceptance protocol. Planning does not adopt a dependency
or authorize implementation.

## Phase 6 progress and handoff (2026-07-17)

Ground truth for the next agent. Read `docs/phase6-plan.md` first; gate
numbers below refer to that plan.

Done and verified:

- **Gate 0** passed; `fsrs 6.6.1` and `file_selector 1.1.0` decisions are in
  `docs/phase6-dependency-audit.md` and `THIRD_PARTY_LICENSES.md`.
- **Gate 1** fixture specifications are frozen under `fixtures/phase6/`.
- **Gate 2** migration v4 is complete with migration/schema tests:
  `scheduler_configs` + singleton `review_settings`, lexeme sense
  provenance-snapshot columns with completeness triggers,
  `examples.token_id`/`examples.media_asset_id`, `cards.primary_example_id`,
  `resource_packages.origin`, rebuilt `review_states`/`review_logs` with the
  `legacy_unversioned` mapping, quota/order indexes and content-addressed
  media constraints.
- **Gate 3 (partial)**: reader-side region crop retention, the bounded private
  crop cache (`RetainedCropCache` store/cleanup/promote) and atomic promotion
  into `$XDG_DATA_HOME/gla/media/sha256/` are done.
- **Gate 4 core**: paired sense rows (`DictionaryIndex::resolve_sense`, FFI
  sense DTOs) and the atomic collection service are done:
  - `gla-application`: `collect_vocabulary` (lemma/reading validation,
    dictionary id/version check, exact entry+sense re-resolution in Rust,
    provenance snapshot, user-edited definitions as `user:{sha256}:{source
    key}` senses retaining the verbatim source snapshot, optional promoted
    crop) and `uncollect_vocabulary`; typed actionable `CollectionError`.
  - `gla-storage-sqlite`: `SqliteVocabularyCollectionRepository::persist`
    (one `Immediate` transaction; returns
    created/restored/example_added/already_collected), `uncollect`,
    `find_or_create_user_sense`, media dedup by SHA-256.
  - Coverage: `crates/gla-application/tests/vocabulary_collection.rs`
    (10 tests over the frozen collection fixture cases) plus 2 storage
    atomicity tests (typed `Busy` without a partial graph; full rollback on a
    token/revision conflict).
- **Gate 5**: FSRS wrapper conformance is complete and tested:
  - `crates/gla-srs/tests/conformance.rs` loads the frozen
    `fixtures/phase6/fsrs-6.6.1-conformance-v1.json`, pins the fixture
    metadata to `UPSTREAM_VERSION`/`WRAPPER_POLICY_VERSION`, checks every
    case/rating interval, stability and difficulty within the declared 1e-5
    tolerance plus exact rounded days, and replays the frozen new-card Good
    state into the four-day follow-up case;
  - `gla-srs` exposes `ALGORITHM`, `DEFAULT_DESIRED_RETENTION` (0.9),
    `DEFAULT_MAXIMUM_INTERVAL_DAYS` (36500), canonical
    `Scheduler::parameters_json` and its SHA-256 `parameters_hash`;
  - `completed_elapsed_days` counts whole UTC 24-hour periods with clock-skew
    and saturation guards;
  - determinism, invalid-parameter and extreme-value coverage; `Scheduler::new`
    now rejects `desired_retention <= 0.0` to match the domain config.
- **Gate 6**: queue, quota and atomic review are complete and tested:
  - `gla-domain`: `study_day_for` (frozen `study-day-cases-v1.json` boundary
    cases, ±840-minute offset range), v4-shaped `ReviewState`/`ReviewLog`
    (memory-pair, revision-step and study-day invariants) and
    `ReviewQuotaClass`; the preliminary Phase 2 review types and the
    non-atomic `SqliteReviewRepository`/`SqliteReviewStateRepository`
    upsert/append APIs were replaced, per the plan's "foundations, not final
    semantics" note;
  - `gla-storage-sqlite` (`src/review.rs`): `SqliteSchedulerConfigRepository`
    (identity dedup), `SqliteReviewSettingsRepository` (singleton get,
    validated limit updates, `ensure_active_config` legacy→versioned swap),
    v4 `SqliteReviewStateRepository::get_for_card`,
    `SqliteReviewQueueRepository` (due `due_at,card_id` / new
    `created_at,card_id`, soft-deleted and future-due excluded),
    `SqliteReviewRepository::quota_usage` (stored `study_day` + quota class)
    and `SqliteReviewRepository::apply` — one `Immediate` transaction with
    prompt-id idempotent replay first, then the `state_revision` guard,
    Again-lapse only when previously reviewed, and full rollback on an
    injected mid-transaction failure;
  - `gla-application` (`src/review.rs`): `StudyClock` (injected UTC instant +
    offset), `ReviewSession::build` (versioned-config swap, due-before-new
    frozen queue sized to remaining daily quota), `ReviewSession::prompt`
    (opaque `ReviewPrompt` retaining the four rating outcomes used both for
    the button intervals and the submission), reveal gate, and
    `ReviewSession::submit` returning the accepted `next_due_at`; local
    midnight expires the session and rebuild requeues under the new day;
  - coverage: 11 storage tests in `crates/gla-storage-sqlite/tests/review.rs`
    and 12 service tests in `crates/gla-application/tests/review_service.rs`
    (fixture-driven midnight invalidation and timezone non-reclassification,
    frozen membership, limits including 0, retry replay, double-submit
    conflict, restart preservation).
- **Gate 7**: generated FFI and the localized collection/review Flutter UI
  are complete (the Data-tab backup UI ships with Gates 8-10, whose features
  it displays):
  - `gla-storage-sqlite`: `SqliteCardRepository::presentation` — one query
    joining cards → senses → notes with LEFT JOINs to the primary example's
    revision text, utterance speaker, session game title and crop path;
    snapshot fields keep a card reviewable after dictionary removal;
    soft-deleted/missing cards return `None`.
    `SqliteVocabularyCollectionRepository::find_active_card` resolves the
    note identity `lemma + reading` to the oldest active card for the
    reader's collected-state indicator and uncollect target;
  - `gla-application`: exports `ReviewPrompt`/`AppliedReview`;
    `phase5_dictionary_source_info()` single-sources the CC-BY-SA-4.0
    license, the Wiktionary fallback attribution URL and the
    transform-config-hash JSON stamped onto sense snapshots;
    `RetainedCropCache::contains` backs the dialog's screenshot hint;
  - `gla-ffi`: new `api/collection.rs` (`collection_state`,
    `collection_screenshot_available`, `collect_vocabulary_sense` — validates
    token/revision/dictionary/sense BEFORE promoting the crop so a failed
    attempt neither orphans media nor loses the retained screenshot, with
    localized actionable errors — and `uncollect_vocabulary_card`) and new
    `api/review.rs` (process-global session + single-prompt state;
    `start_review_session`, `review_prompt` returning the card presentation
    and the four retained intervals, `reveal_review_prompt`,
    `submit_review_rating` returning the accepted `next_due_at` plus
    refreshed quota progress, `get_review_limits`/`update_review_limits`;
    midnight expiry surfaces as a `session_expired` flag the UI answers with
    an automatic rebuild, and a transient storage error keeps the prompt for
    retry). `just generate` ran twice with no second-run diff;
  - Flutter: `collection/collection_api.dart` plus per-sense selectable rows
    in `LanguagePanel` (radio rows keyed `sense-row-<entryKey>-<ordinal>`,
    single-`Text.rich` keeps newline-preserving copy), a collect confirmation
    dialog (editable lemma/reading/definition, source info, screenshot
    availability, loading state), the four distinct outcome messages, a
    collected indicator and confirmation-guarded uncollect, state re-queried
    on every token selection; `review/review_api.dart` and
    `review/review_panel.dart` (loading/empty/front/answer/submitting/
    completed/error phases, quota-exhausted empty variant, Space reveal and
    1-4 rating shortcuts inert while editing or submitting, exact day
    intervals on the four buttons, separate new/due daily progress, a limits
    dialog validating 0-9999 and persisting through Rust, automatic session
    rebuild on midnight, constrained crop image with an error fallback);
    `app_shell.dart` hosts 阅读/复习 in an `IndexedStack` + `NavigationBar`
    that preserves the reader session across tabs — the Data tab is deferred
    to Phase 6B;
  - coverage: 5 storage, 2 application and 4 FFI unit tests plus 37 new
    Flutter widget tests (16 collection, 19 review, 2 shell).
- **Gate 8**: rotating SQLite backups are complete and tested:
  - migration v5 adds the append-only `backup_runs` table (trigger kind,
    outcome, file name, size, start/finish instants, failure reason, with
    outcome-shaped CHECKs and no-update/no-delete triggers);
  - `gla-storage-sqlite` (`src/backup.rs`): `create_rotating_backup` — private
    temp file in the state backup dir, step-based Backup-API copy (16 pages
    per step, bounded busy/locked retries, cancel flag polled between steps),
    `integrity_check` + `foreign_key_check` on the closed copy, mode 0600,
    file fsync, atomic rename to a `gla-backup-<UTC timestamp>.sqlite3` name
    (fixed-width UTC, lexicographic = chronological order), parent-dir fsync,
    duplicate timestamps rejected instead of overwritten, and temp cleanup on
    every failure path; `rotate_backups` keeps the newest 7 *valid* backups
    (corrupt priors removed where encountered) with deterministic ordering;
    `cleanup_stale_temp_files` for startup recovery; `record_backup_run` /
    `latest_successful_backup_finished_at` metadata accessors;
  - `gla-application` (`src/backup.rs`): `BackupService` serializes jobs with
    a try-lock guard (contenders get `SkippedBusy`), fires daily backups at
    most once per UTC day (`SkippedUpToDate`), records succeeded/failed/
    cancelled runs, rotates only after a success — a failed attempt never
    deletes the only valid backup — and surfaces errors to the caller without
    touching the triggering user action;
  - `gla-ffi` (`src/backup.rs`, no new bridge API): `init_app` drops stale
    temp files at startup; successful `collect_vocabulary_sense` and
    `submit_review_rating` spawn the detached daily backup thread, logging
    failures. Manual-trigger and status bridge endpoints ship with the Data
    tab in Gates 9-10;
  - coverage: 7 engine + 5 rotation/cleanup + 2 metadata storage tests, 1
    busy-destination unit test and 6 service tests (daily dedup, manual
    override, failure preserves the sole valid backup, 4-way concurrent
    serialization, retention limit, startup cleanup).

Not done: nothing — all twelve real-acceptance steps passed on 2026-07-17.

Real acceptance evidence (2026-07-17, sanitized counts/hashes/permissions
only, no dialogue content):

- Step 5 passed last: recollecting the exact same sense from another
  utterance showed "已添加例句"; the live database then held cards whose
  examples merged without duplicating the card (final live shape: 8 cards,
  11 examples, one card with 3 examples and one with 2).
- Steps 1-4, 6-9, 12 passed interactively: production analyzer
  `vibrato-0.5.2-ipadic-2.7.0` + dictionary `zhwiktionary@2026-07-06`
  (119,292 entries) offline; Portal session → OCR → token → Chinese sense →
  collect (content-addressed crops); same-day review with answer reveal and
  rating (`new`-quota logs, actual next-due instants returned); app restart
  preserved review state; the daily automatic backup fired and validates; a
  warned manual export produced `/home/infinity/tmp/gla-archive-20260717-223154.zip`
  (0600); the crop cache ended empty with no stale entries.
- Steps 10-11 passed automatically against that real export: full
  `validate_archive` under production limits; restore into an isolated XDG
  root kept all 13 checked table counts and every `review_states`/
  `review_logs`/`media_assets`/`lexeme_senses` row identical to the live
  database; the 3 media files restored with identical SHA-256 and 0600
  permissions; config bytes identical; restored database 0600 with passing
  integrity/foreign-key checks; the pre-restore safety backup validates;
  journal/staging cleaned; startup recovery a no-op; restart reopen fine;
  no rebuildable resource needed reinstall.
- Acceptance also surfaced and fixed one product bug: the `IndexedStack`
  shell kept the review/data tabs stale (the review session was built at
  app start, so freshly collected cards never appeared); both tabs now
  refresh whenever they become visible.

Done since the last handoff (2026-07-17):

- **Gate 3 leftovers**: `gla-application` `src/media.rs`
  `reconcile_orphan_media` removes promoted-but-unreferenced media and stale
  promotion temporaries at startup (bounded per pass, never follows symlinks,
  never removes media any `media_assets` row references); wired into
  `init_app` together with the 24-hour retained-crop expiry, which also runs
  at each reader session start. Storage gained
  `SqliteMediaRepository::list_content_hashes`.
- **Gate 9**: archive v1 export in `gla-application` (`src/archive.rs` +
  `src/export.rs`): allowlisted ZIP layout, canonical manifest with
  per-member kind/length/SHA-256 and included/excluded category
  declarations, streaming member hashing, symlink/special-file and
  inventory-change rejection, private staging, full self-validation before
  publishing, and non-clobbering atomic publish into the user destination.
  `validate_archive` enforces every hostile case frozen in
  `fixtures/phase6/archive-cases-v1.json` (16 cases plus valid minimal) via a
  local-header streaming pre-pass (the central-directory reader collapses
  duplicate names). New dependency `unicode-normalization =0.1.24` (NFC
  collision folding) is recorded in `THIRD_PARTY_LICENSES.md`.
- **Gate 10**: restore and crash recovery in `gla-application`
  `src/restore.rs`: full validation before any mutation, mandatory safety
  backup in `state/backups/safety/` (outside the seven-file daily rotation,
  newest 1 retained), private staging extraction with second-pass checksums,
  `prepared`/`switching`/`committed` journal in `state/restore.journal`,
  idempotent media/personal-dictionary merge, atomic config/database switch
  retaining replaced targets, reopen+migrate+validate before commit,
  deterministic startup recovery (`recover_interrupted_restore` wired into
  `init_app` before any connection opens), and reconciliation that marks
  missing built-in rebuildable resources `failed` (reinstall required).
  `validate_backup_file` now removes the empty `-wal`/`-shm` sidecars a
  read-only WAL open leaves behind (empty-WAL-only guard).
- **Data tab**: FFI `api/data.rs` (backup status, one-at-a-time
  export/restore jobs with cooperative cancellation, localized archive
  errors; restore requires the reader stopped, drops its connection and
  clears the review session — a cleared session surfaces as
  `session_expired` so the review UI rebuilds automatically), Flutter `data/data_panel.dart` (backup status,
  unencrypted-content warnings, progress/cancel, actionable results),
  `file_selector 1.1.0` for native save/open dialogs, three-destination app
  shell, 9 new widget tests. Acceptance testing then found that the
  `IndexedStack` shell kept hidden panels alive with stale data: the review
  session and backup status now refresh whenever their tab becomes visible
  (`AppShellScope` + one new shell widget test).
- Storage fixes: archive database version checks now read the project's
  `schema_migrations` table (not the unused `PRAGMA user_version`).

Verification at handoff: `cargo test --workspace` 262 passed / 0 failed;
`cargo fmt --all --check` and `cargo clippy --workspace --all-targets --
-D warnings` clean; `just generate` idempotent; `just test` (67 Flutter
widget tests), `just analyze`, `just integration-test`, `just build` and
`just doctor` pass; cargo-deny advisories/bans/licenses/sources all `ok`;
strict CycloneDX 1.5 JSON validated for all ten workspace crates, then
removed.

## Current authorization

The user explicitly authorized Phase 6 implementation on 2026-07-17. Execute
the complete scope and gates in `docs/phase6-plan.md`; do not begin Phase 7 or
broaden the MVP scope. Do not commit or push without separate explicit user
authorization.
