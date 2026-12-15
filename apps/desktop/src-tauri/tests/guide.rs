/*!
 * The entry guide through its handler, over real SQLite: the values the
 * exercise card shows, and the exact JSON shape the UI switches on. The
 * rules are tested in `gymos-domain` (`tests/targets.rs`).
 */

#![expect(
    clippy::unwrap_used,
    reason = "test helpers: an unexpected error is a failed test"
)]

#[path = "support/gym.rs"]
mod support;

use gymos_desktop::dto::{
    EffortDto, EntryGuideDto, ExerciseChangesDto, NewSetDto, SchemeDto, SetTypeDto,
};
use gymos_desktop::handlers;
use serde_json::{Value, json};
use support::{Os, bench, cid, kg, log_session, os, working};

/** Bench with 6–8 reps and +2.5 kg, and these sets last time. */
fn bench_with(os: &Os, last: &[NewSetDto]) -> String {
    let bench = bench(os, 1);
    let mut increment = kg(2);
    increment.hundredths += 50;
    let changes = ExerciseChangesDto {
        name: "Bench Press".to_owned(),
        scheme: Some(SchemeDto {
            min_reps: 6,
            max_reps: 8,
            increment,
        }),
    };
    handlers::update_exercise(os, &cid(2), &bench, changes).unwrap();
    log_session(os, 100, &bench, last);
    bench
}

fn guide(last: &[NewSetDto], now: &[NewSetDto]) -> EntryGuideDto {
    let os = os();
    let bench = bench_with(&os, last);
    let (session, entry) = log_session(&os, 200, &bench, now);
    handlers::entry_guide(&os, &session, &entry).unwrap()
}

fn json(value: impl serde::Serialize) -> Value {
    serde_json::to_value(value).unwrap()
}

/** Each set's result and reason, without its ID. */
fn feedback(last: &[NewSetDto], now: &[NewSetDto]) -> Vec<(Value, Value)> {
    guide(last, now)
        .feedback
        .iter()
        .map(|f| (json(f.result), json(&f.reason)))
        .collect()
}

#[test]
fn a_hold_says_which_sets_need_a_rep() {
    let last = [8, 8, 7].map(|reps| working(kg(100), reps));
    let guide = guide(&last, &[working(kg(100), 8), working(kg(100), 8)]);
    let target = json(&guide.target);
    assert_eq!(
        (
            &target["kind"],
            &target["completesRange"],
            &target["version"]
        ),
        (&json!("hold"), &json!(true), &json!(1))
    );
    assert_eq!(
        (&target["minReps"], &target["maxReps"]),
        (&json!(6), &json!(8))
    );
    let load = json!({ "hundredths": 10_000, "unit": "kg" });
    assert_eq!(
        target["sets"][2],
        json!({
            "setNumber": 3, "setType": "working", "load": load, "reps": 8,
            "lastLoad": load, "lastReps": 7, "moreReps": true, "added": null,
        })
    );
    assert_eq!(target["sets"][0]["moreReps"], json!(false));
    let next = json!({ "load": load, "reps": 8 });
    assert_eq!(
        json(guide.next),
        json!({ "topSet": next, "working": next, "failure": next })
    );
    assert!(guide.has_scheme);
}

#[test]
fn a_step_says_what_is_added() {
    let target = json(guide(&[working(kg(100), 8)], &[working(kg(100), 8)]).target);
    assert_eq!(target["kind"], json!("step"));
    assert_eq!(
        (&target["sets"][0]["load"], &target["sets"][0]["added"]),
        (
            &json!({ "hundredths": 10_250, "unit": "kg" }),
            &json!({ "hundredths": 250, "unit": "kg" })
        )
    );
}

#[test]
fn every_reason_carries_the_numbers_of_its_sentence() {
    let last = [8, 8, 8, 8].map(|reps| working(kg(100), reps));
    let now = [
        working(kg(100), 9),
        working(kg(95), 8),
        working(kg(100), 8),
        working(kg(105), 6),
    ];
    let text = |value: &str| json!({ "value": value, "unit": "kg" });
    assert_eq!(
        feedback(&last, &now),
        [
            (
                json!("beat"),
                json!({ "kind": "reps", "before": 8, "after": 9, "change": 1 })
            ),
            (
                json!("below"),
                json!({ "kind": "load", "before": text("100"), "after": text("95"), "change": text("5") })
            ),
            (json!("matched"), json!({ "kind": "same" })),
            (
                json!("beat"),
                json!({ "kind": "loadStep", "before": text("100"), "after": text("105") })
            ),
        ]
    );

    let rated = |half_points| NewSetDto {
        effort: Some(EffortDto::Rpe { half_points }),
        ..working(kg(100), 8)
    };
    let rpe = |value: &str| json!({ "scale": "rpe", "value": value });
    assert_eq!(
        feedback(&[rated(18)], &[rated(17)]),
        [(
            json!("beat"),
            json!({ "kind": "effort", "before": rpe("9"), "after": rpe("8.5") })
        )]
    );
    assert_eq!(
        feedback(
            &[working(kg(100), 8), working(kg(100), 15)],
            &[working(kg(90), 10), working(kg(90), 18)]
        ),
        [
            (
                json!("below"),
                json!({ "kind": "e1rm", "before": "126.67", "after": "120.00", "unit": "kg" })
            ),
            (json!("incomparable"), json!({ "kind": "aboveRepCap" })),
        ]
    );
}

#[test]
fn a_set_that_reached_its_step_target_says_which() {
    let last = [working(kg(100), 8), working(kg(90), 8)];
    let now = [working(kg(105), 6), working(kg(93), 6)];
    let (result, reason) = feedback(&last, &now).pop().unwrap();
    assert_eq!(result, json!("beat"));
    assert_eq!(
        reason,
        json!({ "kind": "stepTarget", "load": { "value": "92.5", "unit": "kg" }, "reps": 6 })
    );
}

#[test]
fn a_set_that_is_not_compared_is_left_out() {
    let warmup = NewSetDto {
        set_type: SetTypeDto::Warmup,
        ..working(kg(60), 10)
    };
    let guide = guide(&[working(kg(100), 8)], &[warmup, working(kg(100), 8)]);
    assert_eq!(guide.feedback.len(), 1);
}
