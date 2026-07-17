use std::path::{Path, PathBuf};

use gla_application::{ReviewError, ReviewSession, StudyClock};
use gla_domain::{
    CardId, CardType, LexemeNoteId, LexemeSenseId, ReviewQuotaClass, ReviewRating, Timestamp,
};
use gla_storage_sqlite::{
    SqliteCardRepository, SqliteReviewSettingsRepository, begin_write_transaction, open_connection,
    run_migrations,
};

fn database() -> (tempfile::TempDir, PathBuf) {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("review-service.db");
    let mut connection = open_connection(&path).unwrap();
    run_migrations(&mut connection).unwrap();
    (directory, path)
}

fn timestamp(value: &str) -> Timestamp {
    Timestamp::from_datetime(
        chrono::DateTime::parse_from_rfc3339(value)
            .unwrap()
            .to_utc(),
    )
}

fn clock(value: &str, utc_offset_minutes: i32) -> StudyClock {
    StudyClock::new(timestamp(value), utc_offset_minutes).unwrap()
}

fn seed_card(database_path: &Path, lemma: &str, created: Timestamp) -> CardId {
    let mut connection = open_connection(database_path).unwrap();
    let note_id = LexemeNoteId::new();
    let sense_id = LexemeSenseId::new();
    connection
        .execute(
            "INSERT INTO lexeme_notes VALUES (?1,?2,'reading',?3)",
            [
                note_id.to_string(),
                lemma.to_owned(),
                created.to_storage_string(),
            ],
        )
        .unwrap();
    connection
        .execute(
            "INSERT INTO lexeme_senses(
                 id,lexeme_note_id,sense_label,dictionary_entry_id,
                 definition_snapshot,created_at
             ) VALUES (?1,?2,'',NULL,'definition',?3)",
            [
                sense_id.to_string(),
                note_id.to_string(),
                created.to_storage_string(),
            ],
        )
        .unwrap();
    let transaction = begin_write_transaction(&mut connection).unwrap();
    let card = SqliteCardRepository::collect(
        &transaction,
        sense_id,
        CardType::Recognition,
        "definition",
        created,
    )
    .unwrap();
    transaction.commit().unwrap();
    card.id()
}

fn mark_reviewed(database_path: &Path, card_id: CardId, due_at: Timestamp, review_count: u32) {
    let connection = open_connection(database_path).unwrap();
    connection
        .execute(
            "UPDATE review_states
             SET due_at=?2,review_count=?3,state_revision=?3,stability=1.0,difficulty=1.0,
                 last_reviewed_at=?4
             WHERE card_id=?1",
            [
                card_id.to_string(),
                due_at.to_storage_string(),
                i64::from(review_count).to_string(),
                due_at.to_storage_string(),
            ],
        )
        .unwrap();
}

fn entry_card_ids(session: &ReviewSession) -> Vec<CardId> {
    session
        .entries()
        .iter()
        .map(|entry| entry.card_id)
        .collect()
}

