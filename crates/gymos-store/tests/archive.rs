/*!
 * Archives over a real database (DD-16): a whole history survives the trip
 * through a file, and a refused or failed import leaves every row of every
 * table as it was.
 */

#![expect(clippy::unwrap_used, reason = "test setup; a panic is a failed test")]

#[path = "support/sqlite.rs"]
mod support;

use std::path::Path;
use std::sync::Arc;

use gymos_archive::Archive;
use gymos_domain::{Activity, DistanceUnit, Note, Session, TrackingMode, Uuid};
use gymos_engine::{
    Command, CommandId, CommandOutcome, DeleteSession, EditSession, EngineError, ImportArchive,
    ImportCounts, ImportError, ReadTx, RepoError, Snapshot, Store, WriteTx,
};
use gymos_testkit::strategies::{activity, session_with_exercises};
use gymos_testkit::{SessionPlan, TestGym, at, kg, name, working};
use proptest::prelude::*;
use rusqlite::types::Value;
use support::{Shared, TABLES, TempDb, file_gym, memory_gym};

/* ---- helpers ------------------------------------------------------------ */

/** A gym's whole history as the bytes of a file, exported at a fixed time. */
fn export<S: Store + Clone>(gym: &TestGym<S>) -> Vec<u8> {
    let Snapshot {
        exercises,
        sessions,
        activities,
    } = gym.os().export_snapshot().unwrap();
    gymos_archive::encode(&Archive {
        exported_at: at(0),
        exercises,
        sessions,
        activities,
    })
    .unwrap()
}

fn read(file: &[u8]) -> Snapshot {
    let archive = gymos_archive::decode(file).unwrap();
    Snapshot {
        exercises: archive.exercises,
        sessions: archive.sessions,
        activities: archive.activities,
    }
}

/** Previews and imports `snapshot`. */
fn import<S: Store + Clone>(
    gym: &TestGym<S>,
    snapshot: Snapshot,
) -> Result<CommandOutcome, EngineError> {
    let expected = gym.os().preview_import(&snapshot)?;
    gym.run(ImportArchive { snapshot, expected })
}

/** Every column of every row of every table. */
fn dump(db: &TempDb) -> Vec<(String, Vec<Vec<Value>>)> {
    let conn = db.raw();
    TABLES
        .iter()
        .map(|table| {
            let mut statement = conn
                .prepare(&format!("SELECT * FROM {table} ORDER BY 1"))
                .unwrap();
            let columns = statement.column_count();
            let rows = statement
                .query_map([], |row| (0..columns).map(|n| row.get(n)).collect())
                .unwrap();
            ((*table).to_owned(), rows.map(Result::unwrap).collect())
        })
        .collect()
}

/** A gym over a copy of the frozen schema v3 fixture. */
fn fixture_gym(db: &TempDb) -> TestGym<Shared> {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/schema_v3.sqlite");
    std::fs::copy(fixture, &db.path).unwrap();
    TestGym::with_store(Shared(Arc::new(db.open())))
}

/* ---- the round trip ----------------------------------------------------- */

#[test]
fn the_fixture_survives_a_trip_through_a_file() {
    let (from, to) = (TempDb::new(), TempDb::new());
    let (old, new) = (fixture_gym(&from), file_gym(&to));
    let file = export(&old);
    let snapshot = read(&file);
    assert!(snapshot.sessions.len() > 2 && !snapshot.activities.is_empty());

    import(&new, snapshot.clone()).unwrap();
    assert_eq!(export(&new), file, "byte for byte");
    for session in snapshot.sessions.iter().map(Session::id) {
        assert_eq!(
            new.os().session_verdicts(session),
            old.os().session_verdicts(session)
        );
    }
    let paces = |gym: &TestGym<Shared>| {
        let mut runs = gym.os().export_snapshot().unwrap().activities;
        runs.sort_by_key(Activity::id);
        runs.iter()
            .map(|run| run.pace(DistanceUnit::Kilometres))
            .collect::<Vec<_>>()
    };
    assert_eq!(paces(&new), paces(&old));
    assert!(paces(&new).iter().any(Option::is_some));

    let again = new.os().preview_import(&snapshot).unwrap();
    let all = |identical| ImportCounts {
        identical,
        ..ImportCounts::default()
    };
    assert_eq!(again.exercises, all(snapshot.exercises.len()));
    assert_eq!(again.sessions, all(snapshot.sessions.len()));
    assert_eq!(again.activities, all(snapshot.activities.len()));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn any_history_survives_a_trip_through_a_file(
        (exercises, session) in session_with_exercises(),
        activity in activity(),
    ) {
        let old = memory_gym();
        old.store().write(|tx| {
            for exercise in &exercises {
                tx.save_exercise(exercise)?;
            }
            tx.save_session(&session)?;
            tx.save_activity(&activity)?;
            Ok(())
        }).unwrap();
        let file = export(&old);
        let new = memory_gym();
        import(&new, read(&file)).unwrap();
        prop_assert_eq!(export(&new), file);
        let (stored, run) = new.store().read(|tx| {
            Ok((tx.session(session.id())?, tx.activity(activity.id())?))
        }).unwrap();
        prop_assert_eq!(stored, Some(session));
        prop_assert_eq!(run, Some(activity));
    }
}

