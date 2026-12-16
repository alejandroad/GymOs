/*!
 * The time budget of R-2 (PROMPT-8): records are computed on read, so the
 * reads must stay fast on ten years of training. Not a CI gate, because
 * shared runners are too noisy. Run it on your own machine, in release:
 *
 * ```text
 * cargo test --release -p gymos-store --test records_budget -- --ignored --nocapture
 * ```
 *
 * It seeds an on-disk database through one import (2,000 sessions, 40,000
 * sets and 3,000 runs over ten years), then times each read 50 times and
 * checks the 95th percentile: the whole board at most 100 ms, and the medals
 * of one open card at most 20 ms.
 */

#![expect(clippy::unwrap_used, reason = "test setup; a panic is a failed test")]
#![expect(
    clippy::disallowed_methods,
    reason = "a timing measurement reads the real clock, not the Clock port"
)]

#[path = "support/sqlite.rs"]
mod support;

use std::time::{Duration, Instant};

use gymos_domain::{
    Activity, ActivityDetails, ActivityId, ActivityKind, Distance, DistanceUnit, ElapsedTime,
    Environment, ExerciseId, RecordKind, Reps, Session, SessionExercise, SessionExerciseId,
    SessionId, SetId, SetMetrics, SetType, Source, Subject, Timestamp, TrackingMode, UtcOffset,
    Uuid,
};
use gymos_engine::{CommandOutcome, ImportArchive, StartSession};
use gymos_testkit::{SetBuilder, TestGym, kg, lb, working};
use support::{Shared, TempDb, file_gym};

const SESSIONS: u32 = 2_000;
const EXERCISES_PER_SESSION: u32 = 4;
const SETS_PER_EXERCISE: u32 = 5;
const RUNS: u32 = 3_000;
const DAYS: i64 = 3_652;
const SAMPLES: usize = 50;

/** A small deterministic generator, so every run seeds the same history. */
struct Lcg(u64);

impl Lcg {
    fn next(&mut self, below: u32) -> u32 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        u32::try_from((self.0 >> 33) % u64::from(below)).unwrap()
    }
}

fn id(kind: u128, n: u32) -> Uuid {
    Uuid::from_u128(kind << 96 | u128::from(n))
}

fn day(start: Timestamp, days_back: i64, hour: i64) -> Timestamp {
    Timestamp::new(
        start.unix_millis() - days_back * 86_400_000 + hour * 3_600_000,
        UtcOffset::UTC,
    )
}

/** Ten years of training, imported in one transaction. */
fn seed(gym: &TestGym<Shared>, lifts: &[ExerciseId]) {
    let mut random = Lcg(8);
    let mut snapshot = gym.os().export_snapshot().unwrap();
    let catalogue = snapshot.exercises.clone();
    let mut set_n = 0;
    for n in 0..SESSIONS {
        let days_back = DAYS - i64::from(n) * DAYS / i64::from(SESSIONS);
        let started = day(TestGym::START, days_back, -6);
        let mut session = Session::start(SessionId::from_uuid(id(1, n)), started, Source::Manual);
        /* Ten years of slow progress, with noise, and one workout in ten in pounds. */
        let progress = n * 60 / SESSIONS;
        let pounds = random.next(10) == 0;
        for slot in 0..EXERCISES_PER_SESSION {
            let lift = lifts
                .get(usize::try_from((n + slot) % 8).unwrap())
                .copied()
                .unwrap();
            let exercise = catalogue.iter().find(|e| e.id == lift).unwrap();
            let mut entry = SessionExercise::new(
                SessionExerciseId::from_uuid(id(2, n * EXERCISES_PER_SESSION + slot)),
                exercise,
            );
            for k in 0..SETS_PER_EXERCISE {
                let whole = 40 + progress + random.next(20) + slot * 10;
                let load = if pounds {
                    lb(whole * 22 / 10, 0)
                } else {
                    kg(whole, 25 * random.next(4))
                };
                let set_type = if k == 0 {
                    SetType::Warmup
                } else {
                    SetType::Working
                };
                entry
                    .push_set(
                        SetBuilder::new(SetMetrics::WeightReps {
                            load,
                            reps: Reps::new(u16::try_from(3 + random.next(10)).unwrap()).unwrap(),
                        })
                        .set_type(set_type)
                        .build(SetId::from_uuid(id(3, set_n))),
                    )
                    .unwrap();
                set_n += 1;
            }
            session.add_exercise(entry).unwrap();
        }
        session.finish(day(TestGym::START, days_back, -5)).unwrap();
        snapshot.sessions.push(session);
    }
    for n in 0..RUNS {
        let days_back = DAYS - i64::from(n) * DAYS / i64::from(RUNS);
        let hundredths = 300 + random.next(1_800);
        let seconds = hundredths * (2 + random.next(2)) + random.next(120);
        snapshot.activities.push(
            Activity::new(
                ActivityId::from_uuid(id(4, n)),
                ActivityKind::Run,
                day(TestGym::START, days_back, -12),
                ElapsedTime::new(seconds).unwrap(),
                ActivityDetails {
                    distance: Distance::from_hundredths(hundredths, DistanceUnit::Kilometres).ok(),
                    environment: (random.next(5) == 0).then_some(Environment::Indoor),
                    ..ActivityDetails::default()
                },
                Source::Manual,
            )
            .unwrap(),
        );
    }
    let expected = gym.os().preview_import(&snapshot).unwrap();
    gym.run(ImportArchive { snapshot, expected }).unwrap();
}

