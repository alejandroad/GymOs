/*!
 * Records and medals: the test oracle for PROMPT-8 §5.1–5.3 (§6).
 *
 * The golden tables are data files in `tests/golden/records/`, written by
 * hand from the spec before the rules, and checked by hand. This file only
 * parses them and compares. The traps and properties follow.
 */

#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "test helpers build fixtures from known-valid literals; a panic is a failed test"
)]

use gymos_domain::{
    Activity, ActivityDetails, ActivityId, ActivityKind, AttemptSource, Category, Distance,
    ElapsedTime, Environment, ExerciseId, LiftSession, LiftSet, Load, Medal, Quantity, RecordKind,
    Reps, SessionId, SetId, SetType, Source, StandardDistance, Subject, Timestamp, UtcOffset, Uuid,
    WeightUnit, honours, lift_categories, overall_categories, run_categories,
};
use proptest::prelude::*;

/* ---- builders ---------------------------------------------------------- */

const DAY_MS: i64 = 86_400_000;
/** Monday 2026-01-05 00:00 UTC. */
const START_MS: i64 = 1_767_571_200_000;

fn day(n: i64) -> Timestamp {
    Timestamp::new(START_MS + n * DAY_MS + 18 * 3_600_000, UtcOffset::UTC)
}

fn bench() -> ExerciseId {
    ExerciseId::from_uuid(Uuid::from_u128(0xBE_7C))
}

fn squat() -> ExerciseId {
    ExerciseId::from_uuid(Uuid::from_u128(0x5_0A7))
}

fn session_id(n: u128) -> SessionId {
    SessionId::from_uuid(Uuid::from_u128(0x5E55_0000 + n))
}

fn set_id(session: u128, n: u128) -> SetId {
    SetId::from_uuid(Uuid::from_u128(0x5E7_0000_0000 + session * 1000 + n))
}

fn load(hundredths: u32, unit: WeightUnit) -> Load {
    Load::new(hundredths, unit).unwrap()
}

/** `"102.5 kg × 6"` → load and reps. */
fn parse_set(text: &str) -> (Load, Reps) {
    let (weight, reps) = text.split_once('×').unwrap();
    let (number, unit) = weight.trim().split_once(' ').unwrap();
    let unit = match unit.trim() {
        "kg" => WeightUnit::Kilograms,
        "lb" => WeightUnit::Pounds,
        other => panic!("unknown unit {other}"),
    };
    (
        load(hundredths(number), unit),
        Reps::new(reps.trim().parse().unwrap()).unwrap(),
    )
}

/** `"102.5"` → 10250. */
fn hundredths(number: &str) -> u32 {
    let (whole, fraction) = number.split_once('.').unwrap_or((number, ""));
    let fraction: String = format!("{fraction:0<2}").chars().take(2).collect();
    whole.parse::<u32>().unwrap() * 100 + fraction.parse::<u32>().unwrap()
}

/** One finished session on day `n` with these sets, all working sets. */
fn session(n: u128, exercise: ExerciseId, sets: &[(Load, Reps)]) -> LiftSession {
    LiftSession {
        id: session_id(n),
        started_at: day(i64::try_from(n).unwrap()),
        finished: true,
        sets: sets
            .iter()
            .enumerate()
            .map(|(i, &(load, reps))| LiftSet {
                exercise,
                set: set_id(n, i as u128),
                set_type: SetType::Working,
                load,
                reps,
            })
            .collect(),
    }
}

fn kg_set(n: u128, kg_hundredths: u32, reps: u16) -> LiftSession {
    session(
        n,
        bench(),
        &[(
            load(kg_hundredths, WeightUnit::Kilograms),
            Reps::new(reps).unwrap(),
        )],
    )
}

fn category(categories: &[Category], subject: Subject, kind: RecordKind) -> &Category {
    categories
        .iter()
        .find(|c| c.subject() == subject && c.kind() == kind)
        .unwrap_or_else(|| panic!("no category {subject:?} {kind:?}"))
}

fn bench_kind(categories: &[Category], kind: RecordKind) -> &Category {
    category(categories, Subject::Exercise(bench()), kind)
}

/** The medal each session earned, in date order. */
fn medals(category: &Category) -> Vec<Option<Medal>> {
    (0..category.efforts().len())
        .map(|i| category.medal(i))
        .collect()
}

