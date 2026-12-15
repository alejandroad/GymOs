/*!
 * Upgrade tests (DD-04, S-10): the committed fixture of every schema
 * version opens, migrates to the latest schema, and reads back exactly what
 * that version wrote.
 *
 * `tests/fixtures/schema_v<n>.sqlite` was written by that version's
 * generator below, while it was the latest. A released version's fixture is
 * frozen: never regenerate it. Each new schema version adds its own fixture
 * and generator.
 *
 * The check regenerates the same history in memory with the current code
 * and compares the two through the store API, so it keeps working as the
 * schema changes underneath.
 */

#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "test setup helpers; a panic is a failed test"
)]

#[path = "support/sqlite.rs"]
mod support;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gymos_domain::progression::{ProgressionScheme, RepRange};
use gymos_domain::{
    ActivityDetails, ActivityKind, Distance, DistanceUnit, DurationSecs, Effort, ElapsedTime,
    ElevationGain, Energy, Environment, ExerciseId, HeartRate, ImportFormat, LoggedSet, Note,
    PerceivedEffort, Rir, Session, SessionExercise, SessionExerciseId, SessionId, SetId,
    SetMetrics, SetType, Source, TemplateId, TrackingMode, Uuid,
};
use gymos_engine::{
    CommandId, CommandKind, CommandOutcome, DeleteActivity, DeleteSession, DeleteSet, EditActivity,
    LogActivity, ReadTx, RemoveExercise, StartSession, Store, UpdateExercise, WriteTx,
};
use gymos_store::{OpenError, SqliteStore, StoreConfig};
use gymos_testkit::{SessionPlan, SetBuilder, TestGym, at, kg, lb, name, reps, rpe, working};
use support::{LATEST, Shared, TempDb, memory_gym, user_version};

fn fixture(version: i64) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/fixtures/schema_v{version}.sqlite"))
}

/* ---- the v1 history ----------------------------------------------------- */

/** What the history created, so the two copies can be compared. */
struct History {
    exercises: Vec<ExerciseId>,
    sessions: Vec<SessionId>,
}

/** One set's measurements in every tracking mode. */
fn every_mode() -> [SetMetrics; 8] {
    let secs = |s| DurationSecs::new(s).unwrap();
    [
        SetMetrics::WeightReps {
            load: lb(225, 0),
            reps: reps(5),
        },
        SetMetrics::BodyweightReps { reps: reps(12) },
        SetMetrics::WeightedBodyweight {
            added: kg(20, 0),
            reps: reps(6),
        },
        SetMetrics::AssistedBodyweight {
            assistance: kg(15, 0),
            reps: reps(8),
        },
        SetMetrics::Duration {
            duration: secs(90),
            load: Some(kg(10, 0)),
        },
        SetMetrics::DistanceLoad {
            distance: Distance::from_millimetres(40_000).unwrap(),
            load: kg(32, 0),
            duration: Some(secs(45)),
        },
        SetMetrics::RepsOnly { reps: reps(20) },
        SetMetrics::TimeReps {
            reps: reps(15),
            duration: secs(60),
        },
    ]
}

const SET_TYPES: [SetType; 6] = [
    SetType::Warmup,
    SetType::Working,
    SetType::Drop,
    SetType::Failure,
    SetType::TopSet,
    SetType::Backoff,
];

fn rir(n: u8) -> Effort {
    Effort::Rir(Rir::new(n).unwrap())
}

/**
 * Every mode and set type, both effort scales, schemes, two templates, a
 * deload, an exercise twice in a session, an unfinished session, an import
 * and notes everywhere. Commands go through the engine; the notes, which
 * no command writes yet, are seeded straight into the store.
 */
