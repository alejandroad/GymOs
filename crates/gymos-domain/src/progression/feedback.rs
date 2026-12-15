/*!
 * Feedback on one set as it is logged: beat, matched or below last time
 * (product §1.3, DD-17).
 *
 * Each pairable set is compared with the baseline set that
 * [`pair_sets`] gives it. Loads compare as everywhere else, so 100 kg and
 * 220.46 lb are the same load. The first rule that matches wins:
 *
 * 1. Same load, different reps: more is **beat**, fewer is **below**.
 * 2. Same reps, different load: more is **beat**, less is **below**.
 * 3. Same load and reps, both rated: easier is **beat**, harder is
 *    **below**, the same is **matched**.
 * 4. Same load and reps, not both rated: **matched**.
 * 5. A load above all of last time's, for at least the scheme's minimum
 *    reps: **beat**, a load step.
 * 6. Anything else goes by exact e1RM: higher is **beat**, equal is
 *    **matched**, lower is **below**. If either set is above the rep cap,
 *    the two **can't be compared**.
 * 7. Whatever rules 1 to 6 say, a set that reaches the load and the reps of
 *    its step target is **beat**. A step trades reps for load, which can
 *    lower the e1RM of a set that did exactly what it was asked to.
 *
 * A label and the exercise's verdict can disagree: a label reads one set,
 * and the verdict reads them all together. The verdict is the judge. Labels
 * can also move, because a later top set can pair with the set an earlier
 * one was compared with. So they are computed on each read, never stored.
 */

use core::cmp::Ordering;

use super::compare::compare_loads;
use super::e1rm::E1rm;
use super::pairing::{is_pairable, pair_sets};
use super::scheme::ProgressionScheme;
use super::signals::{WeightRepsSet, difficulty, top_pairable_load};
use super::target::{TargetKind, TargetSet, target};
use super::verdict::{VerdictInput, weight_reps_sets};
use crate::effort::Effort;
use crate::units::{Load, Reps};

/** How a set compares with last time. */
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SetResult {
    /** Better than last time. */
    Beat,
    /** The same as last time. */
    Matched,
    /** Less than last time. Information, not a failure. */
    Below,
    /** The two sets can't be compared. */
    Incomparable,
}

/** What decided a [`SetResult`], with the values to say so. */
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SetReason {
    /** Other reps at the same load (rule 1). */
    Reps {
        /** Last time's reps. */
        before: Reps,
        /** This time's reps. */
        after: Reps,
    },
    /** Another load for the same reps (rule 2). */
    Load {
        /** Last time's load. */
        before: Load,
        /** This time's load. */
        after: Load,
    },
    /** The same work, rated both times (rule 3). */
    Effort {
        /** Last time's effort. */
        before: Effort,
        /** This time's effort. */
        after: Effort,
    },
    /** The same work, not rated both times (rule 4). */
    Same,
    /** A new top load within the scheme's range (rule 5). */
    LoadStep {
        /** Last time's top load. */
        before: Load,
        /** This time's load. */
        after: Load,
    },
    /** Load and reps both changed, so the estimated 1RM decided (rule 6). */
    E1rm {
        /** Last time's e1RM. */
        before: E1rm,
        /** This time's e1RM. */
        after: E1rm,
    },
    /** It reached its step target, though no rule calls it better (rule 7). */
    StepTarget {
        /** The target's load. */
        load: Load,
        /** The target's reps. */
        reps: Reps,
    },
    /** A set above the rep cap has no e1RM to compare (rule 6). */
    AboveRepCap,
}

/** One set compared with the set it pairs with. */
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SetFeedback {
    /** How it compares. */
    pub result: SetResult,
    /** What decided that. */
    pub reason: SetReason,
}

/**
 * Feedback for every set of the current entry, in order. `None` for a set
 * with nothing to compare with: no pair, a warm-up, a drop or a back-off.
 * A mode without rules gets no feedback at all.
 *
 * This doesn't look at deloads: the entry guide asks for no feedback in one,
 * because it is meant to be lighter.
 */
