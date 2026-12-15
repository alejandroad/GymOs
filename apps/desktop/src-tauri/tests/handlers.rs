/*!
 * The handlers over real SQLite (in memory), with no Tauri runtime: the
 * walking skeleton end to end through the DTOs (golden example A), replays
 * and double clicks (S-7), every error path a command can take, and a
 * panic on the blocking pool.
 *
 * Expected numbers come from `gymos_testkit::stories::
 * walking_skeleton_matches_golden_example_a`: e1RM 126.67 → 130.00 kg,
 * volume 2300 → 2400 kg·reps, +1 rep on set 2 (8 → 9).
 */

#![expect(
    clippy::unwrap_used,
    reason = "test helpers: an unexpected success or error is a failed test"
)]

#[path = "support/gym.rs"]
mod support;

use std::sync::Arc;

use gymos_desktop::dto::{
    BaselineRuleDto, DirectionDto, EffortDto, EntryOutcomeDto, LoadTextDto, NewExerciseDto,
    NewSessionDto, NewSetDto, SetMetricsDto, SignalDto, TrackingModeDto, VerdictDto, WeightUnitDto,
};
use gymos_desktop::error::{ErrorCode, IpcError};
use gymos_desktop::{blocking, handlers};
use support::{NOW, bench, cid, kg, log_session, os, working};

fn code<T: std::fmt::Debug>(result: Result<T, IpcError>) -> ErrorCode {
    result.unwrap_err().code
}

fn field<T: std::fmt::Debug>(result: Result<T, IpcError>) -> (ErrorCode, Option<String>) {
    let error = result.unwrap_err();
    (error.code, error.field)
}

#[test]
fn the_walking_skeleton_matches_golden_example_a() {
    let os = os();
    let bench = bench(&os, 1);
    assert_eq!(
        handlers::list_exercises(&os)
            .unwrap()
            .iter()
            .map(|e| (e.id.as_str(), e.name.as_str(), e.mode))
            .collect::<Vec<_>>(),
        [(bench.as_str(), "Bench Press", TrackingModeDto::WeightReps)]
    );
    let sets = |reps: [u32; 3]| reps.map(|r| working(kg(100), r));
    let (first, _) = log_session(&os, 100, &bench, &sets([8, 8, 7]));
    let (second, entry) = log_session(&os, 200, &bench, &sets([8, 9, 7]));

    let verdicts = handlers::session_verdicts(&os, &second).unwrap();
    assert_eq!(verdicts.session, second);
    assert_eq!(
        (
            verdicts.tally.progressed,
            verdicts.tally.matched,
            verdicts.tally.regressed
        ),
        (1, 0, 0)
    );
    let [only] = verdicts.entries.as_slice() else {
        panic!("one entry, got {:#?}", verdicts.entries);
    };
    assert_eq!(
        (only.entry.as_str(), only.exercise.as_str()),
        (entry.as_str(), bench.as_str())
    );
    let baseline = only.baseline.as_ref().unwrap();
    assert_eq!(
        (baseline.session.as_str(), &baseline.rule),
        (first.as_str(), &BaselineRuleDto::SameExercise)
    );
    assert_eq!(
        baseline.entry.sets.len(),
        3,
        "the baseline carries its sets"
    );

    let kg_100 = LoadTextDto {
        value: "100".to_owned(),
        unit: WeightUnitDto::Kg,
    };
    assert_eq!(
        only.outcome,
        EntryOutcomeDto::Verdict {
            verdict: VerdictDto::Progressed,
            progressive_overload: true,
            signals: vec![
                SignalDto::E1rm {
                    direction: DirectionDto::Up,
                    before: "126.67".to_owned(),
                    after: "130.00".to_owned(),
                    unit: WeightUnitDto::Kg,
                },
                SignalDto::RepsAtLoad {
                    direction: DirectionDto::Up,
                    set_number: 2,
                    load: kg_100,
                    before: "8".to_owned(),
                    after: "9".to_owned(),
                },
                SignalDto::VolumeLoad {
                    direction: DirectionDto::Up,
                    before: "2300".to_owned(),
                    after: "2400".to_owned(),
                },
            ],
            skipped: vec![],
            algorithm_version: 1,
        }
    );

    /* The first session has nothing before it. */
    let first_verdicts = handlers::session_verdicts(&os, &first).unwrap();
    let [first_only] = first_verdicts.entries.as_slice() else {
        panic!("one entry");
    };
    assert!(first_only.baseline.is_none());
    assert!(matches!(
        first_only.outcome,
        EntryOutcomeDto::Verdict {
            verdict: VerdictDto::InsufficientData,
            ..
        }
    ));
}