fn seed<S: Store + Clone>(gym: &TestGym<S>) -> History {
    let scheme =
        ProgressionScheme::new(RepRange::new(reps(6), reps(8)).unwrap(), kg(2, 50)).unwrap();
    let lifts: Vec<(ExerciseId, SetMetrics)> = every_mode()
        .into_iter()
        .map(|metrics| {
            let with_scheme = matches!(metrics, SetMetrics::WeightReps { .. }).then_some(scheme);
            (
                gym.create_exercise("Lift", metrics.mode(), with_scheme),
                metrics,
            )
        })
        .collect();
    let template = |n: u128| TemplateId::from_uuid(Uuid::from_u128(0x7E << 64 | n));

    let mut every = SessionPlan::new().template(template(1));
    for &(exercise, metrics) in &lifts {
        let sets = SET_TYPES.iter().enumerate().map(|(i, &t)| {
            let effort = if i % 2 == 0 { rpe(17) } else { rir(2) };
            SetBuilder::new(metrics)
                .set_type(t)
                .effort(effort)
                .note("set note")
        });
        every = every.exercise(exercise, sets);
    }
    let bench = lifts.first().unwrap().0;
    let mut sessions = vec![
        gym.log_session(&every).session,
        gym.log_session(
            &SessionPlan::new()
                .template(template(1))
                .deload()
                .exercise(bench, vec![working(lb(135, 0), 8); 3]),
        )
        .session,
        gym.log_session(
            &SessionPlan::new()
                .template(template(2))
                .exercise(bench, vec![working(lb(225, 0), 5); 3])
                .exercise(bench, vec![working(lb(185, 0), 10); 2]),
        )
        .session,
        gym.log_session(
            &SessionPlan::new()
                .unfinished()
                .exercise(bench, [working(lb(230, 0), 5)]),
        )
        .session,
    ];

    let CommandOutcome::SessionStarted(imported) = gym
        .run(StartSession {
            started_at: Some(at(1_735_689_600_000)),
            template: None,
            title: Some(name("Imported from Strong")),
            source: Source::Import {
                format: ImportFormat::Strong,
                importer_version: 3,
            },
            repeat: None,
        })
        .unwrap()
    else {
        panic!("expected SessionStarted");
    };
    let entry = gym.add_exercise(imported, bench);
    gym.log_set(imported, entry, &working(lb(205, 50), 6));
    sessions.push(imported);

    sessions.push(seed_notes(gym, &lifts));
    History {
        exercises: lifts.into_iter().map(|(id, _)| id).collect(),
        sessions,
    }
}

/** A session with a title and notes on the session, an entry and a set. */
fn seed_notes<S: Store + Clone>(gym: &TestGym<S>, lifts: &[(ExerciseId, SetMetrics)]) -> SessionId {
    let fixed = |n: u128| Uuid::from_u128(0xF1 << 64 | n);
    let (exercise, metrics) = *lifts.last().unwrap();
    let mode: TrackingMode = metrics.mode();
    let mut session = Session::start(
        SessionId::from_uuid(fixed(1)),
        at(1_767_000_000_000),
        Source::Manual,
    );
    session.set_title(Some(name("Notes everywhere")));
    session.set_note(Some(Note::new("felt strong\nslept well").unwrap()));
    let carrier = gymos_testkit::exercise(exercise, "Lift", mode);
    let mut entry = SessionExercise::new(SessionExerciseId::from_uuid(fixed(2)), &carrier);
    entry.set_note(Some(Note::new("cue:\tbrace").unwrap()));
    entry
        .push_set(LoggedSet {
            id: SetId::from_uuid(fixed(3)),
            set_type: SetType::TopSet,
            metrics,
            effort: Some(rir(0)),
            note: Some(Note::new("ünïcödé").unwrap()),
        })
        .unwrap();
    session.add_exercise(entry).unwrap();
    session.finish(at(1_767_000_600_000)).unwrap();
    gym.store()
        .write(|tx| Ok(tx.save_session(&session)?))
        .unwrap();
    session.id()
}

/* ---- what v2 added ------------------------------------------------------ */

/**
 * The v1 history, then one of every correction, so v2's `applied_commands`
 * holds every outcome kind and its tables hold tombstones.
 */
fn seed_v2<S: Store + Clone>(gym: &TestGym<S>) -> History {
    let history = seed(gym);
    let bench = *history.exercises.first().unwrap();
    let logged = gym.log_session(
        &SessionPlan::new()
            .exercise(bench, vec![working(kg(100, 0), 5); 3])
            .exercise(bench, [working(kg(80, 0), 8)]),
    );
    let deleted = gym.log_session(&SessionPlan::new().exercise(bench, [working(kg(1, 0), 1)]));
    let [entry, extra] = logged.entries.as_slice() else {
        panic!("expected two entries");
    };
    let stored = gym.os().session(logged.session).unwrap();
    let [first, second, _] = stored.entry(*entry).unwrap().sets() else {
        panic!("expected three sets");
    };
    let corrected = working(lb(225, 0), 6).effort(rpe(17)).note("corrected");
    let corrections: [CommandKind; 5] = [
        corrected.edit(logged.session, *entry, first.id).into(),
        DeleteSet {
            session: logged.session,
            entry: *entry,
            set: second.id,
        }
        .into(),
        RemoveExercise {
            session: logged.session,
            entry: *extra,
        }
        .into(),
        DeleteSession {
            session: deleted.session,
        }
        .into(),
        UpdateExercise {
            exercise: bench,
            name: name("Paused Bench Press"),
            scheme: None,
        }
        .into(),
    ];
    for correction in corrections {
        gym.run(correction).unwrap();
    }
    let mut sessions = history.sessions;
    sessions.push(logged.session);
    History {
        sessions,
        ..history
    }
}

