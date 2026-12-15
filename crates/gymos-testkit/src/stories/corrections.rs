/*!
 * Stories about correcting what was logged (PROMPT-5 §6): what a correction
 * does to verdicts, and what late, repeated or misdirected corrections must
 * not do.
 *
 * The verdict stories start from golden example A (DD-13): bench at 100 kg
 * for 8, 8, 7, then 8, 9, 7, which is `Progressed`.
 */

use std::thread;

use gymos_domain::{
    DurationSecs, ExerciseId, LoggedSet, Session, SessionExerciseId, SessionId, SetId, SetMetrics,
};
use gymos_engine::{
    Command, CommandOutcome, DeleteSession, DeleteSet, DomainError, EditSet, EngineError, Missing,
    RemoveExercise, Store, UpdateExercise,
};

use super::{lift, sets, verdict_of, verdicts};
use crate::builders::{SetBuilder, kg, lb, name, rpe, working};
use crate::gym::{LoggedSession, SessionPlan, TestGym};

use gymos_domain::progression::Verdict::{InsufficientData, Matched, Progressed, Regressed};

/* ---- helpers ------------------------------------------------------------ */

/** Golden example A: the first session, then the one that progressed. */
fn golden_a<S: Store + Clone>(gym: &TestGym<S>) -> (LoggedSession, LoggedSession) {
    let bench = lift(gym, "Bench Press");
    let log =
        |reps: &[u16]| gym.log_session(&SessionPlan::new().exercise(bench, sets(kg(100, 0), reps)));
    let (first, second) = (log(&[8, 8, 7]), log(&[8, 9, 7]));
    assert_eq!(verdict_of(gym, second.session).verdict, Progressed);
    (first, second)
}

fn only_entry(logged: &LoggedSession) -> SessionExerciseId {
    *logged.entries.first().expect("one entry was logged")
}

fn session<S: Store + Clone>(gym: &TestGym<S>, id: SessionId) -> Session {
    gym.os().session(id).expect("the session is stored")
}

/** The sets of one entry, as stored. */
fn stored_sets<S: Store + Clone>(
    gym: &TestGym<S>,
    id: SessionId,
    entry: SessionExerciseId,
) -> Vec<LoggedSet> {
    session(gym, id)
        .entry(entry)
        .expect("the entry is stored")
        .sets()
        .to_vec()
}

/** The `n`-th set (from 1) of a session's only entry. */
fn nth_set<S: Store + Clone>(gym: &TestGym<S>, logged: &LoggedSession, n: usize) -> SetId {
    stored_sets(gym, logged.session, only_entry(logged))
        .get(n - 1)
        .expect("the set was logged")
        .id
}

fn edit<S: Store + Clone>(
    gym: &TestGym<S>,
    logged: &LoggedSession,
    set: SetId,
    to: &SetBuilder,
) -> Result<CommandOutcome, EngineError> {
    gym.run(to.edit(logged.session, only_entry(logged), set))
}

/** Everything a lifter can see: the history and every session in it. */
fn everything<S: Store + Clone>(gym: &TestGym<S>) -> Vec<Session> {
    gym.os()
        .sessions_before(None, u16::MAX)
        .expect("the history is read")
        .into_iter()
        .map(|summary| session(gym, summary.header.id))
        .collect()
}

/* ---- verdicts after a correction ---------------------------------------- */

/**
 * Editing set 2 from 9 reps to 8 makes the session identical to the last.
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn editing_a_set_to_last_times_reps_matches<S: Store + Clone>(gym: &TestGym<S>) {
    let (_, second) = golden_a(gym);
    let set = nth_set(gym, &second, 2);
    let outcome = edit(gym, &second, set, &working(kg(100, 0), 8));
    assert_eq!(outcome, Ok(CommandOutcome::SetEdited));
    assert_eq!(verdict_of(gym, second.session).verdict, Matched);
}

/**
 * Editing set 2 from 9 reps to 7 makes it one rep fewer than last time.
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn editing_a_set_below_last_time_regresses<S: Store + Clone>(gym: &TestGym<S>) {
    let (_, second) = golden_a(gym);
    let set = nth_set(gym, &second, 2);
    edit(gym, &second, set, &working(kg(100, 0), 7)).expect("the set is edited");
    assert_eq!(verdict_of(gym, second.session).verdict, Regressed);
}

/**
 * Without the first session there is nothing to compare with.
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn deleting_the_baseline_session_leaves_nothing_to_compare<S: Store + Clone>(gym: &TestGym<S>) {
    let (first, second) = golden_a(gym);
    let outcome = gym.run(DeleteSession {
        session: first.session,
    });
    assert_eq!(outcome, Ok(CommandOutcome::SessionDeleted));
    assert_eq!(verdict_of(gym, second.session).verdict, InsufficientData);
}

/**
 * Nor is there if the first session no longer contains the exercise.
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn removing_the_baseline_entry_leaves_nothing_to_compare<S: Store + Clone>(gym: &TestGym<S>) {
    let (first, second) = golden_a(gym);
    let outcome = gym.run(RemoveExercise {
        session: first.session,
        entry: only_entry(&first),
    });
    assert_eq!(outcome, Ok(CommandOutcome::ExerciseRemoved));
    assert_eq!(session(gym, first.session).exercises(), []);
    assert_eq!(verdict_of(gym, second.session).verdict, InsufficientData);
}

/* ---- what a correction changes, and nothing else ------------------------ */

