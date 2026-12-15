/*!
 * Session verdicts, as the verdict panel renders them (§6.4, DD-13).
 *
 * The UI recomputes nothing: every signal carries its before and after
 * values already formatted (by `crate::format`), plus its direction and,
 * where it applies, its 1-based set number. Turning a signal into a
 * sentence is the UI's job; the numbers in that sentence come from here.
 */

use gymos_domain::progression::{
    Direction, ExerciseVerdict, SessionVerdict, Signal, Skipped, Verdict,
};
use gymos_domain::{Effort, Load, WeightUnit};
use gymos_engine::{Baseline, BaselineRule, EntryOutcome, EntryVerdict, SessionVerdicts};
use serde::Serialize;
use specta::Type;

use super::session::SessionEntryDto;
use super::time::TimestampDto;
use super::units::{TrackingModeDto, WeightUnitDto};
use crate::format;

/** The verdicts for every entry of one session. */
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SessionVerdictsDto {
    /** The session. */
    pub session: String,
    /** One result per entry, in the session's order. */
    pub entries: Vec<EntryVerdictDto>,
    /** How many entries got each verdict ("4 of 6 progressed"). */
    pub tally: TallyDto,
}

impl From<&SessionVerdicts> for SessionVerdictsDto {
    fn from(verdicts: &SessionVerdicts) -> Self {
        Self {
            session: verdicts.session.to_string(),
            entries: verdicts.entries.iter().map(EntryVerdictDto::from).collect(),
            tally: verdicts.tally.into(),
        }
    }
}

/** The counts of a session's verdicts. Entries in a mode without rules are not counted. */
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TallyDto {
    /** Exercises that progressed. */
    pub progressed: u16,
    /** Exercises that matched last time. */
    pub matched: u16,
    /** Exercises that regressed. */
    pub regressed: u16,
    /** Exercises with nothing to compare. */
    pub insufficient: u16,
    /** Exercises in a deload session. */
    pub deload: u16,
}

impl From<SessionVerdict> for TallyDto {
    fn from(tally: SessionVerdict) -> Self {
        Self {
            progressed: tally.progressed,
            matched: tally.matched,
            regressed: tally.regressed,
            insufficient: tally.insufficient,
            deload: tally.deload,
        }
    }
}

/** The result for one entry. */
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct EntryVerdictDto {
    /** The entry. */
    pub entry: String,
    /** The exercise performed. */
    pub exercise: String,
    /** What it was compared with, or `null` if nothing earlier qualified. */
    pub baseline: Option<BaselineDto>,
    /** The verdict, or why there is none. */
    pub outcome: EntryOutcomeDto,
}

impl From<&EntryVerdict> for EntryVerdictDto {
    fn from(entry: &EntryVerdict) -> Self {
        Self {
            entry: entry.entry.to_string(),
            exercise: entry.exercise.to_string(),
            baseline: entry.baseline.as_ref().map(BaselineDto::from),
            outcome: (&entry.outcome).into(),
        }
    }
}

/** The earlier entry an exercise was compared with ("last time"). */
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BaselineDto {
    /** The baseline session. */
    pub session: String,
    /** When it started. */
    pub started_at: TimestampDto,
    /** Which rule chose it. */
    pub rule: BaselineRuleDto,
    /** The baseline entry, with its sets. */
    pub entry: SessionEntryDto,
}

impl From<&Baseline> for BaselineDto {
    fn from(baseline: &Baseline) -> Self {
        Self {
            session: baseline.session.to_string(),
            started_at: baseline.started_at.into(),
            rule: baseline.rule.into(),
            entry: (&baseline.entry).into(),
        }
    }
}

/** Which "last time" rule chose the baseline (DD-15). */
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum BaselineRuleDto {
    /** The most recent session from the same template. */
    SameTemplate {
        /** The template. */
        template: String,
    },
    /** The most recent session with the same exercise. */
    SameExercise,
}

impl From<BaselineRule> for BaselineRuleDto {
    fn from(rule: BaselineRule) -> Self {
        match rule {
            BaselineRule::SameTemplate(template) => Self::SameTemplate {
                template: template.to_string(),
            },
            BaselineRule::SameExercise => Self::SameExercise,
        }
    }
}