#[test]
fn a_session_and_the_history_read_back_through_the_dtos() {
    let os = os();
    let bench = bench(&os, 1);
    let (first, _) = log_session(&os, 100, &bench, &[working(kg(100), 5)]);
    let (second, entry) = log_session(&os, 200, &bench, &[working(kg(105), 5)]);

    let session = handlers::get_session(&os, &second).unwrap();
    assert_eq!(session.id, second);
    assert!(session.ended_at.is_some() && !session.deload);
    let [only] = session.entries.as_slice() else {
        panic!("one entry");
    };
    assert_eq!(
        (only.id.as_str(), only.exercise.as_str()),
        (entry.as_str(), bench.as_str())
    );
    assert_eq!(
        only.sets.iter().map(|s| s.metrics).collect::<Vec<_>>(),
        [SetMetricsDto::WeightReps {
            load: kg(105),
            reps: 5
        }]
    );

    let page = handlers::list_sessions(&os, None, 10).unwrap();
    let ids: Vec<&str> = page.sessions.iter().map(|h| h.id.as_str()).collect();
    assert_eq!(ids, [second.as_str(), first.as_str()]);
    assert_eq!(page.next, None, "a page that isn't full is the last");

    let one = handlers::list_sessions(&os, None, 1).unwrap();
    assert_eq!(
        one.sessions.first().map(|h| h.id.as_str()),
        Some(second.as_str())
    );
    let rest = handlers::list_sessions(&os, one.next.clone(), 1).unwrap();
    assert_eq!(
        rest.sessions.first().map(|h| h.id.as_str()),
        Some(first.as_str())
    );
    let end = handlers::list_sessions(&os, rest.next.clone(), 1).unwrap();
    assert_eq!((end.sessions.len(), end.next), (0, None));
}

#[test]
fn a_replayed_log_set_returns_the_same_set_and_writes_nothing() {
    let os = os();
    let bench = bench(&os, 1);
    let session = handlers::start_session(&os, NOW, &cid(2), &NewSessionDto::default()).unwrap();
    let entry = handlers::add_exercise(&os, &cid(3), &session, &bench).unwrap();

    let first = handlers::log_set(&os, &cid(4), &session, &entry, working(kg(100), 8)).unwrap();
    let again = handlers::log_set(&os, &cid(4), &session, &entry, working(kg(100), 8)).unwrap();
    assert_eq!(again, first);
    /* Even a different payload under the same ID is a replay (DD-15). */
    let changed = handlers::log_set(&os, &cid(4), &session, &entry, working(kg(60), 3)).unwrap();
    assert_eq!(changed, first);

    let sets = handlers::get_session(&os, &session).unwrap().entries[0]
        .sets
        .len();
    assert_eq!(sets, 1);
}