/**
 * An edit replaces every value of one set, clearing what it leaves out,
 * and keeps the set's ID and place.
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn an_edit_replaces_the_whole_set_in_place<S: Store + Clone>(gym: &TestGym<S>) {
    let (_, second) = golden_a(gym);
    let entry = only_entry(&second);
    let set = nth_set(gym, &second, 2);
    let mut expected = stored_sets(gym, second.session, entry);

    let full = working(lb(225, 0), 5).effort(rpe(17)).note("paused");
    edit(gym, &second, set, &full).expect("the set is edited");
    if let Some(changed) = expected.get_mut(1) {
        *changed = full.build(set);
    }
    assert_eq!(stored_sets(gym, second.session, entry), expected);

    let bare = working(kg(100, 0), 5);
    edit(gym, &second, set, &bare).expect("the set is edited");
    if let Some(changed) = expected.get_mut(1) {
        *changed = bare.build(set);
    }
    assert_eq!(stored_sets(gym, second.session, entry), expected);
}

/**
 * Renaming an exercise and setting its scheme keeps its ID, its tracking
 * mode and its history.
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn updating_an_exercise_keeps_its_mode_and_history<S: Store + Clone>(gym: &TestGym<S>) {
    let (_, second) = golden_a(gym);
    let exercises = || gym.os().exercises().expect("the exercises are listed");
    let mut expected = exercises();
    let bench = expected.first_mut().expect("bench exists");
    bench.name = name("Paused Bench Press");
    bench.scheme = None;
    let update = UpdateExercise {
        exercise: bench.id,
        name: bench.name.clone(),
        scheme: bench.scheme,
    };
    assert_eq!(gym.run(update), Ok(CommandOutcome::ExerciseUpdated));
    assert_eq!(exercises(), expected);
    assert_eq!(verdict_of(gym, second.session).verdict, Progressed);

    let missing = ExerciseId::from_uuid(gymos_domain::Uuid::from_u128(404));
    let nowhere = gym.run(UpdateExercise {
        exercise: missing,
        name: name("Nothing"),
        scheme: None,
    });
    assert_eq!(
        nowhere,
        Err(EngineError::NotFound(Missing::Exercise(missing)))
    );
    assert_eq!(exercises(), expected);
}

/* ---- adversarial -------------------------------------------------------- */

