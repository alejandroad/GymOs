/*!
 * Golden targets and set feedback: the test oracle for DD-17 (DD-09).
 *
 * Every expected value is copied by hand from the tables in PROMPT-7 §6 and
 * checked against the rules in §5.2 and §5.3, never accepted from the
 * implementation's own output. The property at the end ties targets to the
 * verdict: if either rule changes alone, it fails.
 */

#![expect(
    clippy::unwrap_used,
    reason = "test helpers build fixtures from known-valid literals"
)]
#![expect(
    clippy::inconsistent_digit_grouping,
    reason = "loads are written in hundredths, so 102_50 reads as 102.50"
)]

use gymos_domain::progression::{
    ProgressionScheme, RepRange, SetFeedback, SetReason, SetResult, TARGET_VERSION, Target,
    TargetKind, Verdict, VerdictInput, exercise_verdict, set_feedback, target,
};
use gymos_domain::{
    DurationSecs, Effort, Exercise, ExerciseId, Load, LoggedSet, Name, Reps, Rir, Rpe,
    SessionExercise, SessionExerciseId, SetId, SetMetrics, SetType, TrackingMode, WeightUnit,
};
use proptest::prelude::*;
use uuid::Uuid;

use SetResult::{Beat, Below, Incomparable, Matched};
use SetType::{Backoff, Drop, Failure, TopSet, Warmup, Working};
use TargetKind::{Hold, Step};

/* ---- builders ---------------------------------------------------------- */

/** `kg(102_50)` is 102.50 kg. */
fn kg(hundredths: u32) -> Load {
    Load::new(hundredths, WeightUnit::Kilograms).unwrap()
}

/** `lb(220_50)` is 220.50 lb. */
fn lb(hundredths: u32) -> Load {
    Load::new(hundredths, WeightUnit::Pounds).unwrap()
}

fn reps(n: u16) -> Reps {
    Reps::new(n).unwrap()
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "a set's effort is optional, and every caller needs that type"
)]
fn rpe(half_points: u8) -> Option<Effort> {
    Some(Effort::Rpe(Rpe::from_half_points(half_points).unwrap()))
}

fn scheme(min: u16, max: u16, increment: Load) -> ProgressionScheme {
    ProgressionScheme::new(RepRange::new(reps(min), reps(max)).unwrap(), increment).unwrap()
}

/** 6–8 reps, +2.5 kg: the scheme of both tables. */
fn six_to_eight() -> ProgressionScheme {
    scheme(6, 8, kg(2_50))
}

/** One logged set: type, load, reps and an optional effort. */
type Spec = (SetType, Load, u16, Option<Effort>);

fn w(load: Load, n: u16) -> Spec {
    (Working, load, n, None)
}

fn exercise(mode: TrackingMode) -> Exercise {
    Exercise {
        id: ExerciseId::from_uuid(Uuid::from_u128(1)),
        name: Name::new("Bench Press").unwrap(),
        mode,
        scheme: None,
    }
}

fn entry(sets: &[Spec]) -> SessionExercise {
    let id = SessionExerciseId::from_uuid(Uuid::from_u128(2));
    let mut entry = SessionExercise::new(id, &exercise(TrackingMode::WeightReps));
    for (i, &(set_type, load, n, effort)) in (0_u128..).zip(sets) {
        entry
            .push_set(LoggedSet {
                id: SetId::from_uuid(Uuid::from_u128(100 + i)),
                set_type,
                metrics: SetMetrics::WeightReps {
                    load,
                    reps: reps(n),
                },
                effort,
                note: None,
            })
            .unwrap();
    }
    entry
}

fn target_for(last: &[Spec], scheme: Option<&ProgressionScheme>, deload: bool) -> Option<Target> {
    target(&VerdictInput {
        baseline: Some(&entry(last)),
        current: &entry(&[]),
        current_is_deload: deload,
        scheme,
    })
}

