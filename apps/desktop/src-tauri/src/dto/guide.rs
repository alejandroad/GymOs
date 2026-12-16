/*!
 * The entry guide: last time, what to beat, and how each set compares
 * (DD-17).
 *
 * As with verdicts, the UI recomputes nothing. Every difference it shows
 * ("+1 rep") is worked out here, and turning the values into a sentence is
 * the UI's job.
 */

use gymos_domain::progression::{SetFeedback, SetReason, SetResult, Target, TargetKind, TargetSet};
use gymos_domain::{Load, Reps, SetId};
use gymos_engine::{EntryGuide, NextTargets};
use serde::Serialize;
use specta::Type;

use super::records::MedalledDto;
use super::sets::SetTypeDto;
use super::units::{LoadDto, WeightUnitDto};
use super::verdict::{BaselineDto, EffortTextDto, LoadTextDto, set_number};
use crate::format;

/** What guides the logging of one entry, from one snapshot. */
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct EntryGuideDto {
    /** The entry. */
    pub entry: String,
    /** What it is compared with, sets included, or `null` the first time. */
    pub baseline: Option<BaselineDto>,
    /** Whether the exercise has a progression scheme; targets need one. */
    pub has_scheme: bool,
    /** What to beat on each set, if there is a target. */
    pub target: Option<TargetDto>,
    /** The next set's target, for each type it can be logged as. */
    pub next: NextTargetsDto,
    /** How each logged set compares. Sets with nothing to compare are left out. */
    pub feedback: Vec<SetFeedbackDto>,
    /**
     * The medals and mentions this entry's sets would earn now, best first,
     * for the badges. `null` if the records couldn't be read: the card
     * works without them (PROMPT-8 §5.4).
     */
    pub medals: Option<Vec<MedalledDto>>,
}

impl From<&EntryGuide> for EntryGuideDto {
    fn from(guide: &EntryGuide) -> Self {
        Self {
            entry: guide.entry.to_string(),
            baseline: guide.baseline.as_ref().map(BaselineDto::from),
            has_scheme: guide.has_scheme,
            target: guide.target.as_ref().map(TargetDto::from),
            next: guide.next.into(),
            feedback: guide.feedback.iter().map(SetFeedbackDto::from).collect(),
            medals: guide
                .medals
                .as_ref()
                .map(|medals| medals.iter().map(MedalledDto::from).collect()),
        }
    }
}

/** Which rule produced a target. */
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum TargetKindDto {
    /** Every set reached the top of the range: more load, fewer reps. */
    Step,
    /** The same loads, with one more rep where the range isn't complete. */
    Hold,
}

/** A target for every set of last time that counts, and what explains it. */
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TargetDto {
    /** Which rule produced it. */
    pub kind: TargetKindDto,
    /** The bottom of the rep range. */
    pub min_reps: u32,
    /** The top of the rep range. */
    pub max_reps: u32,
    /** Whether hitting it brings every set to the top of the range. */
    pub completes_range: bool,
    /** One per set, in order. */
    pub sets: Vec<TargetSetDto>,
    /** The version of the target rules. */
    pub version: u32,
}

impl From<&Target> for TargetDto {
    fn from(target: &Target) -> Self {
        Self {
            kind: match target.kind {
                TargetKind::Step => TargetKindDto::Step,
                TargetKind::Hold => TargetKindDto::Hold,
            },
            min_reps: count(target.range.min()),
            max_reps: count(target.range.max()),
            completes_range: target.completes_range(),
            sets: target
                .sets
                .iter()
                .enumerate()
                .map(|(index, set)| TargetSetDto::new(index, set))
                .collect(),
            version: target.version,
        }
    }
}

/** What to aim for on one set, next to what it was last time. */
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TargetSetDto {
    /** The set, counting from 1 among the sets that are compared. */
    pub set_number: u32,
    /** The type last time's set had. */
    pub set_type: SetTypeDto,
    /** The load to use. */
    pub load: LoadDto,
    /** The reps to reach. */
    pub reps: u32,
    /** Last time's load. */
    pub last_load: LoadDto,
    /** Last time's reps. */
    pub last_reps: u32,
    /** Whether it aims for more reps than last time. */
    pub more_reps: bool,
    /** The load added, or `null` on a hold. */
    pub added: Option<LoadDto>,
}

impl TargetSetDto {
    fn new(index: usize, set: &TargetSet) -> Self {
        Self {
            set_number: set_number(index),
            set_type: set.set_type.into(),
            load: set.load.into(),
            reps: count(set.reps),
            last_load: set.last_load.into(),
            last_reps: count(set.last_reps),
            more_reps: set.reps > set.last_reps,
            added: set.added.map(LoadDto::from),
        }
    }
}

