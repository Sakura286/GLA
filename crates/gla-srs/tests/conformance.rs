use std::fs;
use std::path::Path;

use gla_srs::{MemoryState, RatingOutcomes, Scheduler, UPSTREAM_VERSION, WRAPPER_POLICY_VERSION};
use serde_json::Value;

fn load_fixture() -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/phase6/fsrs-6.6.1-conformance-v1.json");
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

fn tolerance(fixture: &Value) -> f64 {
    fixture["wrapper_policy"]["absolute_tolerance"]
        .as_f64()
        .unwrap()
}

fn case_by_id<'a>(fixture: &'a Value, id: &str) -> &'a Value {
    fixture["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|case| case["id"] == id)
        .unwrap()
}

fn input_memory(case: &Value) -> Option<MemoryState> {
    if case["input"]["memory_state"].is_null() {
        None
    } else {
        Some(MemoryState {
            stability: case["input"]["memory_state"]["stability"].as_f64().unwrap(),
            difficulty: case["input"]["memory_state"]["difficulty"]
                .as_f64()
                .unwrap(),
        })
    }
}

fn assert_case_outcomes(case: &Value, outcomes: &RatingOutcomes, tolerance: f64) {
    let id = case["id"].as_str().unwrap();
    for (rating, scheduled) in [
        ("again", outcomes.again),
        ("hard", outcomes.hard),
        ("good", outcomes.good),
        ("easy", outcomes.easy),
    ] {
        let expected = &case["expected"][rating];
        for (actual, field) in [
            (scheduled.raw_interval_days, "interval"),
            (scheduled.memory.stability, "stability"),
            (scheduled.memory.difficulty, "difficulty"),
        ] {
            let expected_value = expected[field].as_f64().unwrap();
            assert!(
                (actual - expected_value).abs() <= tolerance,
                "case {id} rating {rating} field {field}: expected {expected_value}, got {actual}"
            );
        }
        assert_eq!(
            scheduled.scheduled_days,
            u32::try_from(expected["rounded_days"].as_u64().unwrap()).unwrap(),
            "case {id} rating {rating} rounded_days"
        );
    }
}

#[test]
fn fixture_metadata_matches_the_pinned_wrapper_release() {
    let fixture = load_fixture();
    assert_eq!(fixture["schema_version"], 1);
    assert_eq!(fixture["source"]["crate"], "fsrs");
    assert_eq!(fixture["source"]["version"], UPSTREAM_VERSION);
    assert_eq!(fixture["source"]["license"], "BSD-3-Clause");
    assert_eq!(fixture["source"]["api"], "FSRS::next_states");
    assert_eq!(fixture["source"]["numeric_type"], "f32");
    assert_eq!(fixture["wrapper_policy"]["version"], WRAPPER_POLICY_VERSION);
    assert_eq!(fixture["wrapper_policy"]["rounding"], "nearest whole day");
    assert_eq!(fixture["wrapper_policy"]["minimum_interval_days"], 1);
    assert_eq!(
        fixture["wrapper_policy"]["default_maximum_interval_days"],
        36_500
    );
    assert_eq!(fixture["wrapper_policy"]["fuzzing"], false);
    assert_eq!(
        fixture["wrapper_policy"]["absolute_tolerance"]
            .as_f64()
            .unwrap(),
        0.000_01
    );
}

#[test]
fn all_frozen_conformance_cases_match_within_the_declared_tolerance() {
    let fixture = load_fixture();
    let tolerance = tolerance(&fixture);
    let maximum_interval_days = u32::try_from(
        fixture["wrapper_policy"]["default_maximum_interval_days"]
            .as_u64()
            .unwrap(),
    )
    .unwrap();
    for case in fixture["cases"].as_array().unwrap() {
        let scheduler = Scheduler::new(
            case["input"]["desired_retention"].as_f64().unwrap(),
            maximum_interval_days,
        )
        .unwrap();
        let elapsed_days = u32::try_from(case["input"]["elapsed_days"].as_u64().unwrap()).unwrap();
        let outcomes = scheduler
            .schedule(input_memory(case), elapsed_days)
            .unwrap();
        assert_case_outcomes(case, &outcomes, tolerance);
    }
}

#[test]
fn replaying_stored_logs_reproduces_the_frozen_post_review_states() {
    let fixture = load_fixture();
    let tolerance = tolerance(&fixture);
    let new_case = case_by_id(&fixture, "new-default-retention");
    let followup = case_by_id(&fixture, "good-new-state-after-four-days");
    let scheduler = Scheduler::new(0.9, 36_500).unwrap();

    // The accepted first review rated the new card Good; the fixture freezes
    // both the offered outcomes and the memory state stored from that review
    // as the follow-up input.
    let first = scheduler.schedule(None, 0).unwrap();
    assert_case_outcomes(new_case, &first, tolerance);
    let stored = first.good.memory;
    assert!(
        (stored.stability
            - followup["input"]["memory_state"]["stability"]
                .as_f64()
                .unwrap())
        .abs()
            <= tolerance
    );
    assert!(
        (stored.difficulty
            - followup["input"]["memory_state"]["difficulty"]
                .as_f64()
                .unwrap())
        .abs()
            <= tolerance
    );

    // Replaying the log from the stored state reproduces the frozen next
    // states for all four ratings at the recorded elapsed days.
    let elapsed_days = u32::try_from(followup["input"]["elapsed_days"].as_u64().unwrap()).unwrap();
    let replayed = scheduler.schedule(Some(stored), elapsed_days).unwrap();
    assert_case_outcomes(followup, &replayed, tolerance);

    // Replaying the same sequence again yields identical values.
    assert_eq!(scheduler.schedule(None, 0).unwrap().good, first.good);
    assert_eq!(
        scheduler.schedule(Some(stored), elapsed_days).unwrap(),
        replayed
    );
}