/** Asserts a target's kind and its sets, as load × reps. */
fn assert_target(
    last: &[Spec],
    scheme: &ProgressionScheme,
    kind: TargetKind,
    sets: &[(Load, u16)],
) {
    let target = target_for(last, Some(scheme), false).unwrap();
    let got: Vec<(Load, u16)> = target.sets.iter().map(|s| (s.load, s.reps.get())).collect();
    assert_eq!((target.kind, got.as_slice()), (kind, sets));
    assert_eq!(target.version, TARGET_VERSION);
    assert_eq!(target.range, scheme.reps());
}

/* ---- golden targets (§5.2) --------------------------------------------- */

#[test]
fn a_set_short_of_the_range_aims_for_one_more_rep() {
    let s = six_to_eight();
    let at_100 = |sets: [u16; 3]| sets.map(|n| w(kg(100_00), n));
    let hold = |last: [u16; 3], next: [u16; 3]| {
        assert_target(&at_100(last), &s, Hold, &next.map(|n| (kg(100_00), n)));
    };
    hold([8, 8, 7], [8, 8, 8]);
    hold([7, 6, 5], [8, 7, 6]);
    /* Above the top of the range: keep the reps, don't ask for fewer. */
    hold([9, 8, 6], [9, 8, 7]);
}

#[test]
fn a_complete_range_adds_load_and_goes_back_to_the_bottom() {
    let s = six_to_eight();
    let stepped = [(kg(102_50), 6); 3];
    for last in [[8, 8, 8], [10, 8, 8]] {
        assert_target(&last.map(|n| w(kg(100_00), n)), &s, Step, &stepped);
    }
}

#[test]
fn each_set_keeps_its_own_load() {
    let s = six_to_eight();
    assert_target(
        &[w(kg(90_00), 8), w(kg(100_00), 6)],
        &s,
        Hold,
        &[(kg(90_00), 8), (kg(100_00), 7)],
    );
    assert_target(
        &[
            (TopSet, kg(100_00), 6, None),
            w(kg(90_00), 8),
            w(kg(90_00), 8),
        ],
        &s,
        Hold,
        &[(kg(100_00), 7), (kg(90_00), 8), (kg(90_00), 8)],
    );
}

#[test]
fn only_pairable_sets_get_a_target() {
    let last = [
        (Warmup, kg(60_00), 10, None),
        w(kg(100_00), 8),
        (Drop, kg(80_00), 10, None),
    ];
    assert_target(&last, &six_to_eight(), Step, &[(kg(102_50), 6)]);
}

#[test]
fn a_step_in_the_other_unit_is_rounded_to_a_quarter() {
    let step = |last: Load, increment: Load, next: Load| {
        assert_target(&[w(last, 8)], &scheme(6, 8, increment), Step, &[(next, 6)]);
    };
    step(kg(100_00), lb(5_00), kg(102_25)); /* 2.268 kg */
    step(lb(225_00), kg(2_50), lb(230_50)); /* 5.512 lb */
    step(kg(50_00), lb(2_00), kg(51_00)); /* 0.907 kg: up, too */
    step(kg(20_00), lb(10), kg(20_25)); /* 0.045 kg: never below 0.25 */
    /* In its own unit the step is taken as written. */
    step(kg(20_00), kg(10), kg(20_10));
}

#[test]
fn a_target_says_what_it_was_computed_from() {
    let target = target_for(&[w(kg(100_00), 9)], Some(&scheme(6, 8, lb(5_00))), false).unwrap();
    let [set] = target.sets.as_slice() else {
        unreachable!("one set last time")
    };
    assert_eq!(
        (set.set_type, set.last_load, set.last_reps, set.added),
        (Working, kg(100_00), reps(9), Some(kg(2_25)))
    );
    let hold = target_for(&[w(kg(100_00), 7)], Some(&six_to_eight()), false).unwrap();
    assert_eq!(hold.sets.first().unwrap().added, None);
    assert!(hold.completes_range());
    let short = target_for(&[w(kg(100_00), 6)], Some(&six_to_eight()), false).unwrap();
    assert!(!short.completes_range());
}