#[test]
fn a_double_click_sends_the_same_command_twice_at_once_and_logs_one_set() {
    let os = Arc::new(os());
    let bench = bench(&os, 1);
    let session = handlers::start_session(&os, NOW, &cid(2), &NewSessionDto::default()).unwrap();
    let entry = handlers::add_exercise(&os, &cid(3), &session, &bench).unwrap();

    let clicks: Vec<_> = (0..8)
        .map(|_| {
            let (os, session, entry) = (Arc::clone(&os), session.clone(), entry.clone());
            std::thread::spawn(move || {
                handlers::log_set(&os, &cid(4), &session, &entry, working(kg(100), 8))
            })
        })
        .collect();
    let ids: Vec<String> = clicks
        .into_iter()
        .map(|click| click.join().unwrap().unwrap())
        .collect();
    assert!(ids.windows(2).all(|pair| pair[0] == pair[1]), "{ids:?}");
    let sets = handlers::get_session(&os, &session).unwrap().entries[0]
        .sets
        .len();
    assert_eq!(sets, 1);
}

#[test]
fn a_set_is_marked_deload_and_judged_as_one() {
    let os = os();
    let bench = bench(&os, 1);
    log_session(&os, 100, &bench, &[working(kg(100), 5)]);
    let (session, _) = log_session(&os, 200, &bench, &[working(kg(90), 5)]);
    handlers::set_deload(&os, &cid(300), &session, true).unwrap();

    assert!(handlers::get_session(&os, &session).unwrap().deload);
    let verdicts = handlers::session_verdicts(&os, &session).unwrap();
    assert_eq!(verdicts.tally.deload, 1);
    let page = handlers::list_sessions(&os, None, 10).unwrap();
    assert!(page.sessions.first().unwrap().deload);
}

#[test]
fn missing_entities_map_to_their_not_found_codes() {
    let os = os();
    let bench = bench(&os, 1);
    let session = handlers::start_session(&os, NOW, &cid(2), &NewSessionDto::default()).unwrap();
    let nowhere = gymos_domain::Uuid::from_u128(404).to_string();

    assert_eq!(
        code(handlers::add_exercise(&os, &cid(3), &session, &nowhere)),
        ErrorCode::ExerciseNotFound
    );
    assert_eq!(
        code(handlers::add_exercise(&os, &cid(4), &nowhere, &bench)),
        ErrorCode::SessionNotFound
    );
    assert_eq!(
        code(handlers::log_set(
            &os,
            &cid(5),
            &session,
            &nowhere,
            working(kg(100), 5)
        )),
        ErrorCode::EntryNotFound
    );
    assert_eq!(
        code(handlers::get_session(&os, &nowhere)),
        ErrorCode::SessionNotFound
    );
    assert_eq!(
        code(handlers::session_verdicts(&os, &nowhere)),
        ErrorCode::SessionNotFound
    );
    assert_eq!(
        code(handlers::finish_session(&os, NOW, &cid(6), &nowhere, None)),
        ErrorCode::SessionNotFound
    );
    assert_eq!(
        code(handlers::set_deload(&os, &cid(7), &nowhere, true)),
        ErrorCode::SessionNotFound
    );
}

#[test]
fn a_set_in_the_wrong_mode_is_a_mode_mismatch() {
    let os = os();
    let bench = bench(&os, 1);
    let session = handlers::start_session(&os, NOW, &cid(2), &NewSessionDto::default()).unwrap();
    let entry = handlers::add_exercise(&os, &cid(3), &session, &bench).unwrap();
    let plank = NewSetDto {
        metrics: SetMetricsDto::Duration {
            seconds: 60,
            load: None,
        },
        ..working(kg(0), 1)
    };
    assert_eq!(
        code(handlers::log_set(&os, &cid(4), &session, &entry, plank)),
        ErrorCode::ModeMismatch
    );
    /* Nothing was recorded, so the same command ID works once fixed. */
    assert!(handlers::log_set(&os, &cid(4), &session, &entry, working(kg(100), 5)).is_ok());
}

