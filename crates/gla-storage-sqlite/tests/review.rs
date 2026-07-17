use gla_domain::{
    CardId, CardType, LexemeNoteId, LexemeSenseId, ReviewQuotaClass, SchedulerConfig,
    SchedulerConfigId, Timestamp,
};
use gla_storage_sqlite::{
    SqliteCardRepository, SqliteReviewQueueRepository, SqliteReviewRepository,
    SqliteReviewSettingsRepository, SqliteReviewStateRepository, SqliteSchedulerConfigRepository,
    begin_write_transaction, open_connection, run_migrations,
};

fn database() -> (tempfile::TempDir, rusqlite::Connection) {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("review.db");
    let mut connection = open_connection(&path).unwrap();
    run_migrations(&mut connection).unwrap();
    (directory, connection)
}

fn timestamp(value: &str) -> Timestamp {
    Timestamp::from_datetime(
        chrono::DateTime::parse_from_rfc3339(value)
            .unwrap()
            .to_utc(),
    )
}

fn config(retention: f64, maximum_interval_days: u32, created_at: &str) -> SchedulerConfig {
    SchedulerConfig::new(
        SchedulerConfigId::new(),
        "fsrs-6".into(),
        "gla-fsrs-wrapper-v1".into(),
        "6.6.1".into(),
        "{}".into(),
        format!("hash-{retention}-{maximum_interval_days}"),
        retention,
        maximum_interval_days,
        timestamp(created_at),
    )
    .unwrap()
}

#[test]
fn scheduler_config_get_or_create_deduplicates_by_identity() {
    let (_directory, mut connection) = database();
    let desired = config(0.9, 36_500, "2026-07-17T00:00:00.000Z");

    let transaction = begin_write_transaction(&mut connection).unwrap();
    let first = SqliteSchedulerConfigRepository::get_or_create(&transaction, &desired).unwrap();
    transaction.commit().unwrap();
    assert_eq!(first, desired);

    // Same identity with a different id/created_at returns the existing row.
    let duplicate = config(0.9, 36_500, "2026-07-18T00:00:00.000Z");
    let transaction = begin_write_transaction(&mut connection).unwrap();
    let second = SqliteSchedulerConfigRepository::get_or_create(&transaction, &duplicate).unwrap();
    transaction.commit().unwrap();
    assert_eq!(second, first);

    let fsrs6_rows: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM scheduler_configs WHERE algorithm='fsrs-6'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(fsrs6_rows, 1);

    // A behavior-affecting change references a new immutable config.
    let changed = config(0.95, 36_500, "2026-07-18T00:00:00.000Z");
    let transaction = begin_write_transaction(&mut connection).unwrap();
    let third = SqliteSchedulerConfigRepository::get_or_create(&transaction, &changed).unwrap();
    transaction.commit().unwrap();
    assert_eq!(third, changed);
    assert_ne!(third.id(), first.id());

    assert_eq!(
        SqliteSchedulerConfigRepository::get_by_id(&connection, first.id()).unwrap(),
        Some(first.clone())
    );
    assert_eq!(
        SqliteSchedulerConfigRepository::get_by_id(&connection, SchedulerConfigId::new()).unwrap(),
        None
    );
}