#[test]
fn there_is_no_target_without_something_to_base_it_on() {
    let s = six_to_eight();
    let last = [w(kg(100_00), 8)];
    assert!(target_for(&last, Some(&s), false).is_some());
    assert_eq!(target_for(&last, None, false), None, "no scheme");
    assert_eq!(target_for(&last, Some(&s), true), None, "a deload now");
    let warmups = [(Warmup, kg(60_00), 10, None)];
    assert_eq!(target_for(&warmups, Some(&s), false), None);
    assert_eq!(target_for(&[], Some(&s), false), None, "no sets");
    assert_eq!(
        target(&VerdictInput {
            baseline: None,
            current: &entry(&[]),
            current_is_deload: false,
            scheme: Some(&s),
        }),
        None,
        "the first time"
    );
}

#[test]
fn there_is_no_target_past_the_heaviest_load() {
    let s = six_to_eight();
    assert_eq!(target_for(&[w(kg(1_000_00), 8)], Some(&s), false), None);
    /* One set over the limit is enough, or the rest would be half a plan. */
    let last = [w(kg(100_00), 8), w(kg(999_00), 8)];
    assert_eq!(target_for(&last, Some(&s), false), None);
    assert_target(&[w(kg(997_50), 8)], &s, Step, &[(kg(1_000_00), 6)]);
}

#[test]
fn other_modes_have_no_target_and_no_feedback() {
    let id = SessionExerciseId::from_uuid(Uuid::from_u128(2));
    let mut plank = SessionExercise::new(id, &exercise(TrackingMode::Duration));
    plank
        .push_set(LoggedSet {
            id: SetId::from_uuid(Uuid::from_u128(100)),
            set_type: Working,
            metrics: SetMetrics::Duration {
                duration: DurationSecs::new(60).unwrap(),
                load: None,
            },
            effort: None,
            note: None,
        })
        .unwrap();
    let input = VerdictInput {
        baseline: Some(&plank),
        current: &plank,
        current_is_deload: false,
        scheme: Some(&six_to_eight()),
    };
    assert_eq!(target(&input), None);
    assert_eq!(set_feedback(&input), [None]);
}

#[test]
fn the_next_target_depends_on_the_set_type() {
    let last = [
        (TopSet, kg(100_00), 6, None),
        w(kg(90_00), 8),
        w(kg(80_00), 7),
    ];
    let target = target_for(&last, Some(&six_to_eight()), false).unwrap();
    let next = |logged: &[SetType], set_type| {
        target
            .next(logged, set_type)
            .map(|s| (s.load, s.reps.get()))
    };
    let (top, first, second) = ((kg(100_00), 7), (kg(90_00), 8), (kg(80_00), 8));
    assert_eq!(next(&[], TopSet), Some(top));
    /* Without a top set yet, the first working set is compared with it. */
    assert_eq!(next(&[], Working), Some(top));
    assert_eq!(next(&[TopSet], Working), Some(first));
    assert_eq!(next(&[TopSet], Failure), Some(first));
    /* A second top set has no top set left, so it goes by order. */
    assert_eq!(next(&[TopSet], TopSet), Some(first));
    assert_eq!(
        next(&[TopSet, Warmup, Drop, Working], Working),
        Some(second)
    );
    assert_eq!(next(&[TopSet, Working, Working], Working), None);
    /* These are never compared, so there is nothing to aim for. */
    for other in [Warmup, Drop, Backoff] {
        assert_eq!(next(&[], other), None);
    }
}

/* ---- golden feedback (§5.3) -------------------------------------------- */

fn feedback_for(
    last: &[Spec],
    now: &[Spec],
    scheme: Option<&ProgressionScheme>,
) -> Vec<Option<SetFeedback>> {
    set_feedback(&VerdictInput {
        baseline: Some(&entry(last)),
        current: &entry(now),
        current_is_deload: false,
        scheme,
    })
}

/** One set against one set, with the tables' scheme. */
fn feedback(last: Spec, now: Spec) -> SetFeedback {
    let all = feedback_for(&[last], &[now], Some(&six_to_eight()));
    assert_eq!(all.len(), 1);
    all.first().copied().flatten().unwrap()
}

