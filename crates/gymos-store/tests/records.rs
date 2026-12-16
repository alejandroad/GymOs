/*!
 * Records over a real database (PROMPT-8 §6 "Properties"): after any mix of
 * logging, editing, deleting, importing and running, the board and the
 * medals are what a replay from zero of the live data gives, and they
 * survive a trip through an archive file, which holds no records.
 */

#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "test setup; a panic is a failed test"
)]

#[path = "support/sqlite.rs"]
mod support;

use std::sync::atomic::{AtomicU64, Ordering};

use gymos_archive::Archive;
use gymos_domain::{
    ActivityDetails, ActivityKind, AttemptSource, Distance, DistanceUnit, ElapsedTime, Environment,
    ExerciseId, LiftSession, LiftSet, RecordKind, Reps, Session, SessionExercise,
    SessionExerciseId, SessionId, SetId, SetMetrics, SetType, Source, StandardDistance, Subject,
    Timestamp, TrackingMode, UtcOffset, Uuid, honours, lift_categories, overall_categories,
    run_categories,
};
use gymos_engine::{
    CommandOutcome, DeleteSession, FinishSession, ImportArchive, LogActivity, RecordSummary,
    Snapshot, StartSession,
};
use gymos_testkit::{SetBuilder, TestGym, at, kg, lb, working};
use proptest::prelude::*;
use support::{Shared, memory_gym};

/* ---- one random history ------------------------------------------------- */

#[derive(Debug, Clone)]
enum Step {
    /** A workout of one exercise: `(hundredths, reps, in pounds, warm-up)` sets. */
    Log {
        exercise: usize,
        sets: Vec<(u32, u16, bool, bool)>,
        finished: bool,
        days_back: Option<u8>,
    },
    /** Changes the first set of the n-th live session. */
    Edit {
        nth: usize,
        hundredths: u32,
        reps: u16,
    },
    /** Deletes the n-th live session. */
    Delete { nth: usize },
    /** Imports a finished workout dated `days_back` days ago. */
    Import {
        exercise: usize,
        hundredths: u32,
        reps: u16,
        days_back: u8,
    },
    /** A run. */
    Run {
        hundredths_km: u32,
        seconds: u32,
        indoor: bool,
    },
}

fn step() -> impl Strategy<Value = Step> {
    let set = (
        40..=80_u32,
        1..=15_u16,
        any::<bool>(),
        prop::bool::weighted(0.15),
    )
        .prop_map(|(h, r, lb, warm)| (h * 250, r, lb, warm));
    prop_oneof![
        4 => (0..2_usize, prop::collection::vec(set, 1..4), prop::bool::weighted(0.85), prop::option::of(0..30_u8))
            .prop_map(|(exercise, sets, finished, days_back)| Step::Log { exercise, sets, finished, days_back }),
        1 => (0..6_usize, 40..=80_u32, 1..=12_u16)
            .prop_map(|(nth, h, reps)| Step::Edit { nth, hundredths: h * 250, reps }),
        1 => (0..6_usize).prop_map(|nth| Step::Delete { nth }),
        1 => (0..2_usize, 40..=80_u32, 1..=12_u16, 1..60_u8)
            .prop_map(|(exercise, h, reps, days_back)| Step::Import { exercise, hundredths: h * 250, reps, days_back }),
        1 => (450..=520_u32, 1_200..=1_800_u32, prop::bool::weighted(0.2))
            .prop_map(|(hundredths_km, seconds, indoor)| Step::Run { hundredths_km, seconds, indoor }),
    ]
}

/** An ID no gym's sequence generates. */
fn fresh_id() -> Uuid {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    Uuid::from_u128(0xF0F0 << 112 | u128::from(NEXT.fetch_add(1, Ordering::Relaxed)))
}

fn days_ago(days: u8) -> Timestamp {
    let start = TestGym::START;
    Timestamp::new(
        start.unix_millis() - i64::from(days) * 86_400_000,
        UtcOffset::UTC,
    )
}