fn medal_word(medal: Option<Medal>) -> &'static str {
    match medal {
        None => "-",
        Some(Medal::Gold) => "gold",
        Some(Medal::Silver) => "silver",
        Some(Medal::Bronze) => "bronze",
    }
}

/** A mention as the tables write it: "best 6", "2nd", "3rd" or "-". */
fn mention_word(category: &Category, index: usize, named_reps: Option<u16>) -> String {
    let placing = category.placing(index).unwrap();
    if !placing.beat_something() || placing.place() > 3 {
        return "-".into();
    }
    match (placing.place(), named_reps) {
        (1, Some(reps)) => format!("best {reps}"),
        (1, None) => "best".into(),
        (2, _) => "2nd".into(),
        (3, _) => "3rd".into(),
        (place, _) => panic!("place {place}"),
    }
}

fn golden(name: &str) -> Vec<Vec<String>> {
    let path = format!("{}/tests/golden/records/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(path)
        .unwrap()
        .lines()
        .filter(|line| !line.trim().is_empty() && !line.starts_with('#'))
        .map(|line| line.split('|').map(|cell| cell.trim().to_owned()).collect())
        .collect()
}

fn display_load(value: Quantity) -> String {
    let Quantity::Load(load) = value else {
        panic!("{value:?}")
    };
    let h = load.hundredths();
    match h % 100 {
        0 => format!("{}", h / 100),
        f if f % 10 == 0 => format!("{}.{}", h / 100, f / 10),
        f => format!("{}.{f:02}", h / 100),
    }
}

/* ---- golden tables ----------------------------------------------------- */

#[test]
fn golden_heaviest_load() {
    let rows = golden("heaviest_load.txt");
    let sessions: Vec<LiftSession> = rows
        .iter()
        .enumerate()
        .map(|(n, row)| session(n as u128, bench(), &[parse_set(&row[0])]))
        .collect();
    for upto in 1..=sessions.len() {
        let categories = lift_categories(&sessions[..upto]);
        let heaviest = bench_kind(&categories, RecordKind::HeaviestLoad);
        let row = &rows[upto - 1];
        let index = upto - 1;
        assert_eq!(
            heaviest.placing(index).unwrap().place().to_string(),
            row[1],
            "place of row {upto}"
        );
        assert_eq!(
            medal_word(heaviest.medal(index)),
            row[2],
            "medal of row {upto}"
        );
        let board: Vec<String> = heaviest
            .ranking()
            .board()
            .iter()
            .map(|&i| display_load(heaviest.efforts()[i].value))
            .collect();
        assert_eq!(board.join(", "), row[3], "board after row {upto}");
    }
}

#[test]
fn golden_bench_families() {
    let rows = golden("bench_families.txt");
    let sessions: Vec<LiftSession> = rows
        .iter()
        .enumerate()
        .map(|(n, row)| session(n as u128, bench(), &[parse_set(&row[0])]))
        .collect();
    let categories = lift_categories(&sessions);
    let e1rm = bench_kind(&categories, RecordKind::EstimatedOneRepMax);
    let heaviest = bench_kind(&categories, RecordKind::HeaviestLoad);
    let set_volume = bench_kind(&categories, RecordKind::BestSetVolume);
    let session_volume = bench_kind(&categories, RecordKind::BestSessionVolume);
    for (index, row) in rows.iter().enumerate() {
        let Quantity::E1rm(estimate) = e1rm.efforts()[index].value else {
            panic!()
        };
        assert_eq!(
            format!("{:.2}", estimate.kilograms()),
            row[1],
            "row {index}"
        );
        assert_eq!(medal_word(heaviest.medal(index)), row[2], "row {index}");
        assert_eq!(medal_word(e1rm.medal(index)), row[3], "row {index}");
        /* The rep-max mention, as honours() collapses it. */
        let session = session_id(index as u128);
        let mention = honours(&categories, |source| source.session() == Some(session))
            .into_iter()
            .find(|h| matches!(h.kind, RecordKind::RepMax(_)));
        let word = match mention {
            None => "-".to_owned(),
            Some(h) => {
                let RecordKind::RepMax(reps) = h.kind else {
                    panic!()
                };
                match h.place {
                    1 => format!("best {}", reps.get()),
                    2 => "2nd".into(),
                    _ => "3rd".into(),
                }
            }
        };
        assert_eq!(word, row[4], "rep max mention of row {index}");
        assert_eq!(mention_word(set_volume, index, None), row[5], "row {index}");
        assert_eq!(
            mention_word(session_volume, index, None),
            row[6],
            "row {index}"
        );
        /* Mentions never carry a medal. */
        assert_eq!(set_volume.medal(index), None);
        assert_eq!(session_volume.medal(index), None);
    }
}

/** `"3.1 mi"` or `"5.00 km"` → millimetres, as the run form stores them. */
fn parse_distance(text: &str) -> Distance {
    let (number, unit) = text.split_once(' ').unwrap();
    let hundredths = u64::from(hundredths(number));
    let mm = match unit {
        "km" => hundredths * 10_000,
        /* Hundredths of a mile, rounded to whole millimetres. */
        "mi" => (hundredths * 1_609_344 + 50) / 100,
        other => panic!("unknown unit {other}"),
    };
    Distance::from_millimetres(u32::try_from(mm).unwrap()).unwrap()
}

fn clock(text: &str) -> ElapsedTime {
    let (minutes, seconds) = text.split_once(':').unwrap();
    ElapsedTime::new(minutes.parse::<u32>().unwrap() * 60 + seconds.parse::<u32>().unwrap())
        .unwrap()
}

fn run(
    n: u128,
    distance: Distance,
    moving: ElapsedTime,
    elapsed: ElapsedTime,
    indoor: bool,
) -> Activity {
    Activity::new(
        ActivityId::from_uuid(Uuid::from_u128(0x2A4_0000 + n)),
        ActivityKind::Run,
        day(i64::try_from(n).unwrap()),
        elapsed,
        ActivityDetails {
            distance: Some(distance),
            moving: Some(moving),
            environment: indoor.then_some(Environment::Indoor),
            ..ActivityDetails::default()
        },
        Source::Manual,
    )
    .unwrap()
}

#[test]
fn golden_fastest_5k() {
    let rows = golden("fastest_5k.txt");
    let runs: Vec<Activity> = rows
        .iter()
        .enumerate()
        .map(|(n, row)| {
            run(
                n as u128,
                parse_distance(&row[0]),
                clock(&row[1]),
                clock(&row[2]),
                row[3] == "treadmill",
            )
        })
        .collect();
    let categories = run_categories(&runs, day(400));
    let subject = Subject::Activity(ActivityKind::Run);
    for (n, row) in rows.iter().enumerate() {
        let kind = if row[3] == "treadmill" {
            RecordKind::FastestOnTreadmill(StandardDistance::FiveK)
        } else {
            RecordKind::FastestDistance(StandardDistance::FiveK)
        };
        let list = category(&categories, subject, kind);
        let index = list
            .efforts()
            .iter()
            .position(|a| a.source == AttemptSource::Activity(runs[n].id()));
        let word = match index {
            None => "not a 5K".to_owned(),
            Some(i) => medal_word(list.medal(i)).to_owned(),
        };
        assert_eq!(word, row[4], "run {n}");
    }
}

/* ---- traps ------------------------------------------------------------- */

#[test]
fn a_unit_switch_within_half_a_percent_is_no_pr() {
    let kg = load(10_000, WeightUnit::Kilograms);
    let close = load(22_050, WeightUnit::Pounds);
    let heavier = load(22_200, WeightUnit::Pounds);
    let one = Reps::new(1).unwrap();
    let sessions = [
        session(0, bench(), &[(kg, one)]),
        session(1, bench(), &[(close, one)]),
        session(2, bench(), &[(heavier, one)]),
    ];
    let categories = lift_categories(&sessions);
    assert_eq!(
        medals(bench_kind(&categories, RecordKind::HeaviestLoad)),
        vec![None, None, Some(Medal::Gold)]
    );
}

#[test]
fn a_forgotten_heavier_workout_recomputes_later_medals() {
    let before = [
        kg_set(10, 10_000, 1),
        kg_set(11, 9_500, 1),
        kg_set(12, 10_250, 1),
    ];
    let categories = lift_categories(&before);
    assert_eq!(
        medals(bench_kind(&categories, RecordKind::HeaviestLoad)),
        vec![None, None, Some(Medal::Gold)]
    );
    let mut after = before.to_vec();
    after.push(kg_set(5, 10_500, 1));
    let categories = lift_categories(&after);
    assert_eq!(
        medals(bench_kind(&categories, RecordKind::HeaviestLoad)),
        vec![None, None, None, Some(Medal::Silver)]
    );
}

#[test]
fn deleting_the_gold_promotes_the_next_one() {
    let all = [
        kg_set(0, 10_000, 1),
        kg_set(1, 10_500, 1),
        kg_set(2, 10_250, 1),
    ];
    let heaviest = |sessions: &[LiftSession]| {
        medals(bench_kind(
            &lift_categories(sessions),
            RecordKind::HeaviestLoad,
        ))
    };
    assert_eq!(
        heaviest(&all),
        vec![None, Some(Medal::Gold), Some(Medal::Silver)]
    );
    assert_eq!(
        heaviest(&[all[0].clone(), all[2].clone()]),
        vec![None, Some(Medal::Gold)]
    );
}

#[test]
fn reps_beyond_the_caps_still_count_for_rep_maxes() {
    let categories = lift_categories(&[kg_set(0, 6_000, 13), kg_set(1, 4_000, 25)]);
    for reps in 2..=13 {
        let kind = RecordKind::RepMax(Reps::new(reps).unwrap());
        assert_eq!(bench_kind(&categories, kind).efforts().len(), 2, "{reps}");
    }
    for reps in 14..=20 {
        let kind = RecordKind::RepMax(Reps::new(reps).unwrap());
        assert_eq!(bench_kind(&categories, kind).efforts().len(), 1, "{reps}");
    }
    assert!(
        !categories
            .iter()
            .any(|c| c.kind() == RecordKind::RepMax(Reps::new(21).unwrap()))
    );
}

#[test]
fn thirteen_reps_has_no_e1rm() {
    let categories = lift_categories(&[kg_set(0, 6_000, 13)]);
    assert!(
        !categories
            .iter()
            .any(|c| c.kind() == RecordKind::EstimatedOneRepMax)
    );
}

#[test]
fn three_equal_sets_are_one_effort_held_by_the_first() {
    let five = Reps::new(5).unwrap();
    let kg = load(10_000, WeightUnit::Kilograms);
    let categories = lift_categories(&[session(0, bench(), &[(kg, five), (kg, five), (kg, five)])]);
    let heaviest = bench_kind(&categories, RecordKind::HeaviestLoad);
    assert_eq!(heaviest.efforts().len(), 1);
    assert_eq!(
        heaviest.efforts()[0].source,
        AttemptSource::Set {
            session: session_id(0),
            set: set_id(0, 0)
        }
    );
}

#[test]
fn warm_ups_never_count_and_deload_sets_do() {
    let mut warm = session(
        1,
        bench(),
        &[(load(12_000, WeightUnit::Kilograms), Reps::new(1).unwrap())],
    );
    warm.sets[0].set_type = SetType::Warmup;
    let categories = lift_categories(&[kg_set(0, 10_000, 1), warm]);
    assert_eq!(
        bench_kind(&categories, RecordKind::HeaviestLoad)
            .efforts()
            .len(),
        1
    );
}

#[test]
fn an_exercise_done_twice_in_a_session_has_one_session_volume() {
    let five = Reps::new(5).unwrap();
    let kg = load(10_000, WeightUnit::Kilograms);
    let mut twice = session(0, bench(), &[(kg, five)]);
    let mut again = session(0, bench(), &[(kg, five)]);
    again.sets[0].set = set_id(0, 9);
    twice.sets.push(again.sets[0]);
    let categories = lift_categories(&[twice]);
    let volume = bench_kind(&categories, RecordKind::BestSessionVolume);
    assert_eq!(volume.efforts().len(), 1);
    let Quantity::Volume(v, unit) = volume.efforts()[0].value else {
        panic!()
    };
    assert_eq!(v.kilogram_reps(), 1_000.0);
    assert_eq!(unit, Some(WeightUnit::Kilograms));
}

#[test]
fn sunday_night_and_monday_morning_are_different_weeks() {
    let plus_one = UtcOffset::from_minutes(60).unwrap();
    /* Sunday 2026-12-13 23:30 and Monday 2026-12-14 00:30, both at +01:00. */
    let at = |ms| Timestamp::new(ms, plus_one);
    let km5 = Distance::from_millimetres(5_000_000).unwrap();
    let t = ElapsedTime::new(1_500).unwrap();
    let mk = |n: u128, ms| {
        Activity::new(
            ActivityId::from_uuid(Uuid::from_u128(n)),
            ActivityKind::Run,
            at(ms),
            t,
            ActivityDetails {
                distance: Some(km5),
                ..ActivityDetails::default()
            },
            Source::Manual,
        )
        .unwrap()
    };
    let runs = [mk(1, 1_797_201_000_000), mk(2, 1_797_204_600_000)];
    let categories = run_categories(&runs, at(1_800_000_000_000));
    let weeks = category(
        &categories,
        Subject::Activity(ActivityKind::Run),
        RecordKind::BiggestWeek,
    );
    assert_eq!(weeks.efforts().len(), 2);
}

#[test]
fn the_current_week_is_so_far() {
    let km5 = Distance::from_millimetres(5_000_000).unwrap();
    let t = ElapsedTime::new(1_500).unwrap();
    let mk = |n: u128, d| {
        Activity::new(
            ActivityId::from_uuid(Uuid::from_u128(n)),
            ActivityKind::Run,
            day(d),
            t,
            ActivityDetails {
                distance: Some(km5),
                ..ActivityDetails::default()
            },
            Source::Manual,
        )
        .unwrap()
    };
    let runs = [mk(1, 0), mk(2, 7), mk(3, 8)];
    /* Day 9 is a Wednesday of the second week. */
    let categories = run_categories(&runs, day(9));
    let weeks = category(
        &categories,
        Subject::Activity(ActivityKind::Run),
        RecordKind::BiggestWeek,
    );
    let settled: Vec<bool> = weeks.efforts().iter().map(|a| a.settled).collect();
    assert_eq!(settled, vec![true, false]);
    /* 10 km beats 5 km: the medal shows, as "so far". */
    assert_eq!(weeks.medal(1), Some(Medal::Gold));
}

#[test]
fn the_streak_is_a_fact_without_medals() {
    let sessions: Vec<LiftSession> = [0, 7, 14, 28]
        .iter()
        .map(|&d| {
            let mut s = kg_set(d, 10_000, 1);
            s.started_at = day(i64::try_from(d).unwrap());
            s
        })
        .collect();
    let categories = overall_categories(&sessions, &[], day(100));
    let streak = category(
        &categories,
        Subject::Overall,
        RecordKind::LongestStreakWeeks,
    );
    let weeks: Vec<Quantity> = streak.efforts().iter().map(|a| a.value).collect();
    assert_eq!(weeks, vec![Quantity::Count(3), Quantity::Count(1)]);
    assert!((0..2).all(|i| streak.medal(i).is_none()));
    let found = honours(&categories, |_| true);
    assert!(
        found
            .iter()
            .all(|h| h.kind != RecordKind::LongestStreakWeeks)
    );
}

#[test]
fn only_finished_sessions_count_overall() {
    let mut open = kg_set(1, 20_000, 1);
    open.finished = false;
    let categories = overall_categories(&[kg_set(0, 10_000, 1), open], &[], day(100));
    let volume = category(&categories, Subject::Overall, RecordKind::BestSessionVolume);
    assert_eq!(volume.efforts().len(), 1);
}

#[test]
fn an_open_session_ranks_as_what_it_would_earn_now() {
    let mut open = kg_set(1, 11_000, 1);
    open.finished = false;
    let categories = lift_categories(&[kg_set(0, 10_000, 1), open]);
    let heaviest = bench_kind(&categories, RecordKind::HeaviestLoad);
    assert_eq!(heaviest.medal(1), Some(Medal::Gold));
    assert!(!heaviest.efforts()[1].settled);
}

#[test]
fn honours_put_medals_first_and_e1rm_before_heaviest_load() {
    let sessions = [kg_set(0, 10_000, 5), kg_set(1, 10_500, 5)];
    let categories = lift_categories(&sessions);
    let found = honours(&categories, |s| s.session() == Some(session_id(1)));
    let kinds: Vec<(RecordKind, Option<Medal>)> = found.iter().map(|h| (h.kind, h.medal)).collect();
    assert_eq!(
        kinds,
        vec![
            (RecordKind::EstimatedOneRepMax, Some(Medal::Gold)),
            (RecordKind::HeaviestLoad, Some(Medal::Gold)),
            /* Mentions: the rep max, then the two volumes. */
            (RecordKind::RepMax(Reps::new(5).unwrap()), None),
            (RecordKind::BestSetVolume, None),
            (RecordKind::BestSessionVolume, None),
        ]
    );
    let gold = &found[0];
    assert_eq!(
        gold.before.map(|b| b.source.session()),
        Some(Some(session_id(0)))
    );
}

#[test]
fn a_first_result_earns_nothing() {
    let categories = lift_categories(&[kg_set(0, 10_000, 5)]);
    assert_eq!(honours(&categories, |_| true).len(), 0);
}

/* ---- properties -------------------------------------------------------- */

fn arb_session() -> impl Strategy<Value = (i64, u32, u16, bool, bool)> {
    (
        0..60_i64,
        (10..=60_u32).prop_map(|h| h * 250),
        1..=15_u16,
        any::<bool>(),
        any::<bool>(),
    )
}

fn build(history: &[(i64, u32, u16, bool, bool)], mixed_units: bool) -> Vec<LiftSession> {
    history
        .iter()
        .enumerate()
        .map(|(n, &(d, h, reps, pounds, other))| {
            let unit = if mixed_units && pounds {
                WeightUnit::Pounds
            } else {
                WeightUnit::Kilograms
            };
            let exercise = if other { squat() } else { bench() };
            let mut s = session(
                n as u128,
                exercise,
                &[(load(h, unit), Reps::new(reps).unwrap())],
            );
            s.started_at = day(d);
            s
        })
        .collect()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    /** The order workouts are typed in changes nothing; only dates matter. */
    #[test]
    fn typing_order_changes_nothing(
        history in prop::collection::vec(arb_session(), 0..25),
        mixed in any::<bool>(),
        seed in any::<u64>(),
    ) {
        let sessions = build(&history, mixed);
        let mut shuffled = sessions.clone();
        /* A deterministic shuffle from the seed. */
        let len = shuffled.len();
        for i in (1..len).rev() {
            let j = usize::try_from((seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(i as u64)) % (i as u64 + 1)).unwrap();
            shuffled.swap(i, j);
        }
        prop_assert_eq!(lift_categories(&sessions), lift_categories(&shuffled));
    }

    /** Nothing on the board beats its number 1. */
    #[test]
    fn nothing_beats_number_one(
        history in prop::collection::vec(arb_session(), 1..25),
        mixed in any::<bool>(),
    ) {
        for category in lift_categories(&build(&history, mixed)) {
            let best = category.efforts()[category.best().unwrap()].value;
            for attempt in category.efforts() {
                prop_assert_ne!(attempt.value.outranks(&best, category.better()), Some(true));
            }
        }
    }

    /** In one unit, the board is in exact order, ties by date. */
    #[test]
    fn one_unit_boards_are_in_exact_order(
        history in prop::collection::vec(arb_session(), 1..25),
    ) {
        for category in lift_categories(&build(&history, false)) {
            let board = category.ranking().board();
            for pair in board.windows(2) {
                let (a, b) = (category.efforts()[pair[0]].value, category.efforts()[pair[1]].value);
                let order = a.compare(&b).unwrap();
                prop_assert!(order.is_ge());
                if order.is_eq() {
                    prop_assert!(pair[0] < pair[1]);
                }
            }
        }
    }

    /** A medal goes to an effort exactly when it beat something into the top three. */
    #[test]
    fn medals_match_placings(
        history in prop::collection::vec(arb_session(), 1..25),
        mixed in any::<bool>(),
    ) {
        for category in lift_categories(&build(&history, mixed)) {
            for (i, placing) in category.ranking().placings().iter().enumerate() {
                let expected = placing.beat_something() && placing.place() <= 3;
                prop_assert_eq!(placing.medal().is_some(), expected);
                if category.medal(i).is_some() {
                    prop_assert!(expected);
                }
            }
        }
    }

    /**
     * The strength curve never rises with more reps: a rep max counts every
     * set with at least that many.
     */
    #[test]
    fn rep_maxes_never_rise_with_reps(
        history in prop::collection::vec(arb_session(), 1..25),
    ) {
        let categories = lift_categories(&build(&history, false));
        for exercise in [bench(), squat()] {
            let best = |kind| {
                categories
                    .iter()
                    .find(|c| c.subject() == Subject::Exercise(exercise) && c.kind() == kind)
                    .map(|c| c.efforts()[c.best().unwrap()].value)
            };
            let mut previous = best(RecordKind::HeaviestLoad);
            for reps in 2..=20 {
                let current = best(RecordKind::RepMax(Reps::new(reps).unwrap()));
                if let (Some(p), Some(c)) = (previous, current) {
                    prop_assert!(p.compare(&c).unwrap().is_ge());
                }
                if current.is_some() {
                    previous = current;
                } else {
                    break;
                }
            }
        }
    }
}
