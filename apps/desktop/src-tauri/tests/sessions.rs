/*!
 * Starting, finishing and editing whole sessions through the handlers, over
 * real SQLite (PROMPT-7 §5.1): the dates a user may enter, the error codes
 * and what the lists say. What each command does is tested in the engine's
 * stories (`gymos_testkit::stories`).
 */

#![expect(
    clippy::unwrap_used,
    reason = "test helpers: an unexpected success or error is a failed test"
)]

#[path = "support/gym.rs"]
mod support;

use gymos_desktop::dto::{
    NewSessionDto, SessionChangesDto, SessionDto, SessionSummaryDto, TimestampDto,
};
use gymos_desktop::error::{ErrorCode, IpcError};
use gymos_desktop::handlers;
use support::{NOW, Os, bench, cid, kg, log_session, os, working};

/** A moment `minutes` after the shell's clock, in UTC−6. */
fn from_now(minutes: i64) -> TimestampDto {
    TimestampDto {
        utc_ms: NOW.unix_millis() + minutes * 60_000,
        offset_min: -360,
    }
}

/** The year 26: what typing a two-digit year gives. */
const YEAR_26: TimestampDto = TimestampDto {
    utc_ms: -61_316_693_640_000,
    offset_min: 0,
};

/** The year 20226, a slip of the finger. */
const MISTYPED: TimestampDto = TimestampDto {
    utc_ms: 576_131_097_600_000,
    offset_min: 0,
};

fn rejected<T: std::fmt::Debug>(result: Result<T, IpcError>) -> (ErrorCode, Option<String>) {
    let error = result.unwrap_err();
    (error.code, error.field)
}

fn invalid(field: &str) -> (ErrorCode, Option<String>) {
    (ErrorCode::InvalidInput, Some(field.to_owned()))
}

fn start(os: &Os, command: u128, session: &NewSessionDto) -> Result<String, IpcError> {
    handlers::start_session(os, NOW, &cid(command), session)
}

fn started_at(at: TimestampDto) -> NewSessionDto {
    NewSessionDto {
        started_at: Some(at),
        ..NewSessionDto::default()
    }
}

fn get(os: &Os, session: &str) -> SessionDto {
    handlers::get_session(os, session).unwrap()
}

fn history(os: &Os) -> Vec<SessionSummaryDto> {
    handlers::list_sessions(os, None, 10).unwrap().sessions
}

/** What the edit form sends when nothing was touched. */
fn unchanged(session: &SessionDto) -> SessionChangesDto {
    SessionChangesDto {
        title: session.title.clone(),
        note: session.note.clone(),
        started_at: session.started_at,
        ended_at: None,
    }
}

#[test]
fn a_past_session_starts_again_on_another_day() {
    let os = os();
    let bench = bench(&os, 1);
    let (past, entry) = log_session(&os, 100, &bench, &[working(kg(100), 8)]);
    let again = NewSessionDto {
        title: Some("Push day".to_owned()),
        started_at: Some(from_now(-24 * 60)),
        repeat: Some(past.clone()),
    };
    let id = start(&os, 2, &again).unwrap();
    let session = get(&os, &id);
    assert_eq!(session.started_at, from_now(-24 * 60));
    assert_eq!(session.title.as_deref(), Some("Push day"));
    let [only] = session.entries.as_slice() else {
        unreachable!("one exercise was repeated, got {session:?}");
    };
    assert_eq!((&only.exercise, only.sets.len()), (&bench, 0));
    assert_ne!(only.id, entry);

    let nowhere = NewSessionDto {
        repeat: Some(cid(404)),
        ..NewSessionDto::default()
    };
    let missing = (ErrorCode::SessionNotFound, None);
    assert_eq!(rejected(start(&os, 3, &nowhere)), missing);
    let malformed = NewSessionDto {
        repeat: Some("nope".to_owned()),
        ..NewSessionDto::default()
    };
    assert_eq!(
        rejected(start(&os, 3, &malformed)),
        invalid("session.repeat")
    );
}

#[test]
fn a_start_in_the_future_or_a_mistyped_year_is_refused() {
    let os = os();
    assert_eq!(
        rejected(start(&os, 1, &started_at(from_now(1)))),
        invalid("session.startedAt")
    );
    assert_eq!(
        rejected(start(&os, 1, &started_at(MISTYPED))),
        invalid("session.startedAt.utcMs")
    );
    assert_eq!(history(&os), []);

    let id = start(&os, 1, &started_at(from_now(0))).unwrap();
    for (changes, field) in [
        (
            SessionChangesDto {
                started_at: from_now(1),
                ..unchanged(&get(&os, &id))
            },
            "changes.startedAt",
        ),
        (
            SessionChangesDto {
                started_at: MISTYPED,
                ..unchanged(&get(&os, &id))
            },
            "changes.startedAt.utcMs",
        ),
        (
            SessionChangesDto {
                ended_at: Some(from_now(1)),
                ..unchanged(&get(&os, &id))
            },
            "changes.endedAt",
        ),
        (
            SessionChangesDto {
                title: Some(" ".to_owned()),
                ..unchanged(&get(&os, &id))
            },
            "changes.title",
        ),
        (
            SessionChangesDto {
                note: Some(" ".to_owned()),
                ..unchanged(&get(&os, &id))
            },
            "changes.note",
        ),
    ] {
        let edit = handlers::edit_session(&os, NOW, &cid(2), &id, &changes);
        assert_eq!(rejected(edit), invalid(field));
    }
}

