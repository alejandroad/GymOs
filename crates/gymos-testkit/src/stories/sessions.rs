/*!
 * Stories about starting, finishing and correcting whole sessions
 * (PROMPT-7 §5.1): repeating a past workout, moving one to the day it
 * happened, and dropping what was planned but not done.
 */

use gymos_domain::progression::Verdict::{Matched, Progressed, Regressed};
use gymos_domain::{
    Note, Session, SessionError, SessionExercise, SessionId, Source, Timestamp, Uuid,
};
use gymos_engine::{
    Command, CommandOutcome, DeleteSession, DomainError, EditSession, EngineError, FinishSession,
    Missing, StartSession, Store,
};

use super::{DAY, lift, log, log_at, sets, verdict_of};
use crate::builders::{at, kg, name};
use crate::gym::{LoggedSession, SessionPlan, TestGym};

/* ---- helpers ------------------------------------------------------------ */

fn session<S: Store + Clone>(gym: &TestGym<S>, id: SessionId) -> Session {
    gym.os().session(id).expect("the session is stored")
}

const fn repeating(session: SessionId) -> StartSession {
    StartSession {
        started_at: None,
        template: None,
        title: None,
        repeat: Some(session),
        source: Source::Manual,
    }
}

fn start<S: Store + Clone>(gym: &TestGym<S>, command: StartSession) -> Session {
    match gym.run(command) {
        Ok(CommandOutcome::SessionStarted(id)) => session(gym, id),
        other => panic!("expected SessionStarted, got {other:?}"),
    }
}

/** What an edit that changes nothing would send. */
fn unchanged(session: &Session) -> EditSession {
    EditSession {
        session: session.id(),
        title: session.title().cloned(),
        note: session.note().cloned(),
        started_at: session.started_at(),
        ended_at: None,
    }
}

fn later(time: Timestamp, millis: i64) -> Timestamp {
    Timestamp::new(time.unix_millis() + millis, time.offset())
}

/**
 * A finished deload called "Push day", with a note, from a template: bench,
 * dips, then bench again.
 */
fn push_day<S: Store + Clone>(gym: &TestGym<S>) -> LoggedSession {
    let (bench, dips) = (lift(gym, "Bench Press"), lift(gym, "Dips"));
    let logged = gym.log_session(
        &SessionPlan::new()
            .template(super::template(1))
            .deload()
            .exercise(bench, sets(kg(100, 0), &[8, 8]))
            .exercise(dips, sets(kg(20, 0), &[10]))
            .exercise(bench, sets(kg(60, 0), &[12])),
    );
    gym.run(EditSession {
        title: Some(name("Push day")),
        note: Some(Note::new("shoulder felt off").expect("valid note")),
        ..unchanged(&session(gym, logged.session))
    })
    .expect("the session is edited");
    logged
}

/* ---- starting again ----------------------------------------------------- */