#[test]
fn review_settings_round_trip_and_validation() {
    let (_directory, mut connection) = database();
    let settings = SqliteReviewSettingsRepository::get(&connection).unwrap();
    assert_eq!(settings.new_limit(), 20);
    assert_eq!(settings.review_limit(), 200);
    assert_eq!(
        settings.active_scheduler_config_id().to_string(),
        "00000000-0000-4000-8000-000000000004"
    );

    let updated = SqliteReviewSettingsRepository::update_limits(
        &connection,
        0,
        9_999,
        timestamp("2026-07-17T01:00:00.000Z"),
    )
    .unwrap();
    assert_eq!(updated.new_limit(), 0);
    assert_eq!(updated.review_limit(), 9_999);
    assert_eq!(
        updated.active_scheduler_config_id(),
        settings.active_scheduler_config_id()
    );
    assert_eq!(
        SqliteReviewSettingsRepository::get(&connection).unwrap(),
        updated
    );

    // Out-of-range limits are rejected and leave the stored row untouched.
    assert!(
        SqliteReviewSettingsRepository::update_limits(
            &connection,
            10_000,
            200,
            timestamp("2026-07-17T02:00:00.000Z"),
        )
        .is_err()
    );
    assert!(
        SqliteReviewSettingsRepository::update_limits(
            &connection,
            20,
            10_000,
            timestamp("2026-07-17T02:00:00.000Z"),
        )
        .is_err()
    );
    assert_eq!(
        SqliteReviewSettingsRepository::get(&connection).unwrap(),
        updated
    );

    // Pointing the settings at a versioned config persists.
    let transaction = begin_write_transaction(&mut connection).unwrap();
    let config = SqliteSchedulerConfigRepository::get_or_create(
        &transaction,
        &config(0.9, 36_500, "2026-07-17T03:00:00.000Z"),
    )
    .unwrap();
    transaction.commit().unwrap();
    let swapped = SqliteReviewSettingsRepository::set_active_config(
        &connection,
        config.id(),
        timestamp("2026-07-17T04:00:00.000Z"),
    )
    .unwrap();
    assert_eq!(swapped.active_scheduler_config_id(), config.id());
    assert_eq!(swapped.new_limit(), 0);
    assert_eq!(
        SqliteReviewSettingsRepository::get(&connection).unwrap(),
        swapped
    );

    // A config id that does not exist violates the foreign key.
    assert!(
        SqliteReviewSettingsRepository::set_active_config(
            &connection,
            SchedulerConfigId::new(),
            timestamp("2026-07-17T05:00:00.000Z"),
        )
        .is_err()
    );
}

#[test]
fn review_state_get_for_card_reads_the_v4_shape() {
    let (_directory, mut connection) = database();
    let note_id = LexemeNoteId::new();
    let sense_id = LexemeSenseId::new();
    let created = timestamp("2026-07-17T08:00:00.000Z");
    connection
        .execute_batch(&format!(
            "INSERT INTO lexeme_notes VALUES ('{note_id}','猫','ねこ','{created}');
             INSERT INTO lexeme_senses(
                 id,lexeme_note_id,sense_label,dictionary_entry_id,
                 definition_snapshot,created_at
             ) VALUES ('{sense_id}','{note_id}','',NULL,'cat','{created}');",
            created = created.to_storage_string(),
        ))
        .unwrap();
    let transaction = begin_write_transaction(&mut connection).unwrap();
    let card = SqliteCardRepository::collect(
        &transaction,
        sense_id,
        CardType::Recognition,
        "cat",
        created,
    )
    .unwrap();
    transaction.commit().unwrap();

    let state = SqliteReviewStateRepository::get_for_card(&connection, card.id())
        .unwrap()
        .unwrap();
    assert_eq!(state.card_id(), card.id());
    assert_eq!(state.state_revision(), 0);
    assert_eq!(state.last_reviewed_at(), None);
    assert_eq!(state.stability(), None);
    assert_eq!(state.difficulty(), None);
    assert_eq!(state.review_count(), 0);
    assert_eq!(state.lapse_count(), 0);
    assert_eq!(state.elapsed_days(), 0);
    assert_eq!(state.scheduled_days(), 0);
    assert_eq!(state.due_at(), created);
    assert_eq!(
        state.scheduler_config_id().to_string(),
        "00000000-0000-4000-8000-000000000004"
    );
    assert!(
        SqliteReviewStateRepository::get_for_card(&connection, CardId::new())
            .unwrap()
            .is_none()
    );
}

