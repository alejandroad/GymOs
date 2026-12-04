/*!
 * The list queries on SQLite (T-6), beyond the shared contract: rows
 * tombstoned by a future correction or by sync are never listed, and a
 * corrupt row fails the list instead of being skipped or passed through.
 *
 * Nothing in the engine tombstones an exercise or a session yet, so these
 * rows are set up with plain SQL.
 */

#[path = "support/sqlite.rs"]
mod support;

use gymos_domain::TrackingMode;
use gymos_engine::{EngineError, ReadTx, RepoError, Store};
use gymos_testkit::{SessionPlan, kg, working};
use support::{TempDb, file_gym};

#[test]
fn tombstoned_exercises_and_sessions_are_not_listed() {
    let db = TempDb::new();
    let gym = file_gym(&db);
    let bench = gym.create_exercise("Bench Press", TrackingMode::WeightReps, None);
    let squat = gym.create_exercise("Squat", TrackingMode::WeightReps, None);
    let plan = || SessionPlan::new().exercise(bench, [working(kg(100, 0), 5)]);
    let kept = gym.log_session(&plan()).session;
    let removed = gym.log_session(&plan()).session;
    let page = gym.os().sessions_before(None, 10).unwrap();
    let removed_header = *page.first().unwrap();
    assert_eq!(removed_header.id, removed, "the newest session");

    let conn = db.raw();
    let tombstone = |sql: &str, id: [u8; 16]| conn.execute(sql, [id]).unwrap();
    tombstone(
        "UPDATE exercises SET deleted = 1 WHERE id = ?1",
        squat.as_uuid().into_bytes(),
    );
    tombstone(
        "UPDATE sessions SET deleted = 1 WHERE id = ?1",
        removed.as_uuid().into_bytes(),
    );

    let names: Vec<String> = gym
        .os()
        .exercises()
        .unwrap()
        .into_iter()
        .map(|e| e.name.as_str().to_owned())
        .collect();
    assert_eq!(names, ["Bench Press"]);
    let ids: Vec<_> = gym
        .os()
        .sessions_before(None, 10)
        .unwrap()
        .into_iter()
        .map(|h| h.id)
        .collect();
    assert_eq!(ids, [kept]);
    /* A cursor left on the tombstoned session still pages on by position. */
    let cursor = Some((removed_header.started_at, removed_header.id));
    let next = gym.os().sessions_before(cursor, 10).unwrap();
    assert_eq!(next.iter().map(|h| h.id).collect::<Vec<_>>(), [kept]);
}

#[test]
fn a_corrupt_exercise_fails_the_list_without_leaking_its_value() {
    let db = TempDb::new();
    let gym = file_gym(&db);
    let bench = gym.create_exercise("Bench Press", TrackingMode::WeightReps, None);
    db.raw()
        .execute(
            "UPDATE exercises SET name = ?1 WHERE id = ?2",
            ("  secret padded name  ", bench.as_uuid().into_bytes()),
        )
        .unwrap();

    let Err(EngineError::Repo(RepoError::Corrupt(detail))) = gym.os().exercises() else {
        panic!("expected a corrupt-row error");
    };
    assert!(
        detail.contains("exercises") && detail.contains("name"),
        "{detail}"
    );
    assert!(!detail.contains("secret"), "{detail}");
}

#[test]
fn a_corrupt_session_fails_the_page() {
    let db = TempDb::new();
    let gym = file_gym(&db);
    let session = gym.log_session(&SessionPlan::new()).session;
    db.raw()
        .execute(
            "UPDATE sessions SET started_offset_min = 5000 WHERE id = ?1",
            [session.as_uuid().into_bytes()],
        )
        .unwrap();
    assert!(matches!(
        gym.store().read(|tx| Ok(tx.sessions_page(None, 10)?)),
        Err(EngineError::Repo(RepoError::Corrupt(_)))
    ));
}