#[test]
fn build_freezes_due_then_new_order_within_remaining_quota() {
    let (_directory, path) = database();
    let created = timestamp("2026-07-01T00:00:00.000Z");
    let due_card = seed_card(&path, "due", created);
    mark_reviewed(&path, due_card, timestamp("2026-07-17T06:00:00.000Z"), 2);
    let new_first = seed_card(&path, "new-a", timestamp("2026-07-17T08:00:00.000Z"));
    let _new_second = seed_card(&path, "new-b", timestamp("2026-07-17T09:00:00.000Z"));

    // Only one new slot remains, so the second new card waits for tomorrow.
    let connection = open_connection(&path).unwrap();
    SqliteReviewSettingsRepository::update_limits(
        &connection,
        1,
        200,
        timestamp("2026-07-17T01:00:00.000Z"),
    )
    .unwrap();
    drop(connection);

    let session = ReviewSession::build(&path, &clock("2026-07-17T12:00:00.000Z", 480)).unwrap();
    assert_eq!(session.study_day(), "2026-07-17");
    assert_eq!(session.utc_offset_minutes(), 480);
    assert_eq!(entry_card_ids(&session), [due_card, new_first]);
    assert_eq!(
        session.entries()[0].queue_class,
        ReviewQuotaClass::DueReview
    );
    assert_eq!(session.entries()[1].queue_class, ReviewQuotaClass::New);

    // The first build swapped the legacy placeholder for a versioned config.
    let connection = open_connection(&path).unwrap();
    let settings = SqliteReviewSettingsRepository::get(&connection).unwrap();
    assert_ne!(
        settings.active_scheduler_config_id().to_string(),
        "00000000-0000-4000-8000-000000000004"
    );
    let algorithm: String = connection
        .query_row(
            "SELECT algorithm FROM scheduler_configs WHERE id=?1",
            [settings.active_scheduler_config_id().to_string()],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(algorithm, "fsrs-6");

    // Rebuilding from the same database is deterministic.
    let rebuilt = ReviewSession::build(&path, &clock("2026-07-17T12:00:00.000Z", 480)).unwrap();
    assert_eq!(entry_card_ids(&rebuilt), entry_card_ids(&session));
}

#[test]
fn build_with_a_zero_limit_disables_that_queue_class() {
    let (_directory, path) = database();
    let created = timestamp("2026-07-01T00:00:00.000Z");
    let due_card = seed_card(&path, "due", created);
    mark_reviewed(&path, due_card, timestamp("2026-07-17T06:00:00.000Z"), 2);
    let new_card = seed_card(&path, "new", timestamp("2026-07-17T08:00:00.000Z"));

    let connection = open_connection(&path).unwrap();
    SqliteReviewSettingsRepository::update_limits(
        &connection,
        0,
        200,
        timestamp("2026-07-17T01:00:00.000Z"),
    )
    .unwrap();
    drop(connection);
    let new_disabled =
        ReviewSession::build(&path, &clock("2026-07-17T12:00:00.000Z", 480)).unwrap();
    assert_eq!(entry_card_ids(&new_disabled), [due_card]);

    let connection = open_connection(&path).unwrap();
    SqliteReviewSettingsRepository::update_limits(
        &connection,
        20,
        0,
        timestamp("2026-07-17T02:00:00.000Z"),
    )
    .unwrap();
    drop(connection);
    let reviews_disabled =
        ReviewSession::build(&path, &clock("2026-07-17T12:00:00.000Z", 480)).unwrap();
    assert_eq!(entry_card_ids(&reviews_disabled), [new_card]);
}

#[test]
fn build_rejects_an_unsupported_active_scheduler_config() {
    let (_directory, path) = database();
    let connection = open_connection(&path).unwrap();
    connection
        .execute(
            "INSERT INTO scheduler_configs(
                 id,algorithm,wrapper_policy_version,upstream_crate_version,
                 parameters_json,parameters_hash,desired_retention,
                 maximum_interval_days,created_at
             ) VALUES (
                 '10000000-0000-4000-8000-000000000001','other-algorithm',
                 'other-wrapper','1.0.0','{}','other-hash',0.9,36500,
                 '2026-07-17T00:00:00.000Z'
             )",
            [],
        )
        .unwrap();
    SqliteReviewSettingsRepository::set_active_config(
        &connection,
        gla_domain::SchedulerConfigId::from_uuid(
            uuid::Uuid::parse_str("10000000-0000-4000-8000-000000000001").unwrap(),
        ),
        timestamp("2026-07-17T01:00:00.000Z"),
    )
    .unwrap();
    drop(connection);

    assert!(matches!(
        ReviewSession::build(&path, &clock("2026-07-17T12:00:00.000Z", 480)),
        Err(gla_application::ReviewError::UnsupportedSchedulerConfig)
    ));
}

#[test]
fn queue_membership_is_frozen_until_the_session_is_rebuilt() {
    let (_directory, path) = database();
    let created = timestamp("2026-07-17T08:00:00.000Z");
    let first = seed_card(&path, "first", created);
    let session = ReviewSession::build(&path, &clock("2026-07-17T12:00:00.000Z", 480)).unwrap();
    assert_eq!(entry_card_ids(&session), [first]);

    // A card collected after the build does not join the frozen queue.
    let second = seed_card(&path, "second", timestamp("2026-07-17T12:30:00.000Z"));
    assert_eq!(entry_card_ids(&session), [first]);

    let rebuilt = ReviewSession::build(&path, &clock("2026-07-17T12:30:00.000Z", 480)).unwrap();
    assert_eq!(entry_card_ids(&rebuilt), [first, second]);
}

fn mark_reviewed_with_memory(
    database_path: &Path,
    card_id: CardId,
    due_at: Timestamp,
    review_count: u32,
    last_reviewed_at: Timestamp,
    stability: f64,
    difficulty: f64,
) {
    let connection = open_connection(database_path).unwrap();
    connection
        .execute(
            "UPDATE review_states
             SET due_at=?2,review_count=?3,state_revision=?3,stability=?5,difficulty=?6,
                 last_reviewed_at=?4
             WHERE card_id=?1",
            (
                card_id.to_string(),
                due_at.to_storage_string(),
                review_count.to_string(),
                last_reviewed_at.to_storage_string(),
                stability.to_string(),
                difficulty.to_string(),
            ),
        )
        .unwrap();
}