fn seed_card(connection: &mut rusqlite::Connection, lemma: &str, created: Timestamp) -> CardId {
    let note_id = LexemeNoteId::new();
    let sense_id = LexemeSenseId::new();
    connection
        .execute(
            "INSERT INTO lexeme_notes VALUES (?1,?2,'reading',?3)",
            rusqlite::params![note_id.to_string(), lemma, created.to_storage_string()],
        )
        .unwrap();
    connection
        .execute(
            "INSERT INTO lexeme_senses(
                 id,lexeme_note_id,sense_label,dictionary_entry_id,
                 definition_snapshot,created_at
             ) VALUES (?1,?2,'',NULL,'definition',?3)",
            rusqlite::params![
                sense_id.to_string(),
                note_id.to_string(),
                created.to_storage_string()
            ],
        )
        .unwrap();
    let transaction = begin_write_transaction(connection).unwrap();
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

fn mark_reviewed(
    connection: &rusqlite::Connection,
    card_id: CardId,
    due_at: Timestamp,
    review_count: u32,
) {
    connection
        .execute(
            "UPDATE review_states
             SET due_at=?2,review_count=?3,state_revision=?3,stability=1.0,difficulty=1.0,
                 last_reviewed_at=?4
             WHERE card_id=?1",
            rusqlite::params![
                card_id.to_string(),
                due_at.to_storage_string(),
                i64::from(review_count),
                due_at.to_storage_string(),
            ],
        )
        .unwrap();
}

