/*!
 * The golden file, written by hand from docs/archive/README.md, against the
 * same values written by hand here. Neither is made from the other, so this
 * is what shows that the code and the spec agree.
 *
 * The timestamps' milliseconds were computed with Python's `datetime`.
 */

#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "test helpers: an unexpected error is a failed test"
)]

use gymos_archive::{Archive, decode, encode};
use gymos_domain::progression::{ProgressionScheme, RepRange};
use gymos_domain::{
    Activity, ActivityDetails, ActivityId, ActivityKind, Distance, DurationSecs, Effort,
    ElapsedTime, ElevationGain, Energy, Environment, Exercise, ExerciseId, HeartRate, ImportFormat,
    LoggedSet, Note, PerceivedEffort, Rir, Session, SessionExercise, SessionExerciseId, SessionId,
    SetId, SetMetrics, SetType, Source, TemplateId, Timestamp, TrackingMode, UtcOffset, Uuid,
};
use gymos_testkit::{SetBuilder, kg, lb, name, reps, rpe, working};

const GOLDEN: &str = include_str!("fixtures/archive_v1.json");

/** `019b0000-0000-7000-8000-` followed by `tail` in hexadecimal. */
fn id(tail: u128) -> Uuid {
    Uuid::from_u128(0x019b_0000_0000_7000_8000_0000_0000_0000 | tail)
}

fn at(unix_millis: i64, offset_minutes: i16) -> Timestamp {
    Timestamp::new(
        unix_millis,
        UtcOffset::from_minutes(offset_minutes).unwrap(),
    )
}

fn note(text: &str) -> Note {
    Note::new(text).unwrap()
}

fn exercise(
    tail: u128,
    label: &str,
    mode: TrackingMode,
    scheme: Option<ProgressionScheme>,
) -> Exercise {
    Exercise {
        id: ExerciseId::from_uuid(id(tail)),
        name: name(label),
        mode,
        scheme,
    }
}

fn exercises() -> Vec<Exercise> {
    let scheme = |min, max, increment| {
        let range = RepRange::new(reps(min), reps(max)).unwrap();
        Some(ProgressionScheme::new(range, increment).unwrap())
    };
    vec![
        exercise(
            0xe1,
            "Bench Press",
            TrackingMode::WeightReps,
            scheme(6, 8, kg(2, 50)),
        ),
        exercise(0xe2, "Push-up", TrackingMode::BodyweightReps, None),
        exercise(
            0xe3,
            "Weighted Pull-up",
            TrackingMode::WeightedBodyweight,
            scheme(5, 5, lb(5, 0)),
        ),
        exercise(0xe4, "Assisted Dip", TrackingMode::AssistedBodyweight, None),
        exercise(0xe5, "Plank", TrackingMode::Duration, None),
        exercise(0xe6, "Farmer's Carry", TrackingMode::DistanceLoad, None),
        exercise(0xe7, "Burpees", TrackingMode::RepsOnly, None),
        exercise(
            0xe8,
            "Balanceo con pesa rusa 深",
            TrackingMode::TimeReps,
            None,
        ),
    ]
}

/** An entry whose sets have the IDs `first_set`, `first_set + 1` and so on. */
fn entry(
    tail: u128,
    exercise: &Exercise,
    first_set: u128,
    sets: impl IntoIterator<Item = SetBuilder>,
) -> SessionExercise {
    let mut entry = SessionExercise::new(SessionExerciseId::from_uuid(id(tail)), exercise);
    for (set, tail) in sets.into_iter().zip(first_set..) {
        let set: LoggedSet = set.build(SetId::from_uuid(id(tail)));
        entry.push_set(set).unwrap();
    }
    entry
}

fn rir(n: u8) -> Effort {
    Effort::Rir(Rir::new(n).unwrap())
}

fn secs(n: u32) -> DurationSecs {
    DurationSecs::new(n).unwrap()
}

fn mm(n: u32) -> Distance {
    Distance::from_millimetres(n).unwrap()
}

/** Every set type, and both effort scales. */
fn bench_entry(exercises: &[Exercise]) -> SessionExercise {
    let mut bench = entry(
        0xa01,
        &exercises[0],
        0xb01,
        [
            working(kg(0, 0), 10).set_type(SetType::Warmup),
            working(kg(102, 50), 6)
                .effort(rpe(17))
                .note("paused \"soft\" touch"),
            working(lb(231, 25), 3)
                .set_type(SetType::TopSet)
                .effort(rpe(20)),
            working(kg(90, 0), 8)
                .set_type(SetType::Backoff)
                .effort(rir(2)),
            working(kg(60, 5), 12).set_type(SetType::Drop),
            working(kg(60, 5), 7)
                .set_type(SetType::Failure)
                .effort(rir(0)),
        ],
    );
    bench.set_note(Some(note("cue:\tbrace")));
    bench
}

