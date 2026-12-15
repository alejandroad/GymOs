/*!
 * Stories about the entry guide: last time, what to beat and how each set
 * compares, read together while a session is logged (DD-17).
 */

use gymos_domain::progression::{SetResult, TargetKind};
use gymos_domain::{Load, SessionExerciseId, SessionId, SetType, TrackingMode, Uuid};
use gymos_engine::{EngineError, EntryGuide, Missing, Store, UpdateExercise};

use super::{double_progression, lift, log, sets};
use crate::builders::{kg, name, working};
use crate::gym::TestGym;

use SetResult::{Beat, Below, Matched};

/* ---- helpers ------------------------------------------------------------ */

fn guide<S: Store + Clone>(
    gym: &TestGym<S>,
    session: SessionId,
    entry: SessionExerciseId,
) -> EntryGuide {
    gym.os()
        .entry_guide(session, entry)
        .expect("the guide is read")
}

/** The next working set's target, as load × reps. */
fn next_working(guide: &EntryGuide) -> Option<(Load, u16)> {
    guide.next.working.map(|set| (set.load, set.reps.get()))
}

fn results(guide: &EntryGuide) -> Vec<SetResult> {
    guide.feedback.iter().map(|(_, f)| f.result).collect()
}

/* ---- stories ------------------------------------------------------------ */

/**
 * A workout logged at its target: each set is told what to beat, moves on
 * to the next one, and says how it did. After the last one nothing is left.
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn a_guided_workout_is_told_what_to_beat<S: Store + Clone>(gym: &TestGym<S>) {
    let scheme = Some(double_progression());
    let bench = gym.create_exercise("Bench Press", TrackingMode::WeightReps, scheme);
    let last = log(gym, bench, sets(kg(100, 0), &[8, 8, 7]));
    let session = gym.start_session(None);
    let entry = gym.add_exercise(session, bench);

    let mut logged = Vec::new();
    for _ in 0..3 {
        let guide = guide(gym, session, entry);
        assert_eq!(guide.baseline.as_ref().map(|b| b.session), Some(last));
        assert!(guide.has_scheme);
        assert_eq!(
            guide.target.as_ref().map(|t| t.kind),
            Some(TargetKind::Hold)
        );
        let target = guide.next.working.expect("a set is still to come");
        assert_eq!((target.load, target.reps.get()), (kg(100, 0), 8));
        let set = working(target.load, target.reps.get());
        logged.push(gym.log_set(session, entry, &set));
    }
    let done = guide(gym, session, entry);
    assert_eq!(next_working(&done), None);
    assert_eq!(results(&done), [Matched, Matched, Beat]);
    let ids: Vec<_> = done.feedback.iter().map(|(set, _)| *set).collect();
    assert_eq!(ids, logged);
}

/**
 * A top set takes last time's top set, so the next target depends on the
 * type of the next set, and an earlier label moves once one is logged.
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn a_top_set_has_its_own_target<S: Store + Clone>(gym: &TestGym<S>) {
    let scheme = Some(double_progression());
    let squat = gym.create_exercise("Squat", TrackingMode::WeightReps, scheme);
    let top = |n| working(kg(100, 0), n).set_type(SetType::TopSet);
    log(gym, squat, vec![top(6), working(kg(90, 0), 8)]);
    let session = gym.start_session(None);
    let entry = gym.add_exercise(session, squat);

    /* A warm-up is neither compared nor counted as a set done. */
    let warmup = working(kg(60, 0), 8).set_type(SetType::Warmup);
    gym.log_set(session, entry, &warmup);
    gym.log_set(session, entry, &working(kg(90, 0), 8));
    let before = guide(gym, session, entry);
    assert_eq!(results(&before), [Below]);
    let next_top = before.next.top_set.map(|set| (set.load, set.reps.get()));
    assert_eq!(next_top, Some((kg(100, 0), 7)));

    gym.log_set(session, entry, &top(7));
    let after = guide(gym, session, entry);
    assert_eq!(results(&after), [Matched, Beat]);
    assert_eq!(next_working(&after), None);
}

/**
 * Without a scheme there is no target, but sets are still compared. Giving
 * the exercise one brings the target on the next read.
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn a_target_needs_a_scheme<S: Store + Clone>(gym: &TestGym<S>) {
    let bench = lift(gym, "Bench Press");
    log(gym, bench, sets(kg(100, 0), &[8]));
    let session = gym.start_session(None);
    let entry = gym.add_exercise(session, bench);
    gym.log_set(session, entry, &working(kg(100, 0), 7));
    let before = guide(gym, session, entry);
    assert_eq!((before.has_scheme, &before.target), (false, &None));
    assert_eq!(results(&before), [Below]);

    gym.run(UpdateExercise {
        exercise: bench,
        name: name("Bench Press"),
        scheme: Some(double_progression()),
    })
    .expect("the scheme is set");
    let after = guide(gym, session, entry);
    assert!(after.has_scheme);
    assert_eq!(after.target.map(|t| t.kind), Some(TargetKind::Step));
}

/**
 * A deload asks for nothing and calls nothing "below", but still shows last
 * time. So does the first time an exercise is done, which has no last time.
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn a_deload_and_a_first_time_have_nothing_to_beat<S: Store + Clone>(gym: &TestGym<S>) {
    let scheme = Some(double_progression());
    let bench = gym.create_exercise("Bench Press", TrackingMode::WeightReps, scheme);
    let first = gym.start_session(None);
    let entry = gym.add_exercise(first, bench);
    gym.log_set(first, entry, &working(kg(100, 0), 8));
    let guide_first = guide(gym, first, entry);
    assert_eq!(guide_first.baseline, None);
    assert_eq!(guide_first.target, None);
    assert_eq!(guide_first.feedback, []);
    gym.finish(first);

    let easy = gym.start_session(None);
    let entry = gym.add_exercise(easy, bench);
    gym.log_set(easy, entry, &working(kg(60, 0), 8));
    assert_eq!(results(&guide(gym, easy, entry)), [Below]);
    gym.set_deload(easy, true);
    let deload = guide(gym, easy, entry);
    assert_eq!(deload.baseline.map(|b| b.session), Some(first));
    assert_eq!((deload.target, deload.feedback), (None, Vec::new()));
}

/**
 * A missing session or entry is said to be missing.
 *
 * # Panics
 *
 * If the engine or store misbehaves.
 */
pub fn a_guide_needs_an_entry_of_the_session<S: Store + Clone>(gym: &TestGym<S>) {
    let session = gym.start_session(None);
    let entry = SessionExerciseId::from_uuid(Uuid::from_u128(404));
    assert_eq!(
        gym.os().entry_guide(session, entry),
        Err(EngineError::NotFound(Missing::Entry { session, entry }))
    );
    let nowhere = SessionId::from_uuid(Uuid::from_u128(405));
    assert_eq!(
        gym.os().entry_guide(nowhere, entry),
        Err(EngineError::NotFound(Missing::Session(nowhere)))
    );
}
