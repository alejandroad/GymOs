/*!
 * Records and medals through their handlers, over real SQLite: what the
 * Records page, the badges and the finish screen get, and the exact JSON
 * shape the UI switches on. The rules are tested in `gymos-domain`
 * (`tests/medals.rs`).
 */

#![expect(
    clippy::unwrap_used,
    reason = "test helpers: an unexpected error is a failed test"
)]

#[path = "support/gym.rs"]
mod support;

use gymos_desktop::dto::{
    DistanceInputDto, DistanceUnitDto, MedalledDto, NewSessionDto, RecordKindDto, RunValuesDto,
    StandardDistanceDto, SubjectDto,
};
use gymos_desktop::error::{ErrorCode, IpcError};
use gymos_desktop::handlers;
use serde_json::{Value, json};
use support::{NOW, Os, bench, cid, kg, log_session, os, working};

fn json(value: impl serde::Serialize) -> Value {
    serde_json::to_value(value).unwrap()
}

fn rejected<T: std::fmt::Debug>(result: Result<T, IpcError>) -> (ErrorCode, Option<String>) {
    let error = result.unwrap_err();
    (error.code, error.field)
}

/** Bench at 100 kg × 5, then 102.5 kg × 5: the second is a PR. */
fn two_bench_sessions(os: &Os) -> (String, String) {
    let bench = bench(os, 1);
    log_session(os, 100, &bench, &[working(kg(100), 5)]);
    let mut heavier = kg(102);
    heavier.hundredths += 50;
    let (session, _) = log_session(os, 200, &bench, &[working(heavier, 5)]);
    (bench, session)
}

/** The medal and kind of each honour, in order. */
fn badges(medals: &[MedalledDto]) -> Vec<(Value, Value)> {
    medals
        .iter()
        .map(|m| (json(&m.kind).get("kind").cloned().unwrap(), json(m.medal)))
        .collect()
}

#[test]
fn a_pr_reaches_the_board_with_what_explains_it() {
    let os = os();
    let (bench, session) = two_bench_sessions(&os);
    let board = json(handlers::records_board(&os).unwrap());

    let heaviest = board["records"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["kind"] == json!({ "kind": "heaviestLoad" }))
        .unwrap();
    assert_eq!(
        heaviest["subject"],
        json!({ "subject": "exercise", "exercise": bench })
    );
    assert_eq!(heaviest["award"], json!("medal"));
    assert_eq!(heaviest["bestMedal"], json!("gold"));
    assert_eq!(
        heaviest["best"]["value"],
        json!({
            "kind": "load",
            "entered": { "value": "102.5", "unit": "kg" },
            "mass": { "kg": "102.5", "lb": "225.97", "unit": "kg", "plotKg": 10_250, "plotLb": 22_597 },
        })
    );
    assert_eq!(heaviest["best"]["feat"]["feat"], json!("set"));
    assert_eq!(heaviest["best"]["feat"]["session"], json!(session));
    assert_eq!(heaviest["best"]["feat"]["reps"], json!(5));
    assert_eq!(heaviest["best"]["settled"], json!(true));
    assert_eq!(heaviest["gain"]["mass"]["kg"], json!("2.5"));
    assert_eq!(heaviest["attempts"], json!(2));
    assert_eq!(heaviest["climb"].as_array().unwrap().len(), 2);

    /* Both sessions' golds: the bench families and the overall session volume. */
    assert_eq!(
        board["medals"],
        json!({ "gold": 3, "silver": 0, "bronze": 0 })
    );
    assert_eq!(board["spotlight"]["medal"], json!("gold"));
    assert_eq!(board["exercises"][0]["id"], json!(bench));
    assert_eq!(board["version"], json!(1));
}

#[test]
fn the_finish_screen_lists_medals_then_mentions() {
    let os = os();
    let (_, session) = two_bench_sessions(&os);
    let found = handlers::medals_of_sessions(&os, std::slice::from_ref(&session)).unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].session, session);
    assert_eq!(
        badges(&found[0].medals),
        vec![
            (json!("e1rm"), json!("gold")),
            (json!("heaviestLoad"), json!("gold")),
            (json!("bestSessionVolume"), json!("gold")),
            (json!("repMax"), Value::Null),
            (json!("bestSetVolume"), Value::Null),
            (json!("bestSessionVolume"), Value::Null),
        ]
    );
    let e1rm = json(&found[0].medals[0]);
    assert_eq!(
        e1rm["before"]["feat"]["load"],
        json!({ "value": "100", "unit": "kg" })
    );
    assert_eq!(e1rm["version"], json!(1));
}

#[test]
fn the_open_card_carries_its_medals() {
    let os = os();
    let (bench, _) = two_bench_sessions(&os);
    let session = handlers::start_session(&os, NOW, &cid(300), &NewSessionDto::default()).unwrap();
    let entry = handlers::add_exercise(&os, &cid(301), &session, &bench).unwrap();
    handlers::log_set(&os, &cid(302), &session, &entry, working(kg(105), 5)).unwrap();

    let guide = handlers::entry_guide(&os, &session, &entry).unwrap();
    let medals = guide.medals.unwrap();
    assert_eq!(
        badges(&medals)[..2],
        [
            (json!("e1rm"), json!("gold")),
            (json!("heaviestLoad"), json!("gold"))
        ]
    );
    /* Unfinished: what it would earn now, said "so far" by the UI. */
    assert_eq!(json(&medals[0].achievement)["settled"], json!(false));
}