/**
 * Repeating a session copies its exercises in order, twice if one was done
 * twice, and its title. It copies no sets, note, deload mark or template,
 * and gives every entry a new ID. The repeated session doesn't change.
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn repeating_a_session_copies_its_exercises_and_title<S: Store + Clone>(gym: &TestGym<S>) {
    let source = session(gym, push_day(gym).session);
    let again = start(gym, repeating(source.id()));

    let exercises = |s: &Session| -> Vec<_> {
        s.exercises()
            .iter()
            .map(SessionExercise::exercise)
            .collect()
    };
    assert_eq!(exercises(&again), exercises(&source));
    assert_eq!(again.exercises().len(), 3);
    assert!(again.exercises().iter().all(|e| e.sets().is_empty()));
    assert!(
        again
            .exercises()
            .iter()
            .all(|e| source.entry(e.id()).is_none()),
        "every entry has a new ID"
    );
    assert_ne!(again.id(), source.id());
    assert_eq!(again.title(), Some(&name("Push day")));
    assert_eq!(
        (
            again.note(),
            again.is_deload(),
            again.template(),
            again.ended_at()
        ),
        (None, false, None, None)
    );
    assert_eq!(session(gym, source.id()), source, "the past is unchanged");
}

/**
 * A title given when repeating wins over the old one, and the start can be
 * in the past.
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn a_repeated_session_can_have_its_own_title_and_day<S: Store + Clone>(gym: &TestGym<S>) {
    let source = push_day(gym).session;
    let again = start(
        gym,
        StartSession {
            started_at: Some(at(1_000)),
            title: Some(name("Light push")),
            ..repeating(source)
        },
    );
    assert_eq!(again.title(), Some(&name("Light push")));
    assert_eq!(again.started_at(), at(1_000));
    assert_eq!(again.exercises().len(), 3);
}

/**
 * Retrying "start again" starts one session, with one set of entries.
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn a_retried_repeat_starts_one_session<S: Store + Clone>(gym: &TestGym<S>) {
    let source = push_day(gym).session;
    let command = Command::new(gym.command_id(), repeating(source));
    let first = gym.os().execute(command.clone());
    assert!(matches!(first, Ok(CommandOutcome::SessionStarted(_))));
    assert_eq!(gym.os().execute(command), first);
    let history = gym.os().sessions_before(None, 10).expect("a page is read");
    let sizes: Vec<_> = history.iter().map(|s| s.exercises.len()).collect();
    assert_eq!(sizes, [3, 3], "the past session and one repeat");
}

/**
 * A session that never existed or was deleted can't be repeated, and
 * nothing is started.
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn a_missing_session_cannot_be_repeated<S: Store + Clone>(gym: &TestGym<S>) {
    let deleted = push_day(gym).session;
    gym.run(DeleteSession { session: deleted })
        .expect("the session is deleted");
    for gone in [deleted, SessionId::from_uuid(Uuid::from_u128(404))] {
        assert_eq!(
            gym.run(repeating(gone)),
            Err(EngineError::NotFound(Missing::Session(gone)))
        );
    }
    let history = gym.os().sessions_before(None, 10).expect("a page is read");
    assert_eq!(history, []);
}

/* ---- correcting --------------------------------------------------------- */

/**
 * An edit replaces the title, the note and both times in one step, and
 * touches nothing else. A title and note left out are cleared, and an end
 * left out is kept.
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn editing_a_session_replaces_its_details_only<S: Store + Clone>(gym: &TestGym<S>) {
    let before = session(gym, push_day(gym).session);
    let (start, end) = (
        later(before.started_at(), DAY),
        later(before.started_at(), DAY + 1),
    );
    /* The new start is after the old end, so one time at a time would fail. */
    assert!(before.ended_at().is_some_and(|end| end.is_before(start)));
    let outcome = gym.run(EditSession {
        title: None,
        note: None,
        started_at: start,
        ended_at: Some(end),
        ..unchanged(&before)
    });
    assert_eq!(outcome, Ok(CommandOutcome::SessionEdited));

    let mut expected = before;
    expected.set_title(None);
    expected.set_note(None);
    expected
        .reschedule(start, Some(end))
        .expect("the end is after the start");
    assert_eq!(session(gym, expected.id()), expected);

    gym.run(EditSession {
        title: Some(name("Pull day")),
        ..unchanged(&expected)
    })
    .expect("the session is edited");
    let edited = session(gym, expected.id());
    assert_eq!(edited.title(), Some(&name("Pull day")));
    assert_eq!(edited.ended_at(), Some(end), "no end given, so it is kept");
}