/* ---- what v3 added ------------------------------------------------------ */

/** The v2 history, then runs: logged, corrected and deleted. */
fn seed_v3<S: Store + Clone>(gym: &TestGym<S>) -> History {
    let history = seed_v2(gym);
    let secs = |s| ElapsedTime::new(s).unwrap();
    let details = ActivityDetails {
        title: Some(name("Sunday long run")),
        environment: Some(Environment::Outdoor),
        linked_session: None,
        moving: Some(secs(5_880)),
        distance: Distance::from_hundredths(1_310, DistanceUnit::Miles).ok(),
        elevation_gain: ElevationGain::from_metres(184).ok(),
        average_heart_rate: HeartRate::from_bpm(151).ok(),
        max_heart_rate: HeartRate::from_bpm(178).ok(),
        energy: Energy::from_kcal(1_400).ok(),
        effort: PerceivedEffort::new(7).ok(),
        note: Note::new("negative split").ok(),
    };
    let log = |kind, details: &ActivityDetails| {
        let outcome = gym.run(LogActivity {
            kind,
            started_at: None,
            elapsed: secs(6_000),
            details: details.clone(),
            source: Source::Manual,
        });
        let Ok(CommandOutcome::ActivityLogged(id)) = outcome else {
            panic!("expected ActivityLogged, got {outcome:?}");
        };
        id
    };
    log(ActivityKind::Run, &details);
    let edited = log(ActivityKind::Run, &details);
    let deleted = log(ActivityKind::Run, &details);
    let summary = ActivityDetails {
        linked_session: history.sessions.first().copied(),
        ..ActivityDetails::default()
    };
    log(ActivityKind::StrengthTraining, &summary);
    gym.run(EditActivity {
        activity: edited,
        started_at: at(1_767_000_000_000),
        elapsed: secs(60),
        details: ActivityDetails::default(),
    })
    .unwrap();
    gym.run(DeleteActivity { activity: deleted }).unwrap();
    history
}

/* ---- the fixtures ------------------------------------------------------- */

/**
 * Writes the fixture for `version`, which must be the latest schema. Does
 * nothing unless `GYMOS_WRITE_V<version>_FIXTURE` is set, so
 * `cargo test -- --include-ignored` can't trip over it:
 * `GYMOS_WRITE_V3_FIXTURE=1 cargo test -p gymos-store --test upgrade -- --ignored`.
 */
fn generate(version: i64, seed: impl FnOnce(&TestGym<Shared>) -> History) {
    if std::env::var_os(format!("GYMOS_WRITE_V{version}_FIXTURE")).is_none() {
        return;
    }
    let path = fixture(version);
    assert!(
        !path.exists(),
        "the fixture exists; delete it first only if v{version} is not released yet"
    );
    let store = SqliteStore::open(&StoreConfig::new(&path, "unused")).unwrap();
    seed(&TestGym::with_store(Shared(Arc::new(store))));
    assert_eq!(
        user_version(&path),
        version,
        "only the latest can be written"
    );
    /* Fold the WAL into the main file so the fixture is one file. */
    rusqlite::Connection::open(&path)
        .unwrap()
        .pragma_update(None, "journal_mode", "DELETE")
        .unwrap();
}

#[test]
#[ignore = "writes tests/fixtures/schema_v1.sqlite; only possible while v1 was the latest"]
fn generate_schema_v1_fixture() {
    generate(1, seed);
}

#[test]
#[ignore = "writes tests/fixtures/schema_v2.sqlite; only possible while v2 was the latest"]
fn generate_schema_v2_fixture() {
    generate(2, seed_v2);
}

#[test]
#[ignore = "writes tests/fixtures/schema_v3.sqlite; run only to create the fixture before v3 is released"]
fn generate_schema_v3_fixture() {
    generate(3, seed_v3);
}

#[test]
fn each_fixture_is_its_own_schema_version() {
    for version in 1..=LATEST {
        assert_eq!(user_version(&fixture(version)), version);
    }
}