#[test]
fn a_ranked_page_keeps_what_each_row_earned() {
    let os = os();
    let (bench, _) = two_bench_sessions(&os);
    let subject = SubjectDto::Exercise { exercise: bench };
    let page =
        json(handlers::record_page(&os, subject.clone(), RecordKindDto::E1rm, 0, 10).unwrap());
    assert_eq!(page["total"], json!(2));
    assert_eq!(
        page["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| (row["place"].clone(), row["earned"].clone()))
            .collect::<Vec<_>>(),
        vec![(json!(1), json!("gold")), (json!(2), Value::Null)]
    );
    assert_eq!(page["summary"]["kind"], json!({ "kind": "e1rm" }));

    let second = handlers::record_page(&os, subject, RecordKindDto::E1rm, 1, 10).unwrap();
    assert_eq!(second.rows.len(), 1);
    assert_eq!(second.rows[0].place, 2);
}

#[test]
fn a_category_with_no_attempt_is_an_empty_page() {
    let os = os();
    let page = handlers::record_page(
        &os,
        SubjectDto::Run,
        RecordKindDto::Fastest {
            distance: StandardDistanceDto::TenK,
        },
        0,
        10,
    )
    .unwrap();
    assert_eq!((page.summary, page.total, page.rows.len()), (None, 0, 0));
}

#[test]
fn bad_record_requests_name_the_field() {
    let os = os();
    let invalid = |field: &str| (ErrorCode::InvalidInput, Some(field.to_owned()));
    assert_eq!(
        rejected(handlers::record_page(
            &os,
            SubjectDto::Exercise {
                exercise: "not an id".to_owned()
            },
            RecordKindDto::E1rm,
            0,
            10
        )),
        invalid("subject.exercise")
    );
    assert_eq!(
        rejected(handlers::record_page(
            &os,
            SubjectDto::Overall,
            RecordKindDto::RepMax { reps: 1 },
            0,
            10
        )),
        invalid("kind.reps")
    );
    assert_eq!(
        rejected(handlers::record_page(
            &os,
            SubjectDto::Other,
            RecordKindDto::E1rm,
            0,
            10
        )),
        invalid("subject.subject")
    );
    assert_eq!(
        rejected(handlers::record_page(
            &os,
            SubjectDto::Overall,
            RecordKindDto::E1rm,
            0,
            0
        )),
        invalid("limit")
    );
    assert_eq!(
        rejected(handlers::recent_medals(&os, 201)),
        invalid("limit")
    );
    let many = vec![cid(1); 201];
    assert_eq!(
        rejected(handlers::medals_of_sessions(&os, &many)),
        invalid("sessions")
    );
    assert_eq!(
        rejected(handlers::medals_of_runs(&os, &["nope".to_owned()])),
        invalid("runs")
    );
}

fn run(hundredths: u32, seconds: u32) -> RunValuesDto {
    RunValuesDto {
        seconds,
        distance: Some(DistanceInputDto::Typed {
            hundredths,
            unit: DistanceUnitDto::Km,
        }),
        environment: None,
        effort: None,
        title: None,
        moving_seconds: None,
        elevation_metres: None,
        average_heart_rate: None,
        max_heart_rate: None,
        energy_kcal: None,
        note: None,
    }
}

#[test]
fn a_faster_5k_earns_its_medal_with_its_pace() {
    let os = os();
    handlers::log_run(&os, &cid(1), None, run(500, 1_500)).unwrap();
    let faster = handlers::log_run(&os, &cid(2), None, run(502, 1_470)).unwrap();

    let found = handlers::medals_of_runs(&os, std::slice::from_ref(&faster)).unwrap();
    let five_k = found[0]
        .medals
        .iter()
        .map(json)
        .find(|m| m["kind"] == json!({ "kind": "fastest", "distance": "fiveK" }))
        .unwrap();
    assert_eq!(five_k["medal"], json!("gold"));
    assert_eq!(five_k["subject"], json!({ "subject": "run" }));
    assert_eq!(
        five_k["achievement"]["value"],
        json!({ "kind": "time", "time": { "seconds": 1_470, "text": "24:30" } })
    );
    let feat = &five_k["achievement"]["feat"];
    assert_eq!(feat["feat"], json!("run"));
    assert_eq!(feat["distance"]["km"], json!("5.02"));
    /* The pace curve's point: elapsed time over the real distance. */
    assert_eq!(feat["pace"]["km"], json!("4:53"));
    assert_eq!(feat["pace"]["plotKm"], json!(29_283));
    assert_eq!(feat["treadmill"], json!(false));
    assert_eq!(
        five_k["gain"],
        json!({ "kind": "time", "time": { "seconds": 30, "text": "0:30" } })
    );

    /* Recent medals: settled golds only, the 5K among them. */
    let recent = handlers::recent_medals(&os, 10).unwrap();
    assert!(recent.iter().all(|m| m.medal.is_some()));
    assert!(recent.iter().any(|m| json(&m.kind)
        == json!({ "kind": "fastest", "distance": "fiveK" })
        && json(&m.achievement)["feat"]["run"] == json!(faster)));
}