fn load_of(hundredths: u32, pounds: bool) -> gymos_domain::Load {
    if pounds {
        lb(hundredths / 100, hundredths % 100)
    } else {
        kg(hundredths / 100, hundredths % 100)
    }
}

fn live_sessions(gym: &TestGym<Shared>) -> Vec<SessionId> {
    let mut ids: Vec<SessionId> = gym
        .os()
        .export_snapshot()
        .unwrap()
        .sessions
        .iter()
        .map(Session::id)
        .collect();
    ids.sort();
    ids
}

fn lift_at(lifts: &[ExerciseId], index: usize) -> ExerciseId {
    lifts.get(index).copied().unwrap()
}

fn log_workout(
    gym: &TestGym<Shared>,
    lift: ExerciseId,
    sets: &[(u32, u16, bool, bool)],
    finished: bool,
    days_back: Option<u8>,
) {
    let CommandOutcome::SessionStarted(session) = gym
        .run(StartSession {
            started_at: days_back.map(days_ago),
            template: None,
            title: None,
            source: Source::Manual,
            repeat: None,
        })
        .unwrap()
    else {
        panic!("a session starts");
    };
    let entry = gym.add_exercise(session, lift);
    for &(h, reps, pounds, warm) in sets {
        let mut set = working(load_of(h, pounds), reps);
        if warm {
            set = set.set_type(SetType::Warmup);
        }
        gym.log_set(session, entry, &set);
    }
    if finished {
        let ended = days_back
            .map(|d| Timestamp::new(days_ago(d).unix_millis() + 3_600_000, UtcOffset::UTC));
        gym.run(FinishSession {
            session,
            ended_at: ended,
            remove_empty: false,
        })
        .unwrap();
    }
}

/** Imports one finished workout built outside the gym, so its IDs are new. */
fn import_workout(
    gym: &TestGym<Shared>,
    lift: ExerciseId,
    hundredths: u32,
    reps: u16,
    days_back: u8,
) {
    let mut snapshot = gym.os().export_snapshot().unwrap();
    let target = snapshot
        .exercises
        .iter()
        .find(|e| e.id == lift)
        .unwrap()
        .clone();
    let started = days_ago(days_back);
    let mut session = Session::start(SessionId::from_uuid(fresh_id()), started, Source::Manual);
    let mut entry = SessionExercise::new(SessionExerciseId::from_uuid(fresh_id()), &target);
    entry
        .push_set(
            SetBuilder::new(SetMetrics::WeightReps {
                load: load_of(hundredths, false),
                reps: Reps::new(reps).unwrap(),
            })
            .build(SetId::from_uuid(fresh_id())),
        )
        .unwrap();
    session.add_exercise(entry).unwrap();
    session
        .finish(Timestamp::new(
            started.unix_millis() + 3_600_000,
            UtcOffset::UTC,
        ))
        .unwrap();
    snapshot.sessions.push(session);
    let expected = gym.os().preview_import(&snapshot).unwrap();
    gym.run(ImportArchive { snapshot, expected }).unwrap();
}

fn apply(gym: &TestGym<Shared>, lifts: &[ExerciseId], step: &Step) {
    match step {
        Step::Log {
            exercise,
            sets,
            finished,
            days_back,
        } => log_workout(gym, lift_at(lifts, *exercise), sets, *finished, *days_back),
        Step::Edit {
            nth,
            hundredths,
            reps,
        } => {
            let ids = live_sessions(gym);
            let Some(&id) = ids.get(nth % ids.len().max(1)) else {
                return;
            };
            let session = gym.os().session(id).unwrap();
            let Some(entry) = session.exercises().first() else {
                return;
            };
            let Some(set) = entry.sets().first() else {
                return;
            };
            gym.run(working(load_of(*hundredths, false), *reps).edit(id, entry.id(), set.id))
                .unwrap();
        }
        Step::Delete { nth } => {
            let ids = live_sessions(gym);
            if let Some(&session) = ids.get(nth % ids.len().max(1)) {
                gym.run(DeleteSession { session }).unwrap();
            }
        }
        Step::Import {
            exercise,
            hundredths,
            reps,
            days_back,
        } => import_workout(
            gym,
            lift_at(lifts, *exercise),
            *hundredths,
            *reps,
            *days_back,
        ),
        Step::Run {
            hundredths_km,
            seconds,
            indoor,
        } => {
            gym.run(LogActivity {
                kind: ActivityKind::Run,
                started_at: None,
                elapsed: ElapsedTime::new(*seconds).unwrap(),
                details: ActivityDetails {
                    distance: Distance::from_hundredths(*hundredths_km, DistanceUnit::Kilometres)
                        .ok(),
                    environment: indoor.then_some(Environment::Indoor),
                    ..ActivityDetails::default()
                },
                source: Source::Manual,
            })
            .unwrap();
        }
    }
}