#[test]
fn finishing_takes_a_time_and_drops_what_was_not_done() {
    let os = os();
    let bench = bench(&os, 1);
    let id = start(&os, 2, &started_at(from_now(-600))).unwrap();
    let done = handlers::add_exercise(&os, &cid(3), &id, &bench).unwrap();
    handlers::add_exercise(&os, &cid(4), &id, &bench).unwrap();
    handlers::log_set(&os, &cid(5), &id, &done, working(kg(100), 8)).unwrap();

    let finish = |at| handlers::finish_session(&os, NOW, &cid(6), &id, Some(at));
    assert_eq!(rejected(finish(from_now(1))), invalid("endedAt"));
    assert_eq!(
        rejected(finish(from_now(-601))),
        (ErrorCode::EndsBeforeStart, None)
    );
    assert_eq!(get(&os, &id).entries.len(), 2, "nothing was removed");
    finish(from_now(-540)).unwrap();
    let session = get(&os, &id);
    assert_eq!(session.ended_at, Some(from_now(-540)));
    let left: Vec<&str> = session.entries.iter().map(|e| e.id.as_str()).collect();
    assert_eq!(left, [done]);
}

#[test]
fn a_session_is_edited_whole() {
    let os = os();
    let id = start(&os, 1, &started_at(from_now(-600))).unwrap();
    let edit = |command, changes: &SessionChangesDto| {
        handlers::edit_session(&os, NOW, &cid(command), &id, changes)
    };
    let with_end = SessionChangesDto {
        ended_at: Some(from_now(-540)),
        ..unchanged(&get(&os, &id))
    };
    assert_eq!(
        rejected(edit(2, &with_end)),
        (ErrorCode::SessionNotFinished, None)
    );
    handlers::finish_session(&os, NOW, &cid(3), &id, Some(from_now(-540))).unwrap();

    let moved = SessionChangesDto {
        title: Some("Pierna".to_owned()),
        note: Some("slept badly".to_owned()),
        started_at: from_now(-300),
        ended_at: Some(from_now(-240)),
    };
    edit(4, &moved).unwrap();
    edit(4, &moved).unwrap();
    let session = get(&os, &id);
    assert_eq!(
        (session.title.as_deref(), session.note.as_deref()),
        (Some("Pierna"), Some("slept badly"))
    );
    assert_eq!(
        (session.started_at, session.ended_at),
        (from_now(-300), Some(from_now(-240)))
    );
    assert_eq!(
        rejected(handlers::edit_session(&os, NOW, &cid(5), &cid(404), &moved)),
        (ErrorCode::SessionNotFound, None)
    );
}

/** It would read "Dec 13, 26" and sink to the bottom of the history. */
#[test]
fn a_two_digit_year_is_not_a_date() {
    let os = os();
    assert_eq!(
        rejected(start(&os, 1, &started_at(YEAR_26))),
        invalid("session.startedAt.utcMs")
    );
    let bench = bench(&os, 2);
    let (id, _) = log_session(&os, 100, &bench, &[working(kg(100), 8)]);
    let changes = SessionChangesDto {
        started_at: YEAR_26,
        ..unchanged(&get(&os, &id))
    };
    assert_eq!(
        rejected(handlers::edit_session(&os, NOW, &cid(3), &id, &changes)),
        invalid("changes.startedAt.utcMs")
    );
}

#[test]
fn the_lists_say_what_each_workout_was() {
    let os = os();
    let bench = bench(&os, 1);
    let sets = [working(kg(100), 8), working(kg(100), 7)];
    let (done, _) = log_session(&os, 100, &bench, &sets);
    let long_ago = NewSessionDto {
        title: Some("Push day".to_owned()),
        /* Before the test engine's own clock, which dates the other one. */
        started_at: Some(TimestampDto {
            utc_ms: 0,
            offset_min: 0,
        }),
        repeat: Some(done.clone()),
    };
    let open = start(&os, 2, &long_ago).unwrap();

    let summary = |id: &str, title: Option<&str>, sets| {
        let session = get(&os, id);
        SessionSummaryDto {
            id: id.to_owned(),
            started_at: session.started_at,
            ended_at: session.ended_at,
            template: None,
            deload: false,
            title: title.map(ToOwned::to_owned),
            exercises: vec![bench.clone()],
            sets,
        }
    };
    let (newest, oldest) = (summary(&done, None, 2), summary(&open, Some("Push day"), 0));
    assert_eq!(history(&os), [newest, oldest.clone()]);
    assert_eq!(handlers::unfinished_sessions(&os).unwrap(), [oldest]);
}