#[test]
fn queue_lists_due_reviews_before_new_cards_with_deterministic_order() {
    let (_directory, mut connection) = database();
    let now = timestamp("2026-07-17T12:00:00.000Z");
    let due_late = seed_card(&mut connection, "a", timestamp("2026-07-01T00:00:00.000Z"));
    mark_reviewed(
        &connection,
        due_late,
        timestamp("2026-07-17T08:00:00.000Z"),
        3,
    );
    let due_early = seed_card(&mut connection, "b", timestamp("2026-07-02T00:00:00.000Z"));
    mark_reviewed(
        &connection,
        due_early,
        timestamp("2026-07-17T07:00:00.000Z"),
        2,
    );
    // Future-due and soft-deleted cards are excluded.
    let future = seed_card(&mut connection, "c", timestamp("2026-07-03T00:00:00.000Z"));
    mark_reviewed(
        &connection,
        future,
        timestamp("2026-07-18T07:00:00.000Z"),
        1,
    );
    let deleted = seed_card(&mut connection, "d", timestamp("2026-07-04T00:00:00.000Z"));
    mark_reviewed(
        &connection,
        deleted,
        timestamp("2026-07-17T06:00:00.000Z"),
        1,
    );
    {
        let transaction = begin_write_transaction(&mut connection).unwrap();
        SqliteCardRepository::soft_delete(&transaction, deleted, now).unwrap();
        transaction.commit().unwrap();
    }
    let new_late = seed_card(&mut connection, "e", timestamp("2026-07-17T09:00:00.000Z"));
    let new_early = seed_card(&mut connection, "f", timestamp("2026-07-17T08:00:00.000Z"));

    let due = SqliteReviewQueueRepository::list_due(&connection, now, 100).unwrap();
    let new = SqliteReviewQueueRepository::list_new(&connection, 100).unwrap();
    assert_eq!(
        due.iter().map(|entry| entry.card_id).collect::<Vec<_>>(),
        [due_early, due_late]
    );
    assert_eq!(
        new.iter().map(|entry| entry.card_id).collect::<Vec<_>>(),
        [new_early, new_late]
    );
    assert_eq!(due[0].queue_class, ReviewQuotaClass::DueReview);
    assert_eq!(new[0].queue_class, ReviewQuotaClass::New);

    // Limits truncate each queue class; zero disables it.
    assert_eq!(
        SqliteReviewQueueRepository::list_due(&connection, now, 1)
            .unwrap()
            .len(),
        1
    );
    assert!(
        SqliteReviewQueueRepository::list_new(&connection, 0)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn queue_breaks_created_at_ties_by_card_id() {
    let (_directory, mut connection) = database();
    let created = timestamp("2026-07-17T08:00:00.000Z");
    let first = seed_card(&mut connection, "a", created);
    let second = seed_card(&mut connection, "b", created);
    let mut expected = [first, second];
    expected.sort_by_key(|card_id| card_id.to_string());
    let new = SqliteReviewQueueRepository::list_new(&connection, 100).unwrap();
    assert_eq!(
        new.iter().map(|entry| entry.card_id).collect::<Vec<_>>(),
        expected
    );
}

fn seed_log(
    connection: &rusqlite::Connection,
    card_id: CardId,
    reviewed_at: Timestamp,
    study_day: &str,
    quota_class: &str,
) {
    connection
        .execute(
            "INSERT INTO review_logs(
                 id,card_id,rating,reviewed_at,study_day,utc_offset_minutes,
                 elapsed_days,scheduled_days,stability,difficulty,quota_class
             ) VALUES (?1,?2,'good',?3,?4,480,0,1,1.0,1.0,?5)",
            rusqlite::params![
                gla_domain::ReviewLogId::new().to_string(),
                card_id.to_string(),
                reviewed_at.to_storage_string(),
                study_day,
                quota_class,
            ],
        )
        .unwrap();
}

#[test]
fn quota_usage_counts_accepted_reviews_by_study_day_and_class() {
    let (_directory, mut connection) = database();
    let card = seed_card(&mut connection, "a", timestamp("2026-07-17T08:00:00.000Z"));
    seed_log(
        &connection,
        card,
        timestamp("2026-07-17T09:00:00.000Z"),
        "2026-07-17",
        "new",
    );
    seed_log(
        &connection,
        card,
        timestamp("2026-07-17T10:00:00.000Z"),
        "2026-07-17",
        "new",
    );
    seed_log(
        &connection,
        card,
        timestamp("2026-07-17T11:00:00.000Z"),
        "2026-07-17",
        "due_review",
    );
    seed_log(
        &connection,
        card,
        timestamp("2026-07-18T09:00:00.000Z"),
        "2026-07-18",
        "new",
    );
    // Legacy rows migrated before Phase 6 never consume Phase 6 quota.
    seed_log(
        &connection,
        card,
        timestamp("2026-07-17T12:00:00.000Z"),
        "2026-07-17",
        "legacy_unclassified",
    );

    let usage = SqliteReviewRepository::quota_usage(&connection, "2026-07-17").unwrap();
    assert_eq!(usage.new, 2);
    assert_eq!(usage.due_review, 1);
    let next_day = SqliteReviewRepository::quota_usage(&connection, "2026-07-18").unwrap();
    assert_eq!(next_day.new, 1);
    assert_eq!(next_day.due_review, 0);
    let empty = SqliteReviewRepository::quota_usage(&connection, "2026-07-19").unwrap();
    assert_eq!(empty.new, 0);
    assert_eq!(empty.due_review, 0);
}

fn versioned_config(connection: &mut rusqlite::Connection) -> SchedulerConfig {
    let transaction = begin_write_transaction(connection).unwrap();
    let config = SqliteSchedulerConfigRepository::get_or_create(
        &transaction,
        &config(0.9, 36_500, "2026-07-17T00:00:00.000Z"),
    )
    .unwrap();
    transaction.commit().unwrap();
    config
}

fn apply_for(
    card_id: CardId,
    config: &SchedulerConfig,
    rating: gla_domain::ReviewRating,
    expected_revision: u32,
    scheduled_days: u32,
    reviewed_at: Timestamp,
    quota_class: ReviewQuotaClass,
) -> gla_storage_sqlite::ReviewApply {
    gla_storage_sqlite::ReviewApply {
        prompt_id: gla_domain::ReviewPromptId::new(),
        card_id,
        rating,
        scheduler_config_id: config.id(),
        parameters_hash: config.parameters_hash().to_owned(),
        expected_state_revision: expected_revision,
        stability_after: 2.0,
        difficulty_after: 5.0,
        elapsed_days: 0,
        scheduled_days,
        reviewed_at,
        next_due_at: Timestamp::from_datetime(
            reviewed_at.as_datetime() + chrono::Duration::days(i64::from(scheduled_days)),
        ),
        study_day: "2026-07-17".into(),
        utc_offset_minutes: 480,
        quota_class,
    }
}

#[test]
fn apply_commits_log_and_state_atomically_for_a_new_card() {
    let (_directory, mut connection) = database();
    let config = versioned_config(&mut connection);
    let created = timestamp("2026-07-17T08:00:00.000Z");
    let card = seed_card(&mut connection, "a", created);
    let reviewed_at = timestamp("2026-07-17T12:00:00.000Z");
    let apply = apply_for(
        card,
        &config,
        gla_domain::ReviewRating::Good,
        0,
        2,
        reviewed_at,
        ReviewQuotaClass::New,
    );

    let applied = SqliteReviewRepository::apply(&mut connection, &apply).unwrap();
    assert!(!applied.idempotent_replay);
    assert_eq!(applied.state_revision_after, 1);
    assert_eq!(applied.next_due_at, apply.next_due_at);

    let state = SqliteReviewStateRepository::get_for_card(&connection, card)
        .unwrap()
        .unwrap();
    assert_eq!(state.state_revision(), 1);
    assert_eq!(state.scheduler_config_id(), config.id());
    assert_eq!(state.last_reviewed_at(), Some(reviewed_at));
    assert_eq!(state.due_at(), apply.next_due_at);
    assert_eq!(state.stability(), Some(2.0));
    assert_eq!(state.difficulty(), Some(5.0));
    assert_eq!(state.elapsed_days(), 0);
    assert_eq!(state.scheduled_days(), 2);
    assert_eq!(state.review_count(), 1);
    assert_eq!(state.lapse_count(), 0);
    assert_eq!(state.updated_at(), reviewed_at);

    let log_count: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM review_logs WHERE card_id=?1",
            [card.to_string()],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(log_count, 1);
    let log = connection
        .query_row(
            "SELECT prompt_id,rating,scheduler_config_id,parameters_hash,
                    state_revision_before,state_revision_after,due_at_before,due_at_after,
                    reviewed_at,study_day,utc_offset_minutes,elapsed_days,scheduled_days,
                    stability,difficulty,quota_class
             FROM review_logs WHERE card_id=?1",
            [card.to_string()],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, i64>(4)?,
                    row.get::<_, i64>(5)?,
                    row.get::<_, String>(6)?,
                    row.get::<_, String>(7)?,
                    row.get::<_, String>(8)?,
                    row.get::<_, String>(9)?,
                    row.get::<_, i64>(10)?,
                    row.get::<_, i64>(11)?,
                    row.get::<_, i64>(12)?,
                    row.get::<_, f64>(13)?,
                    row.get::<_, f64>(14)?,
                    row.get::<_, String>(15)?,
                ))
            },
        )
        .unwrap();
    assert_eq!(log.0, apply.prompt_id.to_string());
    assert_eq!(log.1, "good");
    assert_eq!(log.2, config.id().to_string());
    assert_eq!(log.3, config.parameters_hash());
    assert_eq!((log.4, log.5), (0, 1));
    assert_eq!(log.6, created.to_storage_string());
    assert_eq!(log.7, apply.next_due_at.to_storage_string());
    assert_eq!(log.8, reviewed_at.to_storage_string());
    assert_eq!(log.9, "2026-07-17");
    assert_eq!(log.10, 480);
    assert_eq!((log.11, log.12), (0, 2));
    assert_eq!((log.13, log.14), (2.0, 5.0));
    assert_eq!(log.15, "new");

    // A card without a review state cannot be rated.
    let note_id = LexemeNoteId::new();
    let sense_id = LexemeSenseId::new();
    let stateless = CardId::new();
    connection
        .execute_batch(&format!(
            "INSERT INTO lexeme_notes VALUES ('{note_id}','孤立','reading','{created}');
             INSERT INTO lexeme_senses(
                 id,lexeme_note_id,sense_label,dictionary_entry_id,
                 definition_snapshot,created_at
             ) VALUES ('{sense_id}','{note_id}','',NULL,'definition','{created}');
             INSERT INTO cards(
                 id,lexeme_sense_id,card_type,definition_snapshot,media_asset_id,
                 created_at,deleted_at
             ) VALUES ('{stateless}','{sense_id}','recognition','definition',NULL,'{created}',NULL);",
            created = created.to_storage_string(),
        ))
        .unwrap();
    let orphan = apply_for(
        stateless,
        &config,
        gla_domain::ReviewRating::Good,
        0,
        2,
        reviewed_at,
        ReviewQuotaClass::New,
    );
    assert!(matches!(
        SqliteReviewRepository::apply(&mut connection, &orphan),
        Err(gla_storage_sqlite::ReviewApplyError::StateMissing)
    ));
}