#[test]
fn prompt_previews_the_four_retained_intervals() {
    let (_directory, path) = database();
    let card = seed_card(&path, "new", timestamp("2026-07-17T08:00:00.000Z"));
    let now = clock("2026-07-17T12:00:00.000Z", 480);
    let session = ReviewSession::build(&path, &now).unwrap();

    let prompt = session.prompt(card, &now).unwrap();
    assert_eq!(prompt.card_id(), card);
    assert!(!prompt.revealed());

    // The displayed intervals come from one retained scheduling computation.
    let expected = gla_srs::Scheduler::new(0.9, 36_500)
        .unwrap()
        .schedule(None, 0)
        .unwrap();
    assert_eq!(
        prompt.interval_days(ReviewRating::Again),
        expected.again.scheduled_days
    );
    assert_eq!(
        prompt.interval_days(ReviewRating::Hard),
        expected.hard.scheduled_days
    );
    assert_eq!(
        prompt.interval_days(ReviewRating::Good),
        expected.good.scheduled_days
    );
    assert_eq!(
        prompt.interval_days(ReviewRating::Easy),
        expected.easy.scheduled_days
    );

    // A card outside the frozen queue cannot be prompted.
    let stranger = seed_card(&path, "stranger", timestamp("2026-07-17T13:00:00.000Z"));
    assert!(matches!(
        session.prompt(stranger, &now),
        Err(ReviewError::CardNotInSession)
    ));
}

#[test]
fn prompt_uses_completed_days_since_the_last_review() {
    let (_directory, path) = database();
    let created = timestamp("2026-07-01T00:00:00.000Z");
    let card = seed_card(&path, "due", created);
    mark_reviewed_with_memory(
        &path,
        card,
        timestamp("2026-07-17T06:00:00.000Z"),
        3,
        timestamp("2026-07-10T12:00:00.000Z"),
        12.5,
        6.25,
    );
    // Seven full days plus one hour elapsed: only completed days count.
    let now = clock("2026-07-17T13:00:00.000Z", 0);
    let session = ReviewSession::build(&path, &now).unwrap();
    let prompt = session.prompt(card, &now).unwrap();

    let expected = gla_srs::Scheduler::new(0.9, 36_500)
        .unwrap()
        .schedule(
            Some(gla_srs::MemoryState {
                stability: 12.5,
                difficulty: 6.25,
            }),
            7,
        )
        .unwrap();
    assert_eq!(
        prompt.interval_days(ReviewRating::Good),
        expected.good.scheduled_days
    );
    assert_eq!(
        prompt.interval_days(ReviewRating::Easy),
        expected.easy.scheduled_days
    );
}

#[test]
fn rating_requires_reveal_and_previews_do_not_consume_quota() {
    let (_directory, path) = database();
    let card = seed_card(&path, "new", timestamp("2026-07-17T08:00:00.000Z"));
    let now = clock("2026-07-17T12:00:00.000Z", 480);
    let mut session = ReviewSession::build(&path, &now).unwrap();

    // Creating and revealing a prompt consumes nothing.
    let mut prompt = session.prompt(card, &now).unwrap();
    prompt.reveal();
    let connection = open_connection(&path).unwrap();
    let usage =
        gla_storage_sqlite::SqliteReviewRepository::quota_usage(&connection, "2026-07-17").unwrap();
    assert_eq!(usage.new, 0);
    assert_eq!(usage.due_review, 0);
    drop(connection);

    // Rating before reveal is rejected.
    let unrevealed = session.prompt(card, &now).unwrap();
    assert!(matches!(
        session.submit(&unrevealed, ReviewRating::Good, &now),
        Err(ReviewError::PromptNotRevealed)
    ));
}

fn quota(database_path: &Path, study_day: &str) -> (u32, u32) {
    let connection = open_connection(database_path).unwrap();
    let usage =
        gla_storage_sqlite::SqliteReviewRepository::quota_usage(&connection, study_day).unwrap();
    (usage.new, usage.due_review)
}