#[test]
fn the_same_load_goes_by_reps_and_the_same_reps_by_load() {
    let last = w(kg(100_00), 8);
    let at_100 = |n| feedback(last, w(kg(100_00), n));
    let moved = |after| SetReason::Reps {
        before: reps(8),
        after: reps(after),
    };
    assert_eq!((at_100(9).result, at_100(9).reason), (Beat, moved(9)));
    assert_eq!(
        (at_100(8).result, at_100(8).reason),
        (Matched, SetReason::Same)
    );
    assert_eq!((at_100(7).result, at_100(7).reason), (Below, moved(7)));

    for (load, result) in [(kg(102_50), Beat), (kg(97_50), Below)] {
        let got = feedback(last, w(load, 8));
        let reason = SetReason::Load {
            before: kg(100_00),
            after: load,
        };
        assert_eq!((got.result, got.reason), (result, reason));
    }
}

#[test]
fn a_load_step_needs_the_scheme_and_its_minimum_reps() {
    let last = w(kg(100_00), 8);
    let got = feedback(last, w(kg(102_50), 6));
    let reason = SetReason::LoadStep {
        before: kg(100_00),
        after: kg(102_50),
    };
    assert_eq!((got.result, got.reason), (Beat, reason));

    /* Without the scheme the e1RM decides: 126.67 → 123.00. */
    let without = feedback_for(&[last], &[w(kg(102_50), 6)], None);
    let got = without.first().copied().flatten().unwrap();
    assert_eq!(got.result, Below);
    assert!(matches!(got.reason, SetReason::E1rm { before, after }
        if (before.kilograms() - 126.67).abs() < 0.01 && (after.kilograms() - 123.0).abs() < 0.01));

    assert_eq!(feedback(last, w(kg(102_50), 5)).result, Below);
}

#[test]
fn anything_else_goes_by_the_exact_e1rm() {
    let last = w(kg(100_00), 8);
    assert_eq!(feedback(last, w(kg(95_00), 11)).result, Beat);
    /* Both are exactly 126⅔ kg. */
    assert_eq!(feedback(last, w(kg(95_00), 10)).result, Matched);
    assert_eq!(feedback(last, w(kg(90_00), 10)).result, Below);
    /* 9 reps with 2 in reserve count as 11: 129.83. Without them, 123.50. */
    assert_eq!(
        feedback(last, (Working, kg(95_00), 9, rpe(16))).result,
        Beat
    );
    /* 11 reps with 2 in reserve are past the cap. */
    let rated = (Working, kg(95_00), 11, rpe(16));
    assert_eq!(feedback(last, rated).result, Incomparable);
    /* 18 and 15 reps are both past the cap. */
    let got = feedback(w(kg(100_00), 15), w(kg(90_00), 18));
    assert_eq!(
        (got.result, got.reason),
        (Incomparable, SetReason::AboveRepCap)
    );
    /* One of them is enough. */
    assert_eq!(feedback(last, w(kg(90_00), 18)).result, Incomparable);
    assert_eq!(
        feedback(w(kg(100_00), 15), w(kg(90_00), 8)).result,
        Incomparable
    );
}

#[test]
fn the_same_work_goes_by_effort_only_if_both_were_rated() {
    let rated = |half_points| (Working, kg(100_00), 8, rpe(half_points));
    let got = feedback(rated(18), rated(16));
    let reason = SetReason::Effort {
        before: rpe(18).unwrap(),
        after: rpe(16).unwrap(),
    };
    assert_eq!((got.result, got.reason), (Beat, reason));
    assert_eq!(feedback(rated(16), rated(18)).result, Below);
    assert_eq!(feedback(rated(18), rated(18)).result, Matched);
    /* RIR 1 is RPE 9. */
    let rir_1 = Some(Effort::Rir(Rir::new(1).unwrap()));
    assert_eq!(
        feedback(rated(18), (Working, kg(100_00), 8, rir_1)).result,
        Matched
    );
    for (last, now) in [(None, rpe(16)), (rpe(16), None)] {
        let got = feedback(
            (Working, kg(100_00), 8, last),
            (Working, kg(100_00), 8, now),
        );
        assert_eq!((got.result, got.reason), (Matched, SetReason::Same));
    }
}

#[test]
fn the_same_load_in_the_other_unit_is_the_same_load() {
    assert_eq!(feedback(w(kg(100_00), 8), w(lb(220_50), 8)).result, Matched);
    assert_eq!(feedback(w(kg(100_00), 8), w(lb(220_50), 9)).result, Beat);
}