#[test]
fn apply_again_increments_lapse_only_for_previously_reviewed_cards() {
    let (_directory, mut connection) = database();
    let config = versioned_config(&mut connection);
    let created = timestamp("2026-07-17T08:00:00.000Z");
    let reviewed_at = timestamp("2026-07-17T12:00:00.000Z");

    // Again on the very first review is not a lapse.
    let new_card = seed_card(&mut connection, "a", created);
    let first = apply_for(
        new_card,
        &config,
        gla_domain::ReviewRating::Again,
        0,
        1,
        reviewed_at,
        ReviewQuotaClass::New,
    );
    SqliteReviewRepository::apply(&mut connection, &first).unwrap();
    assert_eq!(
        SqliteReviewStateRepository::get_for_card(&connection, new_card)
            .unwrap()
            .unwrap()
            .lapse_count(),
        0
    );

    // Again on a previously reviewed card is a lapse.
    let due_card = seed_card(&mut connection, "b", created);
    mark_reviewed(&connection, due_card, created, 2);
    let again = apply_for(
        due_card,
        &config,
        gla_domain::ReviewRating::Again,
        2,
        1,
        reviewed_at,
        ReviewQuotaClass::DueReview,
    );
    SqliteReviewRepository::apply(&mut connection, &again).unwrap();
    assert_eq!(
        SqliteReviewStateRepository::get_for_card(&connection, due_card)
            .unwrap()
            .unwrap()
            .lapse_count(),
        1
    );

    // Any other rating leaves the lapse count unchanged.
    let good = apply_for(
        due_card,
        &config,
        gla_domain::ReviewRating::Good,
        3,
        2,
        reviewed_at,
        ReviewQuotaClass::DueReview,
    );
    SqliteReviewRepository::apply(&mut connection, &good).unwrap();
    assert_eq!(
        SqliteReviewStateRepository::get_for_card(&connection, due_card)
            .unwrap()
            .unwrap()
            .lapse_count(),
        1
    );
}