#[test]
fn submit_returns_the_accepted_next_due_and_consumes_quota_by_class() {
    let (_directory, path) = database();
    let created = timestamp("2026-07-01T00:00:00.000Z");
    let due_card = seed_card(&path, "due", created);
    mark_reviewed(&path, due_card, timestamp("2026-07-17T06:00:00.000Z"), 2);
    let new_card = seed_card(&path, "new", timestamp("2026-07-17T08:00:00.000Z"));
    let now = clock("2026-07-17T12:00:00.000Z", 480);
    let mut session = ReviewSession::build(&path, &now).unwrap();

    // First rating of a new card consumes a new slot.
    let mut prompt = session.prompt(new_card, &now).unwrap();
    prompt.reveal();
    let interval = prompt.interval_days(ReviewRating::Good);
    let applied = session.submit(&prompt, ReviewRating::Good, &now).unwrap();
    assert!(!applied.idempotent_replay);
    assert_eq!(
        applied.next_due_at,
        timestamp("2026-07-17T12:00:00.000Z").plus_days(interval)
    );
    assert_eq!(quota(&path, "2026-07-17"), (1, 0));

    // The log stores the retained interval, and the card leaves the queue.
    let connection = open_connection(&path).unwrap();
    let (scheduled_days, quota_class): (i64, String) = connection
        .query_row(
            "SELECT scheduled_days,quota_class FROM review_logs WHERE prompt_id IN (
                 SELECT prompt_id FROM review_logs WHERE card_id=?1
             )",
            [new_card.to_string()],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    drop(connection);
    assert_eq!(scheduled_days, i64::from(interval));
    assert_eq!(quota_class, "new");
    assert_eq!(entry_card_ids(&session), [due_card]);

    // A previously reviewed card consumes a due-review slot.
    let mut due_prompt = session.prompt(due_card, &now).unwrap();
    due_prompt.reveal();
    session
        .submit(&due_prompt, ReviewRating::Easy, &now)
        .unwrap();
    assert_eq!(quota(&path, "2026-07-17"), (1, 1));
    assert!(session.entries().is_empty());

    // Rebuilt the same day, the rated cards are no longer queued.
    let rebuilt = ReviewSession::build(&path, &now).unwrap();
    assert!(rebuilt.entries().is_empty());
}

#[test]
fn retry_replays_the_accepted_outcome_and_a_stale_prompt_conflicts() {
    let (_directory, path) = database();
    let card = seed_card(&path, "new", timestamp("2026-07-17T08:00:00.000Z"));
    let now = clock("2026-07-17T12:00:00.000Z", 480);
    let mut session = ReviewSession::build(&path, &now).unwrap();

    let mut first = session.prompt(card, &now).unwrap();
    first.reveal();
    let mut competing = session.prompt(card, &now).unwrap();
    competing.reveal();

    let accepted = session.submit(&first, ReviewRating::Good, &now).unwrap();
    // A retry of the accepted prompt returns its outcome without a second log.
    let replayed = session.submit(&first, ReviewRating::Good, &now).unwrap();
    assert!(replayed.idempotent_replay);
    assert_eq!(replayed.log_id, accepted.log_id);
    assert_eq!(replayed.next_due_at, accepted.next_due_at);
    assert_eq!(quota(&path, "2026-07-17"), (1, 0));

    // A competing prompt captured before the acceptance cannot fork the state.
    assert!(matches!(
        session.submit(&competing, ReviewRating::Easy, &now),
        Err(ReviewError::StateConflict)
    ));
    assert_eq!(quota(&path, "2026-07-17"), (1, 0));
    let connection = open_connection(&path).unwrap();
    let log_count: i64 = connection
        .query_row("SELECT COUNT(*) FROM review_logs", [], |row| row.get(0))
        .unwrap();
    assert_eq!(log_count, 1);
}