/**
 * A refused edit changes nothing: an end before the start, or an end for a
 * session in progress. Editing never finishes a session.
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn a_refused_session_edit_changes_nothing<S: Store + Clone>(gym: &TestGym<S>) {
    let refused = |reason| Err(EngineError::Domain(DomainError::Session(reason)));
    let done = session(gym, push_day(gym).session);
    let open = session(gym, gym.start_session(None));
    for (edit, reason) in [
        (
            EditSession {
                started_at: later(done.started_at(), DAY),
                title: Some(name("Never saved")),
                ..unchanged(&done)
            },
            SessionError::EndsBeforeStart,
        ),
        (
            EditSession {
                ended_at: Some(later(open.started_at(), 1)),
                title: Some(name("Never saved")),
                ..unchanged(&open)
            },
            SessionError::NotFinished,
        ),
    ] {
        assert_eq!(gym.run(edit), refused(reason));
    }
    assert_eq!(session(gym, done.id()), done);
    assert_eq!(session(gym, open.id()), open);

    gym.run(EditSession {
        title: Some(name("Legs")),
        ..unchanged(&open)
    })
    .expect("a session in progress can be renamed");
    let renamed = session(gym, open.id());
    assert_eq!(
        (renamed.title(), renamed.ended_at()),
        (Some(&name("Legs")), None)
    );

    let nowhere = SessionId::from_uuid(Uuid::from_u128(404));
    assert_eq!(
        gym.run(EditSession {
            session: nowhere,
            ..unchanged(&done)
        }),
        Err(EngineError::NotFound(Missing::Session(nowhere)))
    );
}

/**
 * Moving a session's start before another one swaps which is "last time",
 * and both verdicts follow: 100 kg × 8, then × 9 is progress. Recorded the
 * other way round, the 8 is a regression and the 9 has nothing earlier.
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn moving_a_start_swaps_which_session_is_last_time<S: Store + Clone>(gym: &TestGym<S>) {
    let bench = lift(gym, "Bench Press");
    let oldest = log_at(gym, at(0), bench, &sets(kg(100, 0), &[8]));
    let eight = log_at(gym, at(DAY), bench, &sets(kg(100, 0), &[8]));
    let nine = log_at(gym, at(2 * DAY), bench, &sets(kg(100, 0), &[9]));
    let baseline = |id| super::baseline_of(gym, id).map(|(session, _)| session);
    let verdict = |id| verdict_of(gym, id).verdict;
    assert_eq!((baseline(eight), verdict(eight)), (Some(oldest), Matched));
    assert_eq!((baseline(nine), verdict(nine)), (Some(eight), Progressed));

    let half_a_day = DAY / 2;
    gym.run(EditSession {
        started_at: at(half_a_day),
        ended_at: Some(at(half_a_day + 1)),
        ..unchanged(&session(gym, nine))
    })
    .expect("the session is moved");
    assert_eq!((baseline(nine), verdict(nine)), (Some(oldest), Progressed));
    assert_eq!((baseline(eight), verdict(eight)), (Some(nine), Regressed));
}

/* ---- finishing ---------------------------------------------------------- */

/**
 * Finishing can drop the exercises that were planned but not done. It keeps
 * every entry with a set, and a session left with none can still be
 * finished. Without asking, they stay.
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn finishing_can_remove_what_was_not_done<S: Store + Clone>(gym: &TestGym<S>) {
    let source = push_day(gym).session;
    let finish = |session, remove_empty| {
        gym.run(FinishSession {
            session,
            ended_at: None,
            remove_empty,
        })
        .expect("the session is finished");
    };

    let again = start(gym, repeating(source));
    let [_, dips, _] = again.exercises() else {
        panic!("three exercises were repeated");
    };
    gym.log_set(
        again.id(),
        dips.id(),
        &crate::builders::working(kg(20, 0), 11),
    );
    finish(again.id(), true);
    let done = session(gym, again.id());
    assert!(done.ended_at().is_some());
    let [left] = done.exercises() else {
        panic!("only the dips were done, got {:?}", done.exercises());
    };
    assert_eq!((left.id(), left.sets().len()), (dips.id(), 1));

    let nothing_done = start(gym, repeating(source)).id();
    finish(nothing_done, true);
    let finished = session(gym, nothing_done);
    assert!(finished.ended_at().is_some());
    assert_eq!(finished.exercises(), []);

    let kept = start(gym, repeating(source)).id();
    finish(kept, false);
    assert_eq!(session(gym, kept).exercises().len(), 3);
}

/**
 * A workout typed up from a past day stays findable while it is in
 * progress, below sessions that are newer and finished.
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn an_unfinished_session_from_the_past_is_found<S: Store + Clone>(gym: &TestGym<S>) {
    let bench = lift(gym, "Bench Press");
    let unfinished = || -> Vec<SessionId> {
        let found = gym.os().unfinished_sessions().expect("the list is read");
        found.iter().map(|s| s.header.id).collect()
    };
    log(gym, bench, sets(kg(100, 0), &[8]));
    assert_eq!(unfinished(), []);
    let past = start(
        gym,
        StartSession {
            started_at: Some(at(1_000)),
            repeat: None,
            ..repeating(SessionId::from_uuid(Uuid::nil()))
        },
    );
    let now = gym.start_session(None);
    assert_eq!(unfinished(), [now, past.id()]);
    gym.finish(now);
    assert_eq!(unfinished(), [past.id()]);
    gym.finish(past.id());
    assert_eq!(unfinished(), []);
}