/** Every tracking mode but the bench press's, with and without options. */
fn other_entries(exercises: &[Exercise]) -> [SessionExercise; 7] {
    [
        entry(
            0xa02,
            &exercises[1],
            0xb07,
            [SetBuilder::new(SetMetrics::BodyweightReps {
                reps: reps(25),
            })],
        ),
        entry(
            0xa03,
            &exercises[2],
            0xb08,
            [SetBuilder::new(SetMetrics::WeightedBodyweight {
                added: lb(45, 0),
                reps: reps(5),
            })],
        ),
        entry(
            0xa04,
            &exercises[3],
            0xb09,
            [SetBuilder::new(SetMetrics::AssistedBodyweight {
                assistance: kg(15, 0),
                reps: reps(8),
            })],
        ),
        entry(
            0xa05,
            &exercises[4],
            0xb0a,
            [
                SetBuilder::new(SetMetrics::Duration {
                    duration: secs(90),
                    load: None,
                }),
                SetBuilder::new(SetMetrics::Duration {
                    duration: secs(45),
                    load: Some(kg(10, 0)),
                }),
            ],
        ),
        entry(
            0xa06,
            &exercises[5],
            0xb0c,
            [
                SetBuilder::new(SetMetrics::DistanceLoad {
                    distance: mm(40_000),
                    load: kg(32, 0),
                    duration: None,
                }),
                SetBuilder::new(SetMetrics::DistanceLoad {
                    distance: mm(36_576),
                    load: kg(32, 0),
                    duration: Some(secs(41)),
                }),
            ],
        ),
        entry(
            0xa07,
            &exercises[6],
            0xb0e,
            [SetBuilder::new(SetMetrics::RepsOnly { reps: reps(20) })],
        ),
        entry(
            0xa08,
            &exercises[7],
            0xb0f,
            [SetBuilder::new(SetMetrics::TimeReps {
                reps: reps(15),
                duration: secs(60),
            })],
        ),
    ]
}

fn everything_day(exercises: &[Exercise]) -> Session {
    let mut session = Session::start(
        SessionId::from_uuid(id(0x501)),
        at(1_796_131_800_000, -360),
        Source::Manual,
    );
    session.finish(at(1_796_136_330_250, -360)).unwrap();
    session.set_title(Some(name("Everything day")));
    session.set_template(Some(TemplateId::from_uuid(id(0x701))));
    session.set_note(Some(note("felt strong\nslept well 💪")));
    for entry in [bench_entry(exercises)]
        .into_iter()
        .chain(other_entries(exercises))
    {
        session.add_exercise(entry).unwrap();
    }
    session
}

fn sessions(exercises: &[Exercise]) -> Vec<Session> {
    let bench = &exercises[0];

    let deload_start = at(1_796_736_600_000, -360);
    let mut deload = Session::start(
        SessionId::from_uuid(id(0x502)),
        deload_start,
        Source::Manual,
    );
    deload.finish(deload_start).unwrap();
    deload.set_template(Some(TemplateId::from_uuid(id(0x701))));
    deload.set_deload(true);
    deload
        .add_exercise(entry(0xa09, bench, 0xb10, [working(kg(60, 0), 8)]))
        .unwrap();
    deload.add_exercise(entry(0xa0a, bench, 0, [])).unwrap();

    let mut imported = Session::start(
        SessionId::from_uuid(id(0x503)),
        at(1_709_230_499_999, 345),
        Source::Import {
            format: ImportFormat::Strong,
            importer_version: 3,
        },
    );
    imported.finish(at(1_709_232_300_000, 345)).unwrap();
    imported.set_title(Some(name("Día de pierna")));
    imported
        .add_exercise(entry(0xa0b, bench, 0xb11, [working(lb(205, 50), 6)]))
        .unwrap();

    let unfinished = Session::start(
        SessionId::from_uuid(id(0x504)),
        at(1_797_184_500_000, 0),
        Source::Manual,
    );

    vec![everything_day(exercises), deload, imported, unfinished]
}

fn activities() -> Vec<Activity> {
    let time = |seconds| ElapsedTime::new(seconds).unwrap();
    let bpm = |rate| Some(HeartRate::from_bpm(rate).unwrap());
    let activity = |tail, kind, started_at, elapsed, details, source| {
        let id = ActivityId::from_uuid(id(tail));
        Activity::new(id, kind, started_at, time(elapsed), details, source).unwrap()
    };
    vec![
        activity(
            0xc01,
            ActivityKind::Run,
            at(1_796_565_600_000, -360),
            7_200,
            ActivityDetails {
                title: Some(name("Sunday long run")),
                environment: Some(Environment::Outdoor),
                linked_session: None,
                moving: Some(time(6_960)),
                distance: Some(mm(21_097_500)),
                elevation_gain: Some(ElevationGain::from_metres(184).unwrap()),
                average_heart_rate: bpm(151),
                max_heart_rate: bpm(178),
                energy: Some(Energy::from_kcal(1_400).unwrap()),
                effort: Some(PerceivedEffort::new(7).unwrap()),
                note: Some(note("negative split\nwindy — ünïcödé")),
            },
            Source::Manual,
        ),
        activity(
            0xc02,
            ActivityKind::Run,
            at(1_796_861_730_000, -360),
            1_500,
            ActivityDetails::default(),
            Source::Manual,
        ),
        activity(
            0xc03,
            ActivityKind::StrengthTraining,
            at(1_796_131_740_000, -360),
            4_600,
            ActivityDetails {
                environment: Some(Environment::Indoor),
                linked_session: Some(SessionId::from_uuid(id(0x501))),
                average_heart_rate: bpm(118),
                ..ActivityDetails::default()
            },
            Source::Import {
                format: ImportFormat::GarminActivities,
                importer_version: 1,
            },
        ),
    ]
}

fn golden() -> Archive {
    let exercises = exercises();
    Archive {
        exported_at: at(1_797_206_645_678, -360),
        sessions: sessions(&exercises),
        activities: activities(),
        exercises,
    }
}

#[test]
fn the_golden_file_reads_as_the_values_it_describes() {
    assert_eq!(decode(GOLDEN.as_bytes()).unwrap(), golden());
}

#[test]
fn the_values_write_the_golden_file_byte_for_byte() {
    let mut shuffled = golden();
    shuffled.exercises.reverse();
    shuffled.exercises.swap(1, 4);
    shuffled.sessions.rotate_left(1);
    shuffled.activities.swap(0, 2);
    assert_ne!(shuffled, golden());
    let written = String::from_utf8(encode(&shuffled).unwrap()).unwrap();
    assert_eq!(written, GOLDEN);
}