#[test]
fn a_load_step_is_measured_against_the_whole_of_last_time() {
    let s = six_to_eight();
    /* Set 2 stopped at 7, so no step was asked for. */
    let last = [w(kg(90_00), 8), w(kg(100_00), 7)];
    let now = [w(kg(95_00), 6), w(kg(100_00), 7)];
    let results: Vec<_> = feedback_for(&last, &now, Some(&s))
        .into_iter()
        .map(|f| f.unwrap())
        .collect();
    /* 95 kg is more than its pair but not a new top load. 90 × 8 and 95 × 6
     * are both exactly 114 kg. */
    assert!(matches!(results.as_slice(), [first, second]
        if first.result == Matched
            && matches!(first.reason, SetReason::E1rm { .. })
            && second.result == Matched));

    /* With both complete, 95 × 6 is more than its target of 92.5 × 6. The
     * prompt's table says matched; rule 7 came later and wins. */
    let last = [w(kg(90_00), 8), w(kg(100_00), 8)];
    let now = [w(kg(95_00), 6), w(kg(100_00), 8)];
    let first = feedback_for(&last, &now, Some(&s)).first().copied();
    let first = first.flatten().unwrap();
    assert_eq!(first.result, Beat);
    assert!(matches!(first.reason, SetReason::StepTarget { .. }));

    /* The verdict disagrees, and it is the judge: the volume fell. */
    let verdict = exercise_verdict(&VerdictInput {
        baseline: Some(&entry(&last)),
        current: &entry(&now),
        current_is_deload: false,
        scheme: Some(&s),
    });
    assert_eq!(verdict.unwrap().verdict, Verdict::Regressed);
}

#[test]
fn reaching_the_old_top_load_is_not_a_load_step() {
    let last = [w(kg(98_00), 8), w(kg(100_00), 8)];
    let now = feedback_for(&last, &[w(kg(100_00), 6)], Some(&six_to_eight()));
    let got = now.first().copied().flatten().unwrap();
    /* 124.13 → 120.00 kg. */
    assert_eq!(got.result, Below);
    assert!(matches!(got.reason, SetReason::E1rm { .. }));
}

/**
 * Decided by the owner after the review: a set that does what the app asked
 * for is never "below", even when the fewer reps lower its estimated 1RM.
 */
#[test]
fn reaching_a_step_target_beats_last_time() {
    let last = [w(kg(100_00), 8), w(kg(90_00), 8)];
    let scheme = six_to_eight();
    let second = |now: Spec| {
        let all = feedback_for(&last, &[w(kg(102_50), 6), now], Some(&scheme));
        all.get(1).copied().flatten().unwrap()
    };
    let target = SetReason::StepTarget {
        load: kg(92_50),
        reps: reps(6),
    };
    /* The target itself: 114.00 → 111.00 kg. */
    let hit = second(w(kg(92_50), 6));
    assert_eq!((hit.result, hit.reason), (Beat, target));
    /* More than it asks for is not less. */
    assert_eq!(second(w(kg(93_00), 6)).reason, target);
    /* A rep or 0.5 kg short is not there yet: the e1RM decides, as before. */
    for short in [w(kg(92_50), 5), w(kg(92_00), 6)] {
        let got = second(short);
        assert_eq!(got.result, Below, "{short:?}");
        assert!(matches!(got.reason, SetReason::E1rm { .. }), "{short:?}");
    }
    /* A rule that already says beat keeps its own reason. */
    let first = feedback_for(&last, &[w(kg(102_50), 6)], Some(&scheme));
    let first = first.first().copied().flatten().unwrap();
    assert!(matches!(first.reason, SetReason::LoadStep { .. }));
}

#[test]
fn a_step_target_past_the_rep_cap_can_still_be_reached() {
    let wide = scheme(13, 15, kg(2_50));
    let last = [w(kg(60_00), 15), w(kg(50_00), 15)];
    let now = [w(kg(62_50), 13), w(kg(52_50), 13)];
    for got in feedback_for(&last, &now, Some(&wide)) {
        assert_eq!(got.unwrap().result, Beat);
    }
}