fn fixture_case(id: &str) -> serde_json::Value {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/phase6/study-day-cases-v1.json");
    let fixture: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert_eq!(fixture["schema_version"], 1);
    fixture["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|case| case["id"] == id)
        .unwrap()
        .clone()
}

#[test]
fn crossing_local_midnight_invalidates_and_rebuilds_the_session() {
    let case = fixture_case("session-crosses-midnight");
    assert_eq!(case["expected"], "session_expired");
    let offset = i32::try_from(case["session_offset_minutes"].as_i64().unwrap()).unwrap();
    let started = clock(case["session_started_utc"].as_str().unwrap(), offset);
    let submission = clock(case["submission_utc"].as_str().unwrap(), offset);

    let (_directory, path) = database();
    let card = seed_card(&path, "new", timestamp("2026-07-17T08:00:00.000Z"));
    let mut session = ReviewSession::build(&path, &started).unwrap();
    assert_eq!(session.study_day(), "2026-07-17");

    let mut prompt = session.prompt(card, &started).unwrap();
    prompt.reveal();

    // After local midnight the session accepts neither prompts nor answers.
    assert!(matches!(
        session.submit(&prompt, ReviewRating::Good, &submission),
        Err(ReviewError::SessionExpired)
    ));
    assert!(matches!(
        session.prompt(card, &submission),
        Err(ReviewError::SessionExpired)
    ));
    assert_eq!(quota(&path, "2026-07-17"), (0, 0));

    // Rebuilding under the new day requeues the unrated card.
    let mut rebuilt = ReviewSession::build(&path, &submission).unwrap();
    assert_eq!(rebuilt.study_day(), "2026-07-18");
    assert_eq!(entry_card_ids(&rebuilt), [card]);
    let mut fresh = rebuilt.prompt(card, &submission).unwrap();
    fresh.reveal();
    rebuilt
        .submit(&fresh, ReviewRating::Good, &submission)
        .unwrap();
    assert_eq!(quota(&path, "2026-07-18"), (1, 0));
    assert_eq!(quota(&path, "2026-07-17"), (0, 0));
}

#[test]
fn a_timezone_change_does_not_reclassify_the_stored_study_day() {
    let case = fixture_case("same-utc-different-offset-does-not-reclassify-log");
    let accepted_offset = i32::try_from(case["accepted_offset_minutes"].as_i64().unwrap()).unwrap();
    let later_offset = i32::try_from(case["later_offset_minutes"].as_i64().unwrap()).unwrap();
    let accepted = clock(case["accepted_utc"].as_str().unwrap(), accepted_offset);
    assert_eq!(accepted.study_day(), case["accepted_study_day"]);

    let (_directory, path) = database();
    let card = seed_card(&path, "new", timestamp("2026-11-01T05:00:00.000Z"));
    let mut session = ReviewSession::build(&path, &accepted).unwrap();
    let mut prompt = session.prompt(card, &accepted).unwrap();
    prompt.reveal();
    session
        .submit(&prompt, ReviewRating::Good, &accepted)
        .unwrap();

    // The device offset changes afterwards; the stored usage stays put.
    let expected_day = case["expected_persisted_study_day"].as_str().unwrap();
    let connection = open_connection(&path).unwrap();
    let stored_day: String = connection
        .query_row("SELECT study_day FROM review_logs", [], |row| row.get(0))
        .unwrap();
    drop(connection);
    assert_eq!(stored_day, expected_day);

    let later = clock("2026-11-01T06:45:00.000Z", later_offset);
    let rebuilt = ReviewSession::build(&path, &later).unwrap();
    assert_eq!(rebuilt.study_day(), expected_day);
    assert_eq!(quota(&path, expected_day), (1, 0));
}

#[test]
fn a_restart_preserves_order_limits_settings_and_scheduler_provenance() {
    let (_directory, path) = database();
    let created = timestamp("2026-07-01T00:00:00.000Z");
    let due_card = seed_card(&path, "due", created);
    mark_reviewed(&path, due_card, timestamp("2026-07-17T06:00:00.000Z"), 2);
    let new_card = seed_card(&path, "new", timestamp("2026-07-17T08:00:00.000Z"));
    let connection = open_connection(&path).unwrap();
    SqliteReviewSettingsRepository::update_limits(
        &connection,
        7,
        42,
        timestamp("2026-07-17T01:00:00.000Z"),
    )
    .unwrap();
    drop(connection);

    let now = clock("2026-07-17T12:00:00.000Z", 480);
    let mut session = ReviewSession::build(&path, &now).unwrap();
    let mut prompt = session.prompt(new_card, &now).unwrap();
    prompt.reveal();
    session.submit(&prompt, ReviewRating::Good, &now).unwrap();
    let config_before: String = {
        let connection = open_connection(&path).unwrap();
        connection
            .query_row(
                "SELECT active_scheduler_config_id FROM review_settings WHERE id=1",
                [],
                |row| row.get(0),
            )
            .unwrap()
    };
    drop(session);

    // A fresh process-equivalent session sees the same world.
    let rebuilt = ReviewSession::build(&path, &now).unwrap();
    assert_eq!(entry_card_ids(&rebuilt), [due_card]);
    let connection = open_connection(&path).unwrap();
    let settings = SqliteReviewSettingsRepository::get(&connection).unwrap();
    assert_eq!(settings.new_limit(), 7);
    assert_eq!(settings.review_limit(), 42);
    assert_eq!(
        settings.active_scheduler_config_id().to_string(),
        config_before
    );
    let (algorithm, hash): (String, String) = connection
        .query_row(
            "SELECT algorithm,parameters_hash FROM scheduler_configs WHERE id=?1",
            [config_before],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    drop(connection);
    assert_eq!(algorithm, "fsrs-6");
    assert_eq!(
        hash,
        gla_srs::Scheduler::new(0.9, 36_500)
            .unwrap()
            .parameters_hash()
    );
    assert_eq!(quota(&path, "2026-07-17"), (1, 0));
}