/** Whether an entry got a verdict. */
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum EntryOutcomeDto {
    /** The verdict, with every signal that explains it. */
    Verdict {
        /** The outcome. */
        verdict: VerdictDto,
        /** Whether this counts as progressive overload: exactly `progressed`. */
        progressive_overload: bool,
        /** Every signal that fired, strongest kind first. */
        signals: Vec<SignalDto>,
        /** Rules that couldn't be evaluated, shown so the explanation stays honest. */
        skipped: Vec<SkippedDto>,
        /** The rules version this was computed with. */
        algorithm_version: u32,
    },
    /** Overload rules don't exist for this tracking mode yet. */
    Unsupported {
        /** The entry's tracking mode. */
        mode: TrackingModeDto,
    },
}

impl From<&EntryOutcome> for EntryOutcomeDto {
    fn from(outcome: &EntryOutcome) -> Self {
        match outcome {
            EntryOutcome::Verdict(verdict) => verdict.into(),
            EntryOutcome::Unsupported(mode) => Self::Unsupported {
                mode: (*mode).into(),
            },
        }
    }
}

impl From<&ExerciseVerdict> for EntryOutcomeDto {
    fn from(verdict: &ExerciseVerdict) -> Self {
        Self::Verdict {
            verdict: verdict.verdict.into(),
            progressive_overload: verdict.is_progressive_overload(),
            signals: verdict.signals.iter().map(SignalDto::from).collect(),
            skipped: verdict.skipped.iter().map(|&s| s.into()).collect(),
            algorithm_version: verdict.algorithm_version,
        }
    }
}

/** One exercise's verdict (DD-13). */
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum VerdictDto {
    /** At least one signal improved. */
    Progressed,
    /** Nothing changed. */
    Matched,
    /** Nothing improved and something got worse. */
    Regressed,
    /** Nothing to compare: a first session, or no counted sets. */
    InsufficientData,
    /** The session is a deload. */
    Deload,
}

impl From<Verdict> for VerdictDto {
    fn from(verdict: Verdict) -> Self {
        match verdict {
            Verdict::Progressed => Self::Progressed,
            Verdict::Matched => Self::Matched,
            Verdict::Regressed => Self::Regressed,
            Verdict::InsufficientData => Self::InsufficientData,
            Verdict::Deload => Self::Deload,
        }
    }
}

/** A rule that couldn't be evaluated. */
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum SkippedDto {
    /** The e1RM wasn't compared: one side's counted sets are all above 12 reps. */
    E1rmAboveRepCap,
}

impl From<Skipped> for SkippedDto {
    fn from(skipped: Skipped) -> Self {
        match skipped {
            Skipped::E1rmAboveRepCap => Self::E1rmAboveRepCap,
        }
    }
}

/** Which way a signal moved. */
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum DirectionDto {
    /** Better than last time. */
    Up,
    /** Worse than last time. */
    Down,
}

impl From<Direction> for DirectionDto {
    fn from(direction: Direction) -> Self {
        match direction {
            Direction::Up => Self::Up,
            Direction::Down => Self::Down,
        }
    }
}

/** A load as entered, formatted: `{ value: "102.5", unit: "kg" }`. */
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LoadTextDto {
    /** The entered value, trailing zeros dropped. */
    pub value: String,
    /** The entered unit. */
    pub unit: WeightUnitDto,
}

impl From<Load> for LoadTextDto {
    fn from(load: Load) -> Self {
        Self {
            value: format::hundredths(u128::from(load.hundredths())),
            unit: load.unit().into(),
        }
    }
}

/** An effort, formatted: `{ scale: "rpe", value: "8.5" }`. */
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct EffortTextDto {
    /** Which scale. */
    pub scale: EffortScaleDto,
    /** The value on that scale. */
    pub value: String,
}

/** RPE or RIR. */
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum EffortScaleDto {
    /** Rate of perceived exertion, 1–10. */
    Rpe,
    /** Reps in reserve. */
    Rir,
}

impl From<Effort> for EffortTextDto {
    fn from(effort: Effort) -> Self {
        match effort {
            Effort::Rpe(rpe) => Self {
                scale: EffortScaleDto::Rpe,
                value: format::rpe(rpe.half_points()),
            },
            Effort::Rir(rir) => Self {
                scale: EffortScaleDto::Rir,
                value: rir.get().to_string(),
            },
        }
    }
}