/**
 * The next set's target by the type it is logged as: a top set is compared
 * with last time's top set first. `null` when nothing is left to beat.
 */
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct NextTargetsDto {
    /** If the next set is a top set. */
    pub top_set: Option<NextTargetDto>,
    /** If it is a working set. */
    pub working: Option<NextTargetDto>,
    /** If it is taken to failure. */
    pub failure: Option<NextTargetDto>,
}

impl From<NextTargets> for NextTargetsDto {
    fn from(next: NextTargets) -> Self {
        let dto = |set: Option<TargetSet>| {
            set.map(|set| NextTargetDto {
                load: set.load.into(),
                reps: count(set.reps),
            })
        };
        Self {
            top_set: dto(next.top_set),
            working: dto(next.working),
            failure: dto(next.failure),
        }
    }
}

/** A set to aim for, in the values `log_set` takes. */
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct NextTargetDto {
    /** The load. */
    pub load: LoadDto,
    /** The reps. */
    pub reps: u32,
}

/** How a set compares with last time. */
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum SetResultDto {
    /** Better. */
    Beat,
    /** The same. */
    Matched,
    /** Less. Information, not a failure. */
    Below,
    /** The two sets can't be compared. */
    Incomparable,
}

/** One logged set compared with the set it pairs with. */
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SetFeedbackDto {
    /** The logged set's ID. */
    pub set: String,
    /** How it compares. */
    pub result: SetResultDto,
    /** What decided that. */
    pub reason: SetReasonDto,
}

impl From<&(SetId, SetFeedback)> for SetFeedbackDto {
    fn from((set, feedback): &(SetId, SetFeedback)) -> Self {
        Self {
            set: set.to_string(),
            result: match feedback.result {
                SetResult::Beat => SetResultDto::Beat,
                SetResult::Matched => SetResultDto::Matched,
                SetResult::Below => SetResultDto::Below,
                SetResult::Incomparable => SetResultDto::Incomparable,
            },
            reason: feedback.reason.into(),
        }
    }
}

/** What decided a label, with every number a sentence needs already worked out. */
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum SetReasonDto {
    /** Other reps at the same load. */
    Reps {
        /** Last time's reps. */
        before: u32,
        /** This time's reps. */
        after: u32,
        /** How many more or fewer, without a sign. */
        change: u32,
    },
    /** Another load for the same reps. */
    Load {
        /** Last time's load. */
        before: LoadTextDto,
        /** This time's load. */
        after: LoadTextDto,
        /** How much more or less, without a sign; `null` across units. */
        change: Option<LoadTextDto>,
    },
    /** The same work, rated both times. */
    Effort {
        /** Last time's effort. */
        before: EffortTextDto,
        /** This time's effort. */
        after: EffortTextDto,
    },
    /** The same work, not rated both times. */
    Same,
    /** A new top load within the scheme's rep range. */
    LoadStep {
        /** Last time's top load. */
        before: LoadTextDto,
        /** This time's load. */
        after: LoadTextDto,
    },
    /** Load and reps both changed, so the estimated 1RM decided. */
    E1rm {
        /** Last time's estimate, to two decimals. */
        before: String,
        /** This time's estimate, to two decimals. */
        after: String,
        /** The unit of both: this set's. */
        unit: WeightUnitDto,
    },
    /** It reached its step target, though no other rule calls it better. */
    StepTarget {
        /** The target's load. */
        load: LoadTextDto,
        /** The target's reps. */
        reps: u32,
    },
    /** A set above the rep cap has no estimated 1RM to compare. */
    AboveRepCap,
}

impl From<SetReason> for SetReasonDto {
    fn from(reason: SetReason) -> Self {
        match reason {
            SetReason::Reps { before, after } => Self::Reps {
                before: count(before),
                after: count(after),
                change: count(before).abs_diff(count(after)),
            },
            SetReason::Load { before, after } => Self::Load {
                before: before.into(),
                after: after.into(),
                change: load_change(before, after),
            },
            SetReason::Effort { before, after } => Self::Effort {
                before: before.into(),
                after: after.into(),
            },
            SetReason::Same => Self::Same,
            SetReason::LoadStep { before, after } => Self::LoadStep {
                before: before.into(),
                after: after.into(),
            },
            SetReason::E1rm { before, after } => {
                let unit = after.load().unit();
                Self::E1rm {
                    before: format::e1rm(before, unit),
                    after: format::e1rm(after, unit),
                    unit: unit.into(),
                }
            }
            SetReason::StepTarget { load, reps } => Self::StepTarget {
                load: load.into(),
                reps: count(reps),
            },
            SetReason::AboveRepCap => Self::AboveRepCap,
        }
    }
}

fn count(reps: Reps) -> u32 {
    u32::from(reps.get())
}

/** The distance between two loads entered in one unit. */
fn load_change(before: Load, after: Load) -> Option<LoadTextDto> {
    (before.unit() == after.unit()).then(|| LoadTextDto {
        value: format::hundredths(u128::from(before.hundredths().abs_diff(after.hundredths()))),
        unit: after.unit().into(),
    })
}