pub fn set_feedback(input: &VerdictInput<'_>) -> Vec<Option<SetFeedback>> {
    let mut feedback = vec![None; input.current.sets().len()];
    let (Some(baseline), Ok(current)) = (input.baseline, weight_reps_sets(input.current)) else {
        return feedback;
    };
    let Ok(baseline) = weight_reps_sets(baseline) else {
        return feedback;
    };
    let types = |sets: &[WeightRepsSet]| sets.iter().map(|s| s.set_type).collect::<Vec<_>>();
    let top = top_pairable_load(&baseline);
    let steps = target(input).filter(|t| t.kind == TargetKind::Step);
    /* Targets are listed for the pairable sets only. */
    let step_for = |baseline_set: usize| {
        let before = baseline.iter().take(baseline_set);
        let nth = before.filter(|s| is_pairable(s.set_type)).count();
        steps.as_ref()?.sets.get(nth)
    };
    for pair in pair_sets(&types(&baseline), &types(&current)).pairs {
        if let (Some(before), Some(after), Some(slot)) = (
            baseline.get(pair.baseline),
            current.get(pair.current),
            feedback.get_mut(pair.current),
        ) {
            let compared = compare(before, after, top, input.scheme);
            *slot = Some(match compared.result {
                SetResult::Beat => compared,
                SetResult::Matched | SetResult::Below | SetResult::Incomparable => {
                    reached(after, step_for(pair.baseline)).unwrap_or(compared)
                }
            });
        }
    }
    feedback
}

/** Rules 1 to 6, in order. `top` is last time's top pairable load. */
fn compare(
    before: &WeightRepsSet,
    after: &WeightRepsSet,
    top: Option<Load>,
    scheme: Option<&ProgressionScheme>,
) -> SetFeedback {
    let of = |ordering: Ordering, reason| SetFeedback {
        result: match ordering {
            Ordering::Greater => SetResult::Beat,
            Ordering::Equal => SetResult::Matched,
            Ordering::Less => SetResult::Below,
        },
        reason,
    };
    let load = compare_loads(after.load, before.load);
    let reps = after.reps.cmp(&before.reps);
    match (load, reps) {
        (Ordering::Equal, Ordering::Equal) => match (before.effort, after.effort) {
            /* Easier is better, so the order is the other way round. */
            (Some(was), Some(now)) => of(
                difficulty(was).cmp(&difficulty(now)),
                SetReason::Effort {
                    before: was,
                    after: now,
                },
            ),
            (Some(_) | None, None) | (None, Some(_)) => of(Ordering::Equal, SetReason::Same),
        },
        (Ordering::Equal, _) => of(
            reps,
            SetReason::Reps {
                before: before.reps,
                after: after.reps,
            },
        ),
        (_, Ordering::Equal) => of(
            load,
            SetReason::Load {
                before: before.load,
                after: after.load,
            },
        ),
        (_, _) => load_step(after, top, scheme).unwrap_or_else(|| {
            let e1rm = |set: &WeightRepsSet| E1rm::of_set(set.load, set.reps, set.effort);
            match (e1rm(before), e1rm(after)) {
                (Some(before), Some(after)) => {
                    of(after.cmp_exact(before), SetReason::E1rm { before, after })
                }
                (Some(_) | None, None) | (None, Some(_)) => SetFeedback {
                    result: SetResult::Incomparable,
                    reason: SetReason::AboveRepCap,
                },
            }
        }),
    }
}

/**
 * Rule 7: the set did what its step target asks, or more. The loads compare
 * exactly: with the kg/lb tolerance, last time's load in the other unit could
 * pass for a small step.
 */
fn reached(after: &WeightRepsSet, step: Option<&TargetSet>) -> Option<SetFeedback> {
    step.filter(|step| after.load.mass() >= step.load.mass() && after.reps >= step.reps)
        .map(|step| SetFeedback {
            result: SetResult::Beat,
            reason: SetReason::StepTarget {
                load: step.load,
                reps: step.reps,
            },
        })
}

/** Rule 5: more than all of last time's loads, within the scheme's range. */
fn load_step(
    after: &WeightRepsSet,
    top: Option<Load>,
    scheme: Option<&ProgressionScheme>,
) -> Option<SetFeedback> {
    let (top, scheme) = (top?, scheme?);
    (compare_loads(after.load, top) == Ordering::Greater && after.reps >= scheme.reps().min())
        .then_some(SetFeedback {
            result: SetResult::Beat,
            reason: SetReason::LoadStep {
                before: top,
                after: after.load,
            },
        })
}