/**
 * One change since last time, strongest kind first (DD-13). Every before
 * and after value is already formatted; `setNumber` is 1-based.
 */
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum SignalDto {
    /**
     * The best set's estimated 1RM, to two decimals, both in the unit of
     * this session's best set.
     */
    E1rm {
        /** Which way it moved. */
        direction: DirectionDto,
        /** Last time's best e1RM. */
        before: String,
        /** This time's best e1RM. */
        after: String,
        /** The unit both values are in. */
        unit: WeightUnitDto,
    },
    /** Double progression: the top load went up within the rep range. Always up. */
    LoadStep {
        /** Always `up`. */
        direction: DirectionDto,
        /** Last time's top load. */
        before: LoadTextDto,
        /** This time's top load. */
        after: LoadTextDto,
        /** The fewest reps done at the new top load. */
        reps: String,
    },
    /** A paired set did the same reps with a different load. */
    LoadAtReps {
        /** Which way the load moved. */
        direction: DirectionDto,
        /** The set, counting from 1 among pairable sets. */
        set_number: u32,
        /** The reps both sets did. */
        reps: String,
        /** Last time's load. */
        before: LoadTextDto,
        /** This time's load. */
        after: LoadTextDto,
    },
    /** A paired set did different reps at the same load. */
    RepsAtLoad {
        /** Which way the reps moved. */
        direction: DirectionDto,
        /** The set, counting from 1 among pairable sets. */
        set_number: u32,
        /** The load. */
        load: LoadTextDto,
        /** Last time's reps. */
        before: String,
        /** This time's reps. */
        after: String,
    },
    /** More or fewer working sets, every paired set unchanged. */
    WorkingSets {
        /** Which way the count moved. */
        direction: DirectionDto,
        /** Last time's count. */
        before: String,
        /** This time's count. */
        after: String,
    },
    /** Σ load × reps over counted sets, in kg·reps, to at most two decimals. */
    VolumeLoad {
        /** Which way it moved. */
        direction: DirectionDto,
        /** Last time's volume. */
        before: String,
        /** This time's volume. */
        after: String,
    },
    /** The same load and reps on a paired set, at a different effort. */
    Effort {
        /** Up when it felt easier. */
        direction: DirectionDto,
        /** The set, counting from 1 among pairable sets. */
        set_number: u32,
        /** Last time's effort. */
        before: EffortTextDto,
        /** This time's effort. */
        after: EffortTextDto,
    },
}

/** A 0-based set index as the 1-based number the UI shows. */
pub(super) fn set_number(index: usize) -> u32 {
    u32::try_from(index.saturating_add(1)).unwrap_or(u32::MAX)
}

impl From<&Signal> for SignalDto {
    fn from(signal: &Signal) -> Self {
        match *signal {
            Signal::E1rm {
                direction,
                before,
                after,
            } => {
                let unit: WeightUnit = after.load().unit();
                Self::E1rm {
                    direction: direction.into(),
                    before: format::e1rm(before, unit),
                    after: format::e1rm(after, unit),
                    unit: unit.into(),
                }
            }
            Signal::LoadStep {
                before,
                after,
                reps,
            } => Self::LoadStep {
                direction: signal.direction().into(),
                before: before.into(),
                after: after.into(),
                reps: reps.get().to_string(),
            },
            Signal::LoadAtReps {
                direction,
                set_index,
                reps,
                before,
                after,
            } => Self::LoadAtReps {
                direction: direction.into(),
                set_number: set_number(set_index),
                reps: reps.get().to_string(),
                before: before.into(),
                after: after.into(),
            },
            Signal::RepsAtLoad {
                direction,
                set_index,
                load,
                before,
                after,
            } => Self::RepsAtLoad {
                direction: direction.into(),
                set_number: set_number(set_index),
                load: load.into(),
                before: before.get().to_string(),
                after: after.get().to_string(),
            },
            Signal::WorkingSets {
                direction,
                before,
                after,
            } => Self::WorkingSets {
                direction: direction.into(),
                before: before.to_string(),
                after: after.to_string(),
            },
            Signal::VolumeLoad {
                direction,
                before,
                after,
            } => Self::VolumeLoad {
                direction: direction.into(),
                before: format::volume(before),
                after: format::volume(after),
            },
            Signal::Effort {
                direction,
                set_index,
                before,
                after,
            } => Self::Effort {
                direction: direction.into(),
                set_number: set_number(set_index),
                before: before.into(),
                after: after.into(),
            },
        }
    }
}