#[test]
fn apply_rejects_a_stale_state_revision_without_a_second_log() {
    let (_directory, mut connection) = database();
    let config = versioned_config(&mut connection);
    let created = timestamp("2026-07-17T08:00:00.000Z");
    let card = seed_card(&mut connection, "a", created);
    let reviewed_at = timestamp("2026-07-17T12:00:00.000Z");

    let first = apply_for(
        card,
        &config,
        gla_domain::ReviewRating::Good,
        0,
        2,
        reviewed_at,
        ReviewQuotaClass::New,
    );
    SqliteReviewRepository::apply(&mut connection, &first).unwrap();

    // A competing prompt created against the same state revision loses.
    let stale = apply_for(
        card,
        &config,
        gla_domain::ReviewRating::Easy,
        0,
        4,
        reviewed_at,
        ReviewQuotaClass::New,
    );
    assert!(matches!(
        SqliteReviewRepository::apply(&mut connection, &stale),
        Err(gla_storage_sqlite::ReviewApplyError::RevisionConflict)
    ));
    let log_count: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM review_logs WHERE card_id=?1",
            [card.to_string()],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(log_count, 1);
    let state = SqliteReviewStateRepository::get_for_card(&connection, card)
        .unwrap()
        .unwrap();
    assert_eq!(state.state_revision(), 1);
    assert_eq!(state.scheduled_days(), 2);
}