/** Archive v1 already holds everything `EditSession` changes. */
#[test]
fn an_edited_session_survives_a_trip_through_a_file() {
    let (from, to) = (TempDb::new(), TempDb::new());
    let old = fixture_gym(&from);
    let before = export(&old);
    let session = old.os().export_snapshot().unwrap().sessions;
    let session = session.iter().find(|s| s.ended_at().is_some()).unwrap();
    /* The fixture already applied the IDs a test gym would generate. */
    let id = CommandId::from_uuid(Uuid::from_u128(0xED17));
    let edit = EditSession {
        session: session.id(),
        title: Some(name("Día de pecho")),
        note: Some(Note::new("typed up the next morning").unwrap()),
        started_at: at(1_000),
        ended_at: Some(at(3_601_000)),
    };
    let outcome = old.os().execute(Command::new(id, edit));
    assert_eq!(outcome, Ok(CommandOutcome::SessionEdited));
    let file = export(&old);
    assert_ne!(file, before);

    let new = file_gym(&to);
    import(&new, read(&file)).unwrap();
    assert_eq!(export(&new), file, "byte for byte");
    let stored = new.os().session(session.id()).unwrap();
    assert_eq!(stored, old.os().session(session.id()).unwrap());
    assert_eq!(stored.started_at(), at(1_000));
}

/* ---- all or nothing ----------------------------------------------------- */

#[test]
fn a_conflict_changes_no_row_of_any_table() {
    let (from, to) = (TempDb::new(), TempDb::new());
    let mut snapshot = read(&export(&fixture_gym(&from)));
    let here = file_gym(&to);
    let last = snapshot.sessions.pop().unwrap();
    import(&here, snapshot.clone()).unwrap();
    snapshot.sessions.push(last);
    snapshot
        .sessions
        .first_mut()
        .unwrap()
        .set_title(Some(name("Edited")));

    let before = dump(&to);
    assert!(matches!(
        import(&here, snapshot),
        Err(EngineError::Import(ImportError::Conflict(_)))
    ));
    assert_eq!(dump(&to), before);
}

/** A failure in the last table rolls the earlier ones back, retry included. */
#[test]
fn a_write_that_fails_part_way_leaves_nothing_behind() {
    let (from, to) = (TempDb::new(), TempDb::new());
    let snapshot = read(&export(&fixture_gym(&from)));
    let here = file_gym(&to);
    let expected = here.os().preview_import(&snapshot).unwrap();
    let command = Command::new(here.command_id(), ImportArchive { snapshot, expected });

    let empty = dump(&to);
    to.raw()
        .execute_batch(
            "CREATE TRIGGER disk_full BEFORE INSERT ON activities
             BEGIN SELECT RAISE(ABORT, 'disk full'); END",
        )
        .unwrap();
    assert!(matches!(
        here.os().execute(command.clone()),
        Err(EngineError::Repo(RepoError::Backend(_)))
    ));
    assert_eq!(dump(&to), empty);

    to.raw().execute_batch("DROP TRIGGER disk_full").unwrap();
    assert_eq!(
        here.os().execute(command),
        Ok(CommandOutcome::ArchiveImported)
    );
}

#[test]
fn a_deleted_session_keeps_its_tombstone() {
    let db = TempDb::new();
    let here = file_gym(&db);
    let bench = here.create_exercise("Bench Press", TrackingMode::WeightReps, None);
    let session = here
        .log_session(&SessionPlan::new().exercise(bench, [working(kg(100, 0), 8)]))
        .session;
    let snapshot = read(&export(&here));
    here.run(DeleteSession { session }).unwrap();
    let tables = |db| {
        dump(db)
            .into_iter()
            .filter(|(table, _)| table != "applied_commands")
            .collect::<Vec<_>>()
    };
    let before = tables(&db);
    import(&here, snapshot).unwrap();
    assert_eq!(tables(&db), before);
}
