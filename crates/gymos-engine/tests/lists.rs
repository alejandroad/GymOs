/*!
 * The list queries on `GymOs<TestPorts>`: the exercise list, one whole
 * session, and the paged history (T-6). The stories also run over SQLite
 * in `gymos-store/tests/engine.rs`.
 */

use gymos_domain::{SessionId, TrackingMode, Uuid};
use gymos_engine::{EngineError, Missing, ReadTx, Store};
use gymos_testkit::{SessionPlan, TestGym, kg, stories, working};

#[test]
fn the_exercise_list_is_ordered_by_name() {
    stories::the_exercise_list_is_ordered_by_name(&TestGym::new());
}

#[test]
fn the_history_pages_newest_first_without_gaps() {
    stories::the_history_pages_newest_first_without_gaps(&TestGym::new());
}

#[test]
fn a_session_is_read_whole_and_a_missing_one_is_not_found() {
    let gym = TestGym::new();
    let bench = gym.create_exercise("Bench Press", TrackingMode::WeightReps, None);
    let logged = gym.log_session(
        &SessionPlan::new()
            .deload()
            .exercise(bench, [working(kg(100, 0), 8), working(kg(100, 0), 7)]),
    );

    let stored = gym
        .store()
        .read(|tx| Ok(tx.session(logged.session)?))
        .unwrap();
    assert_eq!(gym.os().session(logged.session).map(Some), Ok(stored));

    let nowhere = SessionId::from_uuid(Uuid::from_u128(404));
    assert_eq!(
        gym.os().session(nowhere),
        Err(EngineError::NotFound(Missing::Session(nowhere)))
    );
}

#[test]
fn listing_changes_nothing() {
    let gym = TestGym::new();
    gym.create_exercise("Bench Press", TrackingMode::WeightReps, None);
    gym.log_session(&SessionPlan::new());
    let before = gym.store().snapshot();
    gym.os().exercises().unwrap();
    gym.os().sessions_before(None, 10).unwrap();
    assert_eq!(gym.store().snapshot(), before);
}