/**
 * A retry of the `LogSet` that created a set, arriving after the set was
 * deleted, gets the old answer and doesn't bring the set back.
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn a_late_retry_never_revives_a_deleted_set<S: Store + Clone>(gym: &TestGym<S>) {
    let (_, second) = golden_a(gym);
    let entry = only_entry(&second);
    let log = Command::new(
        gym.command_id(),
        working(kg(1000, 0), 5).log_into(second.session, entry),
    );
    let first = gym.os().execute(log.clone()).expect("the set is logged");
    let CommandOutcome::SetLogged(set) = first else {
        panic!("expected SetLogged, got {first:?}");
    };
    gym.run(DeleteSet {
        session: second.session,
        entry,
        set,
    })
    .expect("the set is deleted");
    let without = everything(gym);

    assert_eq!(gym.os().execute(log), Ok(first));
    assert_eq!(everything(gym), without);
}

/**
 * Deleting twice: the same command is a replay, a new one finds nothing.
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn deleting_twice_replays_or_finds_nothing<S: Store + Clone>(gym: &TestGym<S>) {
    let (first, second) = golden_a(gym);
    let entry = only_entry(&second);
    let set = nth_set(gym, &second, 2);
    let delete_set = DeleteSet {
        session: second.session,
        entry,
        set,
    };
    let remove = RemoveExercise {
        session: second.session,
        entry,
    };
    let delete_session = DeleteSession {
        session: first.session,
    };
    let twice = |command: Command, done: CommandOutcome, missing: Missing| {
        let again = Command::new(gym.command_id(), command.kind.clone());
        assert_eq!(gym.os().execute(command.clone()), Ok(done));
        let after = everything(gym);
        assert_eq!(gym.os().execute(command), Ok(done), "a replay");
        assert_eq!(
            gym.os().execute(again),
            Err(EngineError::NotFound(missing)),
            "a new command"
        );
        assert_eq!(everything(gym), after);
    };
    twice(
        Command::new(gym.command_id(), delete_set),
        CommandOutcome::SetDeleted,
        Missing::Set { entry, set },
    );
    twice(
        Command::new(gym.command_id(), remove),
        CommandOutcome::ExerciseRemoved,
        Missing::Entry {
            session: second.session,
            entry,
        },
    );
    twice(
        Command::new(gym.command_id(), delete_session),
        CommandOutcome::SessionDeleted,
        Missing::Session(first.session),
    );
}

/**
 * Two edits of one set at the same moment leave one of them complete,
 * never a mix of both.
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn simultaneous_edits_never_mix<S: Store + Clone>(gym: &TestGym<S>) {
    let (_, second) = golden_a(gym);
    let entry = only_entry(&second);
    let set = nth_set(gym, &second, 2);
    let heavy = working(kg(120, 0), 3).effort(rpe(18)).note("heavy");
    let light = working(lb(135, 0), 12).effort(rpe(12)).note("light");
    for _ in 0..20 {
        thread::scope(|scope| {
            for values in [&heavy, &light] {
                scope.spawn(|| edit(gym, &second, set, values).expect("the set is edited"));
            }
        });
        let stored = stored_sets(gym, second.session, entry);
        assert_eq!(stored.len(), 3);
        let result = stored.get(1).expect("set 2 is still there");
        assert!(
            *result == heavy.build(set) || *result == light.build(set),
            "a mix: {result:?}"
        );
    }
}

/**
 * An edit can't turn a bench set into a plank, and a refused edit changes
 * nothing.
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn an_edit_to_another_mode_changes_nothing<S: Store + Clone>(gym: &TestGym<S>) {
    let (_, second) = golden_a(gym);
    let set = nth_set(gym, &second, 2);
    let before = everything(gym);
    let plank = SetBuilder::new(SetMetrics::Duration {
        duration: DurationSecs::new(60).expect("a valid duration"),
        load: None,
    });
    let refused = edit(gym, &second, set, &plank);
    assert!(
        matches!(
            refused,
            Err(EngineError::Domain(DomainError::Session(
                gymos_domain::SessionError::ModeMismatch { .. }
            )))
        ),
        "{refused:?}"
    );
    assert_eq!(everything(gym), before);
}

/**
 * A set is only found in its own entry: naming a set of another entry or
 * another session edits and deletes nothing.
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn a_set_is_only_found_in_its_own_entry<S: Store + Clone>(gym: &TestGym<S>) {
    let (first, second) = golden_a(gym);
    let squat = lift(gym, "Squat");
    let squats = gym.add_exercise(second.session, squat);
    let elsewhere = nth_set(gym, &first, 1);
    let neighbour = nth_set(gym, &second, 1);
    let before = everything(gym);

    for (entry, set) in [(only_entry(&second), elsewhere), (squats, neighbour)] {
        let missing = Err(EngineError::NotFound(Missing::Set { entry, set }));
        let to = working(kg(60, 0), 5);
        let edit: EditSet = to.edit(second.session, entry, set);
        assert_eq!(gym.run(edit), missing);
        assert_eq!(
            gym.run(DeleteSet {
                session: second.session,
                entry,
                set
            }),
            missing
        );
    }
    /* Nor can an entry be removed through another session. */
    let foreign = only_entry(&first);
    assert_eq!(
        gym.run(RemoveExercise {
            session: second.session,
            entry: foreign
        }),
        Err(EngineError::NotFound(Missing::Entry {
            session: second.session,
            entry: foreign
        }))
    );
    assert_eq!(everything(gym), before);
}

/**
 * A deleted session is gone from the history, from "last time" and from
 * direct reads, and no command can bring it back.
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn a_deleted_session_is_gone_everywhere<S: Store + Clone>(gym: &TestGym<S>) {
    let (first, second) = golden_a(gym);
    let last_time = || {
        gym.os()
            .last_time(second.session, only_entry(&second))
            .expect("last time is read")
            .map(|baseline| baseline.session)
    };
    assert_eq!(last_time(), Some(first.session));
    gym.run(DeleteSession {
        session: first.session,
    })
    .expect("the session is deleted");

    let gone = EngineError::NotFound(Missing::Session(first.session));
    assert_eq!(last_time(), None);
    assert_eq!(gym.os().session(first.session), Err(gone.clone()));
    assert_eq!(gym.os().session_verdicts(first.session), Err(gone.clone()));
    let listed: Vec<SessionId> = everything(gym).iter().map(Session::id).collect();
    assert_eq!(listed, [second.session]);

    let log = working(kg(100, 0), 5).log_into(first.session, only_entry(&first));
    assert_eq!(gym.run(log), Err(gone.clone()));
    assert_eq!(
        gym.run(gymos_engine::SetDeload {
            session: first.session,
            deload: true
        }),
        Err(gone)
    );
    assert_eq!(everything(gym).len(), 1, "no write brought it back");
    assert_eq!(verdicts(gym, second.session).entries.len(), 1);
}