#[test]
fn the_old_load_in_the_other_unit_is_not_a_small_step() {
    /* 220.46 lb is 100 kg, and within 0.5% of the 100.25 kg asked for. */
    let last = [w(kg(100_00), 8)];
    let now = [w(lb(220_46), 6)];
    let got = feedback_for(&last, &now, Some(&scheme(6, 8, kg(25))));
    assert_eq!(got.first().copied().flatten().unwrap().result, Below);
}

#[test]
fn a_step_target_goes_with_its_own_set() {
    /* The warm-up has no target, so the second set's is the first one. The
     * top set pairs first, though it was logged last. */
    let last = [
        (Warmup, kg(40_00), 10, None),
        (TopSet, kg(100_00), 8, None),
        w(kg(80_00), 8),
    ];
    let now = [w(kg(82_50), 6), (TopSet, kg(102_50), 6, None)];
    let got = feedback_for(&last, &now, Some(&six_to_eight()));
    let reason = got.first().copied().flatten().unwrap().reason;
    let expected = SetReason::StepTarget {
        load: kg(82_50),
        reps: reps(6),
    };
    assert_eq!(reason, expected);
}

#[test]
fn a_step_target_needs_every_set_complete_and_a_scheme() {
    let now = [w(kg(102_50), 6), w(kg(92_50), 6)];
    let second = |last: &[Spec], scheme: Option<&ProgressionScheme>| {
        let all = feedback_for(last, &now, scheme);
        all.get(1).copied().flatten().unwrap().result
    };
    /* Last time's first set stopped at 7, so nothing asked for 92.5 × 6. */
    let short = [w(kg(100_00), 7), w(kg(90_00), 8)];
    assert_eq!(second(&short, Some(&six_to_eight())), Below);
    let complete = [w(kg(100_00), 8), w(kg(90_00), 8)];
    assert_eq!(second(&complete, None), Below);
}

#[test]
fn a_later_top_set_moves_an_earlier_label() {
    let last = [
        (TopSet, kg(100_00), 6, None),
        w(kg(90_00), 8),
        w(kg(90_00), 8),
    ];
    let result = |now: &[Spec]| {
        feedback_for(&last, now, Some(&six_to_eight()))
            .into_iter()
            .map(|f| f.map(|f| f.result))
            .collect::<Vec<_>>()
    };
    /* Alone, 90 × 8 pairs with the top set: 114 against 120. */
    assert_eq!(result(&[w(kg(90_00), 8)]), [Some(Below)]);
    assert_eq!(
        result(&[w(kg(90_00), 8), (TopSet, kg(100_00), 6, None)]),
        [Some(Matched), Some(Matched)]
    );
}

#[test]
fn sets_that_are_never_compared_get_no_label() {
    let last = [w(kg(100_00), 8)];
    let now = [
        (Warmup, kg(60_00), 10, None),
        w(kg(100_00), 9),
        (Drop, kg(80_00), 10, None),
        (Backoff, kg(80_00), 10, None),
        w(kg(100_00), 8),
    ];
    let labelled: Vec<bool> = feedback_for(&last, &now, Some(&six_to_eight()))
        .iter()
        .map(Option::is_some)
        .collect();
    assert_eq!(labelled, [false, true, false, false, false]);

    let first_time = set_feedback(&VerdictInput {
        baseline: None,
        current: &entry(&last),
        current_is_deload: false,
        scheme: None,
    });
    assert_eq!(first_time, [None]);
}

/* ---- the property ------------------------------------------------------ */

fn any_load() -> impl Strategy<Value = Load> {
    prop_oneof![
        (0_u32..=900_00).prop_map(kg),
        (0_u32..=1_980_00).prop_map(lb)
    ]
}

fn any_effort() -> impl Strategy<Value = Option<Effort>> {
    prop_oneof![
        Just(None),
        (2_u8..=20).prop_map(rpe),
        (0_u8..=10).prop_map(|n| Some(Effort::Rir(Rir::new(n).unwrap()))),
    ]
}

fn any_set() -> impl Strategy<Value = Spec> {
    let types = vec![Warmup, Working, Working, TopSet, Failure, Drop, Backoff];
    (
        prop::sample::select(types),
        any_load(),
        1_u16..=20,
        any_effort(),
    )
}