/** The 95th percentile of `SAMPLES` timed calls, after one warm-up call. */
fn p95(mut read: impl FnMut()) -> Duration {
    read();
    let mut times: Vec<Duration> = (0..SAMPLES)
        .map(|_| {
            let started = Instant::now();
            read();
            started.elapsed()
        })
        .collect();
    times.sort();
    times.get(SAMPLES * 95 / 100 - 1).copied().unwrap()
}

#[test]
#[ignore = "R-2 time budget: run in release on your own machine, see the header"]
fn records_fit_the_budget_on_ten_years_of_training() {
    let release = !cfg!(debug_assertions);
    assert!(release, "measure a release build: add --release");
    let db = TempDb::new();
    let gym = file_gym(&db);
    let names = [
        "Bench Press",
        "Squat",
        "Deadlift",
        "Overhead Press",
        "Barbell Row",
        "Incline Press",
        "Front Squat",
        "Romanian Deadlift",
    ];
    let lifts: Vec<ExerciseId> = names
        .iter()
        .map(|name| gym.create_exercise(name, TrackingMode::WeightReps, None))
        .collect();
    let seeding = Instant::now();
    seed(&gym, &lifts);
    let seeded = seeding.elapsed();

    /* An open workout, with one set logged on the most trained lift. */
    let bench = lifts.first().copied().unwrap();
    let CommandOutcome::SessionStarted(open) = gym
        .run(StartSession {
            started_at: None,
            template: None,
            title: None,
            source: Source::Manual,
            repeat: None,
        })
        .unwrap()
    else {
        panic!("a session starts");
    };
    let entry = gym.add_exercise(open, bench);
    gym.log_set(open, entry, &working(kg(120, 0), 5));
    let last = SessionId::from_uuid(id(1, SESSIONS - 1));

    let board = gym.os().records_board().unwrap();
    let os = gym.os();
    let board_time = p95(|| {
        os.records_board().unwrap();
    });
    let card_time = p95(|| {
        os.entry_guide(open, entry).unwrap();
    });
    let finish_time = p95(|| {
        os.medals_of_sessions(&[last]).unwrap();
    });
    let page_time = p95(|| {
        os.record_page(
            Subject::Exercise(bench),
            RecordKind::EstimatedOneRepMax,
            0,
            10,
        )
        .unwrap();
    });

    eprintln!(
        "\nR-2 budget on {SESSIONS} sessions, {} sets, {RUNS} runs (seeded in {seeded:.1?}); {} records on the board",
        SESSIONS * EXERCISES_PER_SESSION * SETS_PER_EXERCISE,
        board.records.len(),
    );
    eprintln!("  read                        p95       budget");
    eprintln!("  whole board            {board_time:>9.2?}     100 ms");
    eprintln!("  one open card's medals {card_time:>9.2?}      20 ms");
    eprintln!("  one finished session   {finish_time:>9.2?}   (no budget)");
    eprintln!("  one top-10 page        {page_time:>9.2?}   (no budget)\n");

    assert!(
        board_time <= Duration::from_millis(100),
        "the board misses its budget"
    );
    assert!(
        card_time <= Duration::from_millis(20),
        "one card misses its budget"
    );
}