/* ---- what a replay from zero gives -------------------------------------- */

/** The board's standings, then each session's medals. */
type View = (
    Vec<Standing>,
    Vec<(SessionId, Vec<(RecordKind, Option<gymos_domain::Medal>)>)>,
);

/** A record as compared here: everything but whether it is settled yet. */
type Standing = (
    Subject,
    RecordKind,
    AttemptSource,
    String,
    Option<gymos_domain::Medal>,
    usize,
    Vec<AttemptSource>,
);

fn standing(record: &RecordSummary) -> Standing {
    (
        record.subject,
        record.kind,
        record.best.attempt.source,
        format!("{:?}", record.best.attempt.value),
        record.best_medal,
        record.attempts,
        record.climb.iter().map(|a| a.attempt.source).collect(),
    )
}

/** The live data, ranked by the domain directly from the snapshot. */
fn replay(snapshot: &Snapshot, now: Timestamp) -> View {
    let sessions: Vec<LiftSession> = snapshot
        .sessions
        .iter()
        .filter(|s| s.ended_at().is_some())
        .map(|s| LiftSession {
            id: s.id(),
            started_at: s.started_at(),
            finished: true,
            sets: s
                .exercises()
                .iter()
                .flat_map(|entry| {
                    entry
                        .sets()
                        .iter()
                        .filter_map(move |set| match set.metrics {
                            SetMetrics::WeightReps { load, reps } => Some(LiftSet {
                                exercise: entry.exercise(),
                                set: set.id,
                                set_type: set.set_type,
                                load,
                                reps,
                            }),
                            SetMetrics::BodyweightReps { .. }
                            | SetMetrics::WeightedBodyweight { .. }
                            | SetMetrics::AssistedBodyweight { .. }
                            | SetMetrics::Duration { .. }
                            | SetMetrics::DistanceLoad { .. }
                            | SetMetrics::RepsOnly { .. }
                            | SetMetrics::TimeReps { .. } => None,
                        })
                })
                .collect(),
        })
        .collect();
    let mut categories = lift_categories(&sessions);
    categories.extend(run_categories(&snapshot.activities, now));
    categories.extend(overall_categories(&sessions, &snapshot.activities, now));
    let standings = categories
        .iter()
        .map(|c| {
            let best = c.best().unwrap();
            let attempt = *c.efforts().get(best).unwrap();
            (
                c.subject(),
                c.kind(),
                attempt.source,
                format!("{:?}", attempt.value),
                c.placing(best).unwrap().medal(),
                c.efforts().len(),
                c.climb()
                    .map(|i| c.efforts().get(i).unwrap().source)
                    .collect(),
            )
        })
        .collect();
    let mut ids: Vec<SessionId> = sessions.iter().map(|s| s.id).collect();
    ids.sort();
    let medals = ids
        .iter()
        .map(|&id| {
            (
                id,
                honours(&categories, |s| s.session() == Some(id))
                    .iter()
                    .map(|h| (h.kind, h.medal))
                    .collect(),
            )
        })
        .collect();
    (standings, medals)
}

fn engine_view(gym: &TestGym<Shared>, ids: &[SessionId]) -> View {
    let board = gym.os().records_board().unwrap();
    let medals = gym
        .os()
        .medals_of_sessions(ids)
        .unwrap()
        .into_iter()
        .map(|(id, medals)| (id, medals.iter().map(|m| (m.kind, m.medal)).collect()))
        .collect();
    (board.records.iter().map(standing).collect(), medals)
}