/** A copy of a fixture to work on: the committed file is never modified. */
fn copy_of(version: i64) -> TempDb {
    let db = TempDb::new();
    std::fs::copy(fixture(version), &db.path).unwrap();
    db
}

/** `db`, once opened by this build, holds exactly what `seed` writes today. */
fn assert_reads_back(db: &TempDb, seed: impl FnOnce(&TestGym<Shared>) -> History) {
    let upgraded = TestGym::with_store(Shared(Arc::new(db.open())));
    let expected = memory_gym();
    let history = seed(&expected);

    for &exercise in &history.exercises {
        let read = |gym: &TestGym<Shared>| {
            gym.store()
                .read(|tx| Ok((tx.exercise(exercise)?, tx.sessions_containing(exercise)?)))
                .unwrap()
        };
        let (stored, containing) = read(&upgraded);
        assert!(stored.is_some(), "{exercise}");
        assert_eq!((stored, containing), read(&expected), "{exercise}");
    }
    for &session in &history.sessions {
        let read = |gym: &TestGym<Shared>| gym.store().read(|tx| Ok(tx.session(session)?)).unwrap();
        assert!(read(&upgraded).is_some(), "{session}");
        assert_eq!(read(&upgraded), read(&expected), "{session}");
        assert_eq!(
            upgraded.os().session_verdicts(session),
            expected.os().session_verdicts(session),
            "{session}"
        );
    }
    let page = |gym: &TestGym<Shared>| gym.os().sessions_before(None, u16::MAX).unwrap();
    assert_eq!(page(&upgraded), page(&expected));
    for kind in [ActivityKind::Run, ActivityKind::StrengthTraining] {
        let logged = |gym: &TestGym<Shared>| gym.os().activities_before(kind, None, 100).unwrap();
        assert_eq!(logged(&upgraded), logged(&expected), "{kind:?}");
    }
    /* Every applied command replays to the same outcome. */
    let applied = support::count(&db.raw(), "applied_commands");
    assert!(applied > 40, "the history ran its commands: {applied}");
    for n in 1..=u128::try_from(applied).unwrap() + 1 {
        let id = CommandId::from_uuid(Uuid::from_u128(0xC << 124 | n));
        let outcome =
            |gym: &TestGym<Shared>| gym.store().write(|tx| Ok(tx.begin_command(id)?)).unwrap();
        assert_eq!(outcome(&upgraded), outcome(&expected), "command {n}");
    }
}

#[test]
fn the_v1_fixture_migrates_and_reads_back_what_v1_wrote() {
    let db = copy_of(1);
    assert_reads_back(&db, seed);
    assert_eq!(user_version(&db.path), LATEST);
    assert_eq!(
        user_version(&db.config("test").backup_path()),
        1,
        "the backup is the database as v1 left it"
    );
}

#[test]
fn the_v2_fixture_reads_back_what_v2_wrote() {
    assert_reads_back(&copy_of(2), seed_v2);
}

#[test]
fn the_v3_fixture_reads_back_what_v3_wrote() {
    assert_reads_back(&copy_of(3), seed_v3);
}

#[test]
fn a_migration_that_fails_part_way_leaves_v1_intact_and_usable() {
    let db = copy_of(1);
    /* A row v1's own CHECK would refuse: v2 creates its new table, then
     * fails copying this row into it. */
    let raw = db.raw();
    raw.pragma_update(None, "ignore_check_constraints", true)
        .unwrap();
    raw.execute(
        "INSERT INTO applied_commands (id, outcome_kind) VALUES (x'00', 'deload_set')",
        [],
    )
    .unwrap();
    let before = support::count(&raw, "applied_commands");
    drop(raw);

    assert!(matches!(
        SqliteStore::open(&db.config("first")).unwrap_err(),
        OpenError::Migration(_)
    ));
    assert_eq!(user_version(&db.path), 1);
    assert_eq!(user_version(&db.config("first").backup_path()), 1);
    let raw = db.raw();
    assert_eq!(support::count(&raw, "applied_commands"), before);
    let leftovers: i64 = raw
        .query_row(
            "SELECT count(*) FROM sqlite_schema WHERE name LIKE 'applied_commands_v2%'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(leftovers, 0, "the half-built table was rolled back");

    /* Once the bad row is gone, the same file migrates and has everything. */
    raw.execute("DELETE FROM applied_commands WHERE id = x'00'", [])
        .unwrap();
    drop(raw);
    assert_reads_back(&db, seed);
    assert_eq!(user_version(&db.path), LATEST);
}