#[test]
fn invalid_input_names_the_field_through_each_handler() {
    let os = os();
    let bench = bench(&os, 1);
    let session = handlers::start_session(&os, NOW, &cid(2), &NewSessionDto::default()).unwrap();
    let entry = handlers::add_exercise(&os, &cid(3), &session, &bench).unwrap();
    let invalid = |f: &str| (ErrorCode::InvalidInput, Some(f.to_owned()));

    assert_eq!(
        field(handlers::log_set(
            &os,
            "not-a-uuid",
            &session,
            &entry,
            working(kg(100), 5)
        )),
        invalid("commandId")
    );
    assert_eq!(
        field(handlers::log_set(
            &os,
            &cid(4),
            "nope",
            &entry,
            working(kg(100), 5)
        )),
        invalid("session")
    );
    assert_eq!(
        field(handlers::log_set(
            &os,
            &cid(4),
            &session,
            "nope",
            working(kg(100), 5)
        )),
        invalid("entry")
    );
    assert_eq!(
        field(handlers::log_set(
            &os,
            &cid(4),
            &session,
            &entry,
            working(kg(100), 0)
        )),
        invalid("set.metrics.reps")
    );
    let too_heavy = working(
        gymos_desktop::dto::LoadDto {
            hundredths: 100_001,
            unit: WeightUnitDto::Kg,
        },
        5,
    );
    assert_eq!(
        field(handlers::log_set(&os, &cid(4), &session, &entry, too_heavy)),
        invalid("set.metrics.load")
    );
    let rpe_21 = NewSetDto {
        effort: Some(EffortDto::Rpe { half_points: 21 }),
        ..working(kg(100), 5)
    };
    assert_eq!(
        field(handlers::log_set(&os, &cid(4), &session, &entry, rpe_21)),
        invalid("set.effort.halfPoints")
    );
    let empty_name = NewExerciseDto {
        name: "   ".to_owned(),
        mode: TrackingModeDto::WeightReps,
        scheme: None,
    };
    assert_eq!(
        field(handlers::create_exercise(&os, &cid(5), empty_name)),
        invalid("exercise.name")
    );
    assert_eq!(
        field(handlers::list_sessions(&os, None, 0)),
        invalid("limit")
    );
    assert_eq!(
        field(handlers::list_sessions(&os, None, 201)),
        invalid("limit")
    );
    assert_eq!(field(handlers::get_session(&os, "")), invalid("session"));

    /* None of those wrote anything: the entry still has no sets. */
    let sets = handlers::get_session(&os, &session).unwrap().entries[0]
        .sets
        .len();
    assert_eq!(sets, 0);
}

#[test]
fn reusing_a_command_id_for_another_action_is_internal_and_changes_nothing() {
    let os = os();
    let bench = bench(&os, 1);
    let before = handlers::list_sessions(&os, None, 10).unwrap();
    /* Command 1 created the exercise; reusing it to start a session replays that. */
    assert_eq!(
        code(handlers::start_session(
            &os,
            NOW,
            &cid(1),
            &NewSessionDto::default()
        )),
        ErrorCode::Internal
    );
    assert_eq!(handlers::list_sessions(&os, None, 10).unwrap(), before);
    let exercises: Vec<String> = handlers::list_exercises(&os)
        .unwrap()
        .into_iter()
        .map(|e| e.id)
        .collect();
    assert_eq!(exercises, [bench]);
}

#[test]
fn a_panic_on_the_blocking_pool_is_internal_and_the_engine_keeps_working() {
    let os = Arc::new(os());
    let panicked = tauri::async_runtime::block_on(blocking("test", || -> Result<(), IpcError> {
        panic!("a bug inside a handler");
    }));
    assert_eq!(panicked.unwrap_err().code, ErrorCode::Internal);

    let worker = Arc::clone(&os);
    let created =
        tauri::async_runtime::block_on(blocking("create_exercise", move || Ok(bench(&worker, 1))));
    assert!(created.is_ok());
    assert_eq!(handlers::list_exercises(&os).unwrap().len(), 1);
}