fn build(steps: &[Step]) -> TestGym<Shared> {
    let gym = memory_gym();
    let lifts = [
        gym.create_exercise("Bench Press", TrackingMode::WeightReps, None),
        gym.create_exercise("Squat", TrackingMode::WeightReps, None),
    ];
    for step in steps {
        apply(&gym, &lifts, step);
    }
    gym
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    /** The board always matches a replay from zero of the live data. */
    #[test]
    fn the_board_matches_a_replay_from_zero(steps in prop::collection::vec(step(), 0..14)) {
        let gym = build(&steps);
        let snapshot = gym.os().export_snapshot().unwrap();
        let finished: Vec<SessionId> = {
            let mut ids: Vec<SessionId> = snapshot.sessions.iter().filter(|s| s.ended_at().is_some()).map(Session::id).collect();
            ids.sort();
            ids
        };
        let (records, medals) = engine_view(&gym, &finished);
        /* The clock moved on during the reads; only "settled" depends on it, and it isn't compared. */
        let (expected_records, expected_medals) = replay(&snapshot, at(0));
        prop_assert_eq!(records, expected_records);
        prop_assert_eq!(medals, expected_medals);
    }

    /** Export, then import into an empty database: the same board and medals. */
    #[test]
    fn records_survive_a_trip_through_a_file(steps in prop::collection::vec(step(), 0..10)) {
        let gym = build(&steps);
        let Snapshot { exercises, sessions, activities } = gym.os().export_snapshot().unwrap();
        let file = gymos_archive::encode(&Archive { exported_at: at(0), exercises, sessions, activities }).unwrap();
        let text = String::from_utf8(file.clone()).unwrap();
        prop_assert!(!text.contains("medal") && !text.contains("record"), "the archive holds no records");
        let archive = gymos_archive::decode(&file).unwrap();
        let snapshot = Snapshot { exercises: archive.exercises, sessions: archive.sessions, activities: archive.activities };
        let fresh = memory_gym();
        let expected = fresh.os().preview_import(&snapshot).unwrap();
        fresh.run(ImportArchive { snapshot, expected }).unwrap();
        let ids = live_sessions(&gym);
        prop_assert_eq!(engine_view(&fresh, &ids), engine_view(&gym, &ids));
    }
}

/**
 * Found by the properties: asked about two sessions at once, the engine
 * collapsed their rep-max mentions into one, so the later session lost its
 * own. Rep maxes collapse within a session, never across two.
 */
#[test]
fn each_session_keeps_its_own_rep_max_mention() {
    let set = |hundredths| (hundredths, 2, false, false);
    let gym = build(&[
        Step::Log {
            exercise: 0,
            sets: vec![set(10_000)],
            finished: true,
            days_back: Some(14),
        },
        Step::Log {
            exercise: 0,
            sets: vec![set(10_250)],
            finished: true,
            days_back: None,
        },
        Step::Log {
            exercise: 0,
            sets: vec![set(10_250)],
            finished: true,
            days_back: None,
        },
    ]);
    let ids = live_sessions(&gym);
    let (_, medals) = engine_view(&gym, &ids);
    let snapshot = gym.os().export_snapshot().unwrap();
    assert_eq!(medals, replay(&snapshot, at(0)).1);
    let last = medals.last().unwrap();
    assert!(
        last.1
            .contains(&(RecordKind::RepMax(Reps::new(2).unwrap()), None))
    );
}

/** A road 5K on the board, end to end over SQLite. */
#[test]
fn a_road_5k_reaches_the_board() {
    let gym = build(&[
        Step::Run {
            hundredths_km: 500,
            seconds: 1_500,
            indoor: false,
        },
        Step::Run {
            hundredths_km: 500,
            seconds: 1_450,
            indoor: false,
        },
    ]);
    let board = gym.os().records_board().unwrap();
    assert!(
        board
            .records
            .iter()
            .any(|r| r.kind == RecordKind::FastestDistance(StandardDistance::FiveK))
    );
}
