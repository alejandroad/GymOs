/*!
 * Targets: what to beat on each set, from last time and the exercise's
 * scheme (product §1.3, DD-17).
 *
 * This is double progression, read off the same baseline as the verdict:
 *
 * 1. There is no target without a baseline, a scheme or a pairable baseline
 *    set, in a deload session, or for a mode other than weight × reps.
 * 2. **Step:** if every pairable set reached the top of the range, each one
 *    adds the increment and aims for the bottom of the range. If any new
 *    load would exceed [`Load::MAX`], there is no target at all.
 * 3. **Hold:** otherwise every set keeps its load. A set below the top of
 *    the range aims for one more rep; the others repeat their reps.
 *
 * A step in the other unit is converted and rounded to the nearest 0.25,
 * and never below 0.25: 5 lb on a set logged in kilograms is 2.25 kg.
 *
 * Hitting every target makes the verdict `Progressed`. There is one
 * exception, from the verdict's kg/lb tolerance: if last time mixed units
 * and the step is at most 0.5% of the new load, the heaviest set can change
 * unit. The verdict then takes the two loads for the same one, and since a
 * step drops reps, it reads as `Regressed`.
 */

use super::pairing::{is_pairable, pair_sets};
use super::scheme::{ProgressionScheme, RepRange};
use super::signals::WeightRepsSet;
use super::verdict::{VerdictInput, weight_reps_sets};
use crate::set::SetType;
use crate::units::{Load, Reps, WeightUnit};

/**
 * The version of the rules in this module, shown with the explanation.
 * Separate from [`ALGORITHM_VERSION`](crate::ALGORITHM_VERSION): a new
 * target rule doesn't change any verdict.
 */
pub const TARGET_VERSION: u32 = 1;

/** Which rule produced a target. */
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TargetKind {
    /** Every set reached the top of the range: more load, fewer reps. */
    Step,
    /** The same loads, with one more rep where the range isn't complete. */
    Hold,
}

/** What to aim for on one set, next to what it was last time. */
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TargetSet {
    /** The type last time's set had. */
    pub set_type: SetType,
    /** The load to use. */
    pub load: Load,
    /** The reps to reach. */
    pub reps: Reps,
    /** Last time's load. */
    pub last_load: Load,
    /** Last time's reps. */
    pub last_reps: Reps,
    /** The load added, in the unit of [`TargetSet::load`]. `None` on a hold. */
    pub added: Option<Load>,
}

/** A target for every pairable set of last time, with what explains it. */
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    /** Which rule produced it. */
    pub kind: TargetKind,
    /** The scheme's rep range. */
    pub range: RepRange,
    /** One target per pairable baseline set, in performed order. */
    pub sets: Vec<TargetSet>,
    /** The rules version this was computed with. */
    pub version: u32,
}

impl Target {
    /** Whether hitting this target brings every set to the top of the range. */
    pub fn completes_range(&self) -> bool {
        self.sets.iter().all(|set| set.reps >= self.range.max())
    }

    /**
     * The target of the next set, if it is logged as `set_type` after sets of
     * the types in `logged`. Sets pair as they do for the verdict, so a top
     * set takes last time's top set first. `None` when nothing is left to
     * pair with.
     */
    pub fn next(&self, logged: &[SetType], set_type: SetType) -> Option<&TargetSet> {
        let last: Vec<SetType> = self.sets.iter().map(|s| s.set_type).collect();
        let mut current = logged.to_vec();
        current.push(set_type);
        let pair = pair_sets(&last, &current)
            .pairs
            .into_iter()
            .find(|pair| pair.current == logged.len())?;
        self.sets.get(pair.baseline)
    }
}

/**
 * The target for an exercise, or `None` if rule 1 says there is none. Takes
 * the verdict's input, so both read the same baseline and scheme. The sets
 * already logged don't matter here.
 */
pub fn target(input: &VerdictInput<'_>) -> Option<Target> {
    let scheme = input.scheme.filter(|_| !input.current_is_deload)?;
    let last: Vec<WeightRepsSet> = weight_reps_sets(input.baseline?)
        .ok()?
        .into_iter()
        .filter(|set| is_pairable(set.set_type))
        .collect();
    if last.is_empty() {
        return None;
    }
    let range = scheme.reps();
    let complete = last.iter().all(|set| set.reps >= range.max());
    let aim = |set: &WeightRepsSet| {
        if complete {
            step(set, scheme)
        } else {
            hold(set, range)
        }
    };
    Some(Target {
        kind: if complete {
            TargetKind::Step
        } else {
            TargetKind::Hold
        },
        range,
        sets: last.iter().map(aim).collect::<Option<_>>()?,
        version: TARGET_VERSION,
    })
}

/** The increment on top of last time's load, for the bottom of the range. */
fn step(set: &WeightRepsSet, scheme: &ProgressionScheme) -> Option<TargetSet> {
    let unit = set.load.unit();
    let added = increment_in(scheme.increment(), unit)?;
    let hundredths = set.load.hundredths().checked_add(added.hundredths())?;
    Some(TargetSet {
        set_type: set.set_type,
        load: Load::new(hundredths, unit).ok()?,
        reps: scheme.reps().min(),
        last_load: set.load,
        last_reps: set.reps,
        added: Some(added),
    })
}

/** The same load, with one more rep below the top of the range. */
fn hold(set: &WeightRepsSet, range: RepRange) -> Option<TargetSet> {
    let reps = if set.reps < range.max() {
        Reps::new(set.reps.get() + 1).ok()?
    } else {
        set.reps
    };
    Some(TargetSet {
        set_type: set.set_type,
        load: set.load,
        reps,
        last_load: set.load,
        last_reps: set.reps,
        added: None,
    })
}

/** A quarter of a unit, in hundredths: the smallest step worth loading. */
const QUARTER: u32 = 25;

/** The increment in `unit`: as written, or rounded to the nearest quarter. */
fn increment_in(increment: Load, unit: WeightUnit) -> Option<Load> {
    if increment.unit() == unit {
        return Some(increment);
    }
    let quarter = Load::new(QUARTER, unit).ok()?.mass().nanograms();
    let quarters = (increment.mass().nanograms() + quarter / 2) / quarter;
    let hundredths = u32::try_from(quarters.max(1)).ok()?.checked_mul(QUARTER)?;
    Load::new(hundredths, unit).ok()
}