#[test]
fn apply_replays_an_accepted_prompt_and_rejects_a_conflicting_one() {
    let (_directory, mut connection) = database();
    let config = versioned_config(&mut connection);
    let created = timestamp("2026-07-17T08:00:00.000Z");
    let card = seed_card(&mut connection, "a", created);
    let reviewed_at = timestamp("2026-07-17T12:00:00.000Z");
    let apply = apply_for(
        card,
        &config,
        gla_domain::ReviewRating::Good,
        0,
        2,
        reviewed_at,
        ReviewQuotaClass::New,
    );

    let accepted = SqliteReviewRepository::apply(&mut connection, &apply).unwrap();
    let replayed = SqliteReviewRepository::apply(&mut connection, &apply).unwrap();
    assert!(replayed.idempotent_replay);
    assert_eq!(replayed.log_id, accepted.log_id);
    assert_eq!(replayed.next_due_at, accepted.next_due_at);
    assert_eq!(replayed.state_revision_after, accepted.state_revision_after);

    // The retry wrote nothing.
    let log_count: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM review_logs WHERE card_id=?1",
            [card.to_string()],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(log_count, 1);
    assert_eq!(
        SqliteReviewStateRepository::get_for_card(&connection, card)
            .unwrap()
            .unwrap()
            .state_revision(),
        1
    );

    // Reusing the prompt id for a different rating is a conflict, not a log.
    let mut conflicting = apply.clone();
    conflicting.rating = gla_domain::ReviewRating::Easy;
    assert!(matches!(
        SqliteReviewRepository::apply(&mut connection, &conflicting),
        Err(gla_storage_sqlite::ReviewApplyError::PromptConflict)
    ));
    let log_count: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM review_logs WHERE card_id=?1",
            [card.to_string()],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(log_count, 1);
}

#[test]
fn an_injected_failure_leaves_neither_a_log_nor_a_state_change() {
    let (_directory, mut connection) = database();
    let config = versioned_config(&mut connection);
    let created = timestamp("2026-07-17T08:00:00.000Z");
    let card = seed_card(&mut connection, "a", created);
    let reviewed_at = timestamp("2026-07-17T12:00:00.000Z");
    let apply = apply_for(
        card,
        &config,
        gla_domain::ReviewRating::Good,
        0,
        2,
        reviewed_at,
        ReviewQuotaClass::New,
    );

    // Fail the state update after the log insert inside the same transaction.
    connection
        .execute_batch(
            "CREATE TRIGGER fail_review_state_update
             BEFORE UPDATE ON review_states
             BEGIN SELECT RAISE(ABORT, 'injected failure'); END;",
        )
        .unwrap();
    assert!(SqliteReviewRepository::apply(&mut connection, &apply).is_err());
    connection
        .execute_batch("DROP TRIGGER fail_review_state_update")
        .unwrap();

    let log_count: i64 = connection
        .query_row("SELECT COUNT(*) FROM review_logs", [], |row| row.get(0))
        .unwrap();
    assert_eq!(log_count, 0);
    let state = SqliteReviewStateRepository::get_for_card(&connection, card)
        .unwrap()
        .unwrap();
    assert_eq!(state.state_revision(), 0);
    assert_eq!(state.stability(), None);
    assert_eq!(state.review_count(), 0);
    assert_eq!(state.due_at(), created);

    // The database is usable again and the retry succeeds.
    let applied = SqliteReviewRepository::apply(&mut connection, &apply).unwrap();
    assert!(!applied.idempotent_replay);
    assert_eq!(
        SqliteReviewStateRepository::get_for_card(&connection, card)
            .unwrap()
            .unwrap()
            .state_revision(),
        1
    );
}