/** Any range up to 1–20 and any step from 0.01 to 50 kg or 110 lb. */
fn any_scheme() -> impl Strategy<Value = ProgressionScheme> {
    let increment = prop_oneof![(1_u32..=50_00).prop_map(kg), (1_u32..=110_00).prop_map(lb)];
    (1_u16..=20, 0_u16..=10, increment)
        .prop_map(|(min, width, step)| scheme(min, min + width, step))
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn hitting_every_target_is_progress(
        mut last in prop::collection::vec(any_set(), 1..=6),
        scheme in any_scheme(),
        /* Otherwise a history where every set is complete is too rare. */
        complete in any::<bool>(),
    ) {
        if complete {
            for set in &mut last {
                set.2 = set.2.max(scheme.reps().max().get());
            }
        }
        let Some(target) = target_for(&last, Some(&scheme), false) else {
            let pairable = |s: &Spec| matches!(s.0, TopSet | Working | Failure);
            let heavy = |s: &Spec| s.1.mass().kilograms() + scheme.increment().mass().kilograms() > 999.0;
            prop_assert!(!last.iter().any(pairable) || last.iter().any(heavy));
            return Ok(());
        };
        /* The one documented exception: a step under the kg/lb tolerance that
         * also changes the unit of the heaviest set. */
        let heaviest = |loads: &mut dyn Iterator<Item = Load>| loads.max_by_key(|l| l.mass()).unwrap();
        let before = heaviest(&mut target.sets.iter().map(|s| s.last_load));
        let after = heaviest(&mut target.sets.iter().map(|s| s.load));
        let grew = after.mass().nanograms() - before.mass().nanograms();
        prop_assume!(target.kind == Hold || before.unit() == after.unit()
            || grew * 200 > after.mass().nanograms());

        let done: Vec<Spec> = target.sets.iter().map(|s| (s.set_type, s.load, s.reps.get(), None)).collect();
        let verdict = exercise_verdict(&VerdictInput {
            baseline: Some(&entry(&last)),
            current: &entry(&done),
            current_is_deload: false,
            scheme: Some(&scheme),
        }).unwrap();
        prop_assert_eq!(verdict.verdict, Verdict::Progressed, "{:?} then {:?}", last, done);
    }

    /** No set that does what was asked reads as worse, whatever the units. */
    #[test]
    fn hitting_a_target_is_never_below(
        mut last in prop::collection::vec(any_set(), 1..=6),
        scheme in any_scheme(),
        complete in any::<bool>(),
    ) {
        if complete {
            for set in &mut last {
                set.2 = set.2.max(scheme.reps().max().get());
            }
        }
        let Some(target) = target_for(&last, Some(&scheme), false) else {
            return Ok(());
        };
        let done: Vec<Spec> = target.sets.iter().map(|s| (s.set_type, s.load, s.reps.get(), None)).collect();
        for (set, got) in target.sets.iter().zip(feedback_for(&last, &done, Some(&scheme))) {
            let result = got.unwrap().result;
            let stays = target.kind == Hold && set.reps == set.last_reps;
            prop_assert_eq!(result, if stays { Matched } else { Beat }, "{:?} then {:?}", last, done);
        }
    }
}

#[test]
fn a_tiny_step_in_mixed_units_is_the_documented_exception() {
    let scheme = scheme(6, 8, kg(11));
    /* 220.46 lb is 1 g under 100 kg. Its step rounds up to 0.25 lb, so it
     * becomes the heaviest set, and kg against lb is within the tolerance. */
    let last = [w(kg(100_00), 8), w(lb(220_46), 8)];
    assert_target(&last, &scheme, Step, &[(kg(100_11), 6), (lb(220_71), 6)]);
    let done = [w(kg(100_11), 6), w(lb(220_71), 6)];
    let verdict = exercise_verdict(&VerdictInput {
        baseline: Some(&entry(&last)),
        current: &entry(&done),
        current_is_deload: false,
        scheme: Some(&scheme),
    });
    assert_eq!(verdict.unwrap().verdict, Verdict::Regressed);
}
