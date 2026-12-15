/*!
 * Corrections and "last time" through the handlers, over real SQLite. What
 * a correction does to verdicts is tested in the engine's stories
 * (`gymos_testkit::stories`); these tests cover the DTOs, the error codes
 * and replays at the IPC boundary.
 */

#![expect(
    clippy::unwrap_used,
    reason = "test helpers: an unexpected success or error is a failed test"
)]

#[path = "support/gym.rs"]
mod support;

use gymos_desktop::dto::{
    BaselineRuleDto, EffortDto, ExerciseChangesDto, LoggedSetDto, NewSetDto, SchemeDto,
    SetMetricsDto, TrackingModeDto,
};
use gymos_desktop::error::{ErrorCode, IpcError};
use gymos_desktop::handlers;
use support::{Os, bench, cid, kg, log_session, os, working};

fn rejected(result: Result<(), IpcError>) -> (ErrorCode, Option<String>) {
    let error = result.unwrap_err();
    (error.code, error.field)
}

fn missing(code: ErrorCode) -> (ErrorCode, Option<String>) {
    (code, None)
}

fn invalid(field: &str) -> (ErrorCode, Option<String>) {
    (ErrorCode::InvalidInput, Some(field.to_owned()))
}

fn sets(os: &Os, session: &str) -> Vec<LoggedSetDto> {
    let session = handlers::get_session(os, session).unwrap();
    session.entries.into_iter().flat_map(|e| e.sets).collect()
}

#[test]
fn a_set_is_edited_then_deleted() {
    let os = os();
    let bench = bench(&os, 1);
    let typo = [working(kg(1000), 8), working(kg(100), 7)];
    let (session, entry) = log_session(&os, 100, &bench, &typo);
    let first = sets(&os, &session)[0].id.clone();

    let fixed = NewSetDto {
        effort: Some(EffortDto::Rir { reps: 2 }),
        note: Some("felt fast".to_owned()),
        ..working(kg(100), 8)
    };
    handlers::edit_set(&os, &cid(2), &session, &entry, &first, fixed.clone()).unwrap();
    let after = sets(&os, &session);
    assert_eq!(after.len(), 2);
    assert_eq!(
        (&after[0].id, &after[0].metrics, &after[0].effort),
        (&first, &fixed.metrics, &fixed.effort)
    );
    assert_eq!(after[0].note, fixed.note);

    handlers::delete_set(&os, &cid(3), &session, &entry, &first).unwrap();
    handlers::delete_set(&os, &cid(3), &session, &entry, &first).unwrap();
    assert_eq!(sets(&os, &session), after[1..], "a replay deletes nothing");
    assert_eq!(
        rejected(handlers::delete_set(&os, &cid(4), &session, &entry, &first)),
        missing(ErrorCode::SetNotFound)
    );
}

#[test]
fn a_rejected_edit_names_the_value_and_changes_nothing() {
    let os = os();
    let bench = bench(&os, 1);
    let (session, entry) = log_session(&os, 100, &bench, &[working(kg(100), 8)]);
    let before = sets(&os, &session);
    let set = before[0].id.clone();
    let edit = |values| handlers::edit_set(&os, &cid(2), &session, &entry, &set, values);

    assert_eq!(
        rejected(edit(working(kg(100), 0))),
        invalid("values.metrics.reps")
    );
    let plank = NewSetDto {
        metrics: SetMetricsDto::Duration {
            seconds: 60,
            load: None,
        },
        ..working(kg(0), 1)
    };
    assert_eq!(rejected(edit(plank)), missing(ErrorCode::ModeMismatch));
    let not_an_id = handlers::edit_set(&os, &cid(2), &session, &entry, "nope", working(kg(100), 8));
    assert_eq!(rejected(not_an_id), invalid("set"));
    assert_eq!(sets(&os, &session), before);

    /* The failures recorded nothing, so the same command ID still works. */
    edit(working(kg(100), 9)).unwrap();
}

#[test]
fn an_exercise_is_removed_and_a_session_deleted() {
    let os = os();
    let bench = bench(&os, 1);
    let (first, entry) = log_session(&os, 100, &bench, &[working(kg(100), 8)]);
    let (second, _) = log_session(&os, 200, &bench, &[working(kg(100), 8)]);

    handlers::remove_exercise(&os, &cid(2), &first, &entry).unwrap();
    assert_eq!(handlers::get_session(&os, &first).unwrap().entries, []);
    assert_eq!(
        rejected(handlers::remove_exercise(&os, &cid(3), &first, &entry)),
        missing(ErrorCode::EntryNotFound)
    );

    handlers::delete_session(&os, &cid(4), &first).unwrap();
    let page = handlers::list_sessions(&os, None, 10).unwrap();
    let listed: Vec<&str> = page.sessions.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(listed, [second.as_str()]);
    assert_eq!(
        rejected(handlers::delete_session(&os, &cid(5), &first)),
        missing(ErrorCode::SessionNotFound)
    );
}

#[test]
fn an_exercise_is_renamed_and_given_a_scheme() {
    let os = os();
    let id = bench(&os, 1);
    let changes = ExerciseChangesDto {
        name: "Paused Bench Press".to_owned(),
        scheme: Some(SchemeDto {
            min_reps: 6,
            max_reps: 8,
            increment: kg(5),
        }),
    };
    handlers::update_exercise(&os, &cid(2), &id, changes.clone()).unwrap();
    let listed = handlers::list_exercises(&os).unwrap();
    let only = listed.first().unwrap();
    assert_eq!(
        (listed.len(), &only.id, &only.name, only.scheme, only.mode),
        (
            1,
            &id,
            &changes.name,
            changes.scheme,
            TrackingModeDto::WeightReps
        )
    );

    let update = |exercise: &str, changes| {
        rejected(handlers::update_exercise(&os, &cid(3), exercise, changes))
    };
    let nowhere = gymos_domain::Uuid::from_u128(404).to_string();
    assert_eq!(
        update(&nowhere, changes.clone()),
        missing(ErrorCode::ExerciseNotFound)
    );
    let blank = ExerciseChangesDto {
        name: " ".to_owned(),
        ..changes
    };
    assert_eq!(update(&id, blank), invalid("changes.name"));
    assert_eq!(handlers::list_exercises(&os).unwrap(), listed);
}

#[test]
fn last_time_is_the_baseline_the_verdict_will_use() {
    let os = os();
    let bench = bench(&os, 1);
    let (first, first_entry) = log_session(&os, 100, &bench, &[working(kg(100), 8)]);
    let (second, second_entry) = log_session(&os, 200, &bench, &[working(kg(100), 9)]);

    let baseline = |session, entry| handlers::entry_guide(&os, session, entry).unwrap().baseline;
    assert_eq!(baseline(&first, &first_entry), None);
    let baseline = baseline(&second, &second_entry).unwrap();
    assert_eq!(
        (&baseline.session, &baseline.rule, &baseline.entry.sets),
        (&first, &BaselineRuleDto::SameExercise, &sets(&os, &first))
    );
    let verdicts = handlers::session_verdicts(&os, &second).unwrap();
    assert_eq!(verdicts.entries[0].baseline.as_ref(), Some(&baseline));

    assert_eq!(
        handlers::entry_guide(&os, &second, &first_entry)
            .unwrap_err()
            .code,
        ErrorCode::EntryNotFound
    );
}
