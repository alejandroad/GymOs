/*!
 * Sets: what was measured (one variant per tracking mode), the set type,
 * and RPE or RIR.
 *
 * Counts cross as `u32` even where the domain stores less (reps are
 * `u16`, RPE `u8`), so an out-of-range number reaches the domain's own
 * check and comes back as `INVALID_INPUT` naming the field.
 */

use gymos_domain::{
    Distance, DurationSecs, Effort, Load, LoggedSet, Note, Reps, Rir, Rpe, SetMetrics, SetType,
};
use serde::{Deserialize, Serialize};
use specta::Type;

use super::Invalid;
use super::units::LoadDto;

/** The role a set played. */
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum SetTypeDto {
    /** Preparation; not counted in verdicts. */
    Warmup,
    /** A normal working set. */
    Working,
    /** Reduced load straight after a working set. */
    Drop,
    /** Taken to muscular failure. */
    Failure,
    /** The heaviest set of the exercise. */
    TopSet,
    /** A lighter set after the top set. */
    Backoff,
}

impl From<SetType> for SetTypeDto {
    fn from(set_type: SetType) -> Self {
        match set_type {
            SetType::Warmup => Self::Warmup,
            SetType::Working => Self::Working,
            SetType::Drop => Self::Drop,
            SetType::Failure => Self::Failure,
            SetType::TopSet => Self::TopSet,
            SetType::Backoff => Self::Backoff,
        }
    }
}

impl From<SetTypeDto> for SetType {
    fn from(set_type: SetTypeDto) -> Self {
        match set_type {
            SetTypeDto::Warmup => Self::Warmup,
            SetTypeDto::Working => Self::Working,
            SetTypeDto::Drop => Self::Drop,
            SetTypeDto::Failure => Self::Failure,
            SetTypeDto::TopSet => Self::TopSet,
            SetTypeDto::Backoff => Self::Backoff,
        }
    }
}

/** What was measured in a set, tagged by tracking mode. */
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(
    tag = "mode",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum SetMetricsDto {
    /** Load × reps. */
    WeightReps {
        /** The load lifted. */
        load: LoadDto,
        /** Reps completed, 1–1000. */
        reps: u32,
    },
    /** Reps at body weight. */
    BodyweightReps {
        /** Reps completed, 1–1000. */
        reps: u32,
    },
    /** Reps at body weight plus an added load. */
    WeightedBodyweight {
        /** Load added on top of body weight. */
        added: LoadDto,
        /** Reps completed, 1–1000. */
        reps: u32,
    },
    /** Reps at body weight minus assistance. */
    AssistedBodyweight {
        /** Load the assistance took off. */
        assistance: LoadDto,
        /** Reps completed, 1–1000. */
        reps: u32,
    },
    /** A timed hold. */
    Duration {
        /** How long, in seconds (1 s to 24 h). */
        seconds: u32,
        /** Extra load, if any. */
        load: Option<LoadDto>,
    },
    /** A distance covered under load. */
    DistanceLoad {
        /** Distance in millimetres (1 mm to 1000 km). */
        millimetres: u32,
        /** Load carried or pushed. */
        load: LoadDto,
        /** Time taken in seconds, if recorded. */
        seconds: Option<u32>,
    },
    /** Reps with no load. */
    RepsOnly {
        /** Reps completed, 1–1000. */
        reps: u32,
    },
    /** Reps within a time window. */
    TimeReps {
        /** Reps completed, 1–1000. */
        reps: u32,
        /** The window in seconds. */
        seconds: u32,
    },
}

impl From<SetMetrics> for SetMetricsDto {
    fn from(metrics: SetMetrics) -> Self {
        let reps = |r: Reps| u32::from(r.get());
        match metrics {
            SetMetrics::WeightReps { load, reps: r } => Self::WeightReps {
                load: load.into(),
                reps: reps(r),
            },
            SetMetrics::BodyweightReps { reps: r } => Self::BodyweightReps { reps: reps(r) },
            SetMetrics::WeightedBodyweight { added, reps: r } => Self::WeightedBodyweight {
                added: added.into(),
                reps: reps(r),
            },
            SetMetrics::AssistedBodyweight {
                assistance,
                reps: r,
            } => Self::AssistedBodyweight {
                assistance: assistance.into(),
                reps: reps(r),
            },
            SetMetrics::Duration { duration, load } => Self::Duration {
                seconds: duration.get(),
                load: load.map(LoadDto::from),
            },
            SetMetrics::DistanceLoad {
                distance,
                load,
                duration,
            } => Self::DistanceLoad {
                millimetres: distance.millimetres(),
                load: load.into(),
                seconds: duration.map(DurationSecs::get),
            },
            SetMetrics::RepsOnly { reps: r } => Self::RepsOnly { reps: reps(r) },
            SetMetrics::TimeReps { reps: r, duration } => Self::TimeReps {
                reps: reps(r),
                seconds: duration.get(),
            },
        }
    }
}

fn reps(raw: u32) -> Result<Reps, Invalid> {
    let narrow = u16::try_from(raw).map_err(|e| Invalid::new("reps", e))?;
    Reps::new(narrow).map_err(|e| Invalid::new("reps", e))
}

fn seconds(raw: u32) -> Result<DurationSecs, Invalid> {
    DurationSecs::new(raw).map_err(|e| Invalid::new("seconds", e))
}

fn load(dto: LoadDto, field: &str) -> Result<Load, Invalid> {
    Load::try_from(dto).map_err(|e| e.within(field))
}

impl TryFrom<SetMetricsDto> for SetMetrics {
    type Error = Invalid;

    fn try_from(dto: SetMetricsDto) -> Result<Self, Invalid> {
        Ok(match dto {
            SetMetricsDto::WeightReps { load: l, reps: r } => Self::WeightReps {
                load: load(l, "load")?,
                reps: reps(r)?,
            },
            SetMetricsDto::BodyweightReps { reps: r } => Self::BodyweightReps { reps: reps(r)? },
            SetMetricsDto::WeightedBodyweight { added, reps: r } => Self::WeightedBodyweight {
                added: load(added, "added")?,
                reps: reps(r)?,
            },
            SetMetricsDto::AssistedBodyweight {
                assistance,
                reps: r,
            } => Self::AssistedBodyweight {
                assistance: load(assistance, "assistance")?,
                reps: reps(r)?,
            },
            SetMetricsDto::Duration {
                seconds: s,
                load: l,
            } => Self::Duration {
                duration: seconds(s)?,
                load: l.map(|l| load(l, "load")).transpose()?,
            },
            SetMetricsDto::DistanceLoad {
                millimetres,
                load: l,
                seconds: s,
            } => Self::DistanceLoad {
                distance: Distance::from_millimetres(millimetres)
                    .map_err(|e| Invalid::new("millimetres", e))?,
                load: load(l, "load")?,
                duration: s.map(seconds).transpose()?,
            },
            SetMetricsDto::RepsOnly { reps: r } => Self::RepsOnly { reps: reps(r)? },
            SetMetricsDto::TimeReps {
                reps: r,
                seconds: s,
            } => Self::TimeReps {
                reps: reps(r)?,
                duration: seconds(s)?,
            },
        })
    }
}

/** RPE or RIR, tagged by scale. */
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(
    tag = "scale",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum EffortDto {
    /** RPE in half-points: RPE 8.5 is `17`, so 2–20. */
    Rpe {
        /** The RPE times two. */
        half_points: u32,
    },
    /** Reps in reserve, 0–10. */
    Rir {
        /** Reps left in the tank. */
        reps: u32,
    },
}

impl From<Effort> for EffortDto {
    fn from(effort: Effort) -> Self {
        match effort {
            Effort::Rpe(rpe) => Self::Rpe {
                half_points: u32::from(rpe.half_points()),
            },
            Effort::Rir(rir) => Self::Rir {
                reps: u32::from(rir.get()),
            },
        }
    }
}

impl TryFrom<EffortDto> for Effort {
    type Error = Invalid;

    fn try_from(dto: EffortDto) -> Result<Self, Invalid> {
        match dto {
            EffortDto::Rpe { half_points } => {
                let narrow =
                    u8::try_from(half_points).map_err(|e| Invalid::new("halfPoints", e))?;
                Rpe::from_half_points(narrow)
                    .map(Self::Rpe)
                    .map_err(|e| Invalid::new("halfPoints", e))
            }
            EffortDto::Rir { reps } => {
                let narrow = u8::try_from(reps).map_err(|e| Invalid::new("reps", e))?;
                Rir::new(narrow)
                    .map(Self::Rir)
                    .map_err(|e| Invalid::new("reps", e))
            }
        }
    }
}

/** A set's complete values, to log a new set or to correct one (C-3). */
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NewSetDto {
    /** The role the set played. */
    pub set_type: SetTypeDto,
    /** What was measured; must match the exercise's tracking mode. */
    pub metrics: SetMetricsDto,
    /** RPE or RIR, if recorded. */
    pub effort: Option<EffortDto>,
    /** A note, up to 2000 characters. */
    pub note: Option<String>,
}

/** The domain values of a [`NewSetDto`], ready for a `LogSet` or `EditSet` command. */
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewSet {
    /** The role the set played. */
    pub set_type: SetType,
    /** What was measured. */
    pub metrics: SetMetrics,
    /** RPE or RIR. */
    pub effort: Option<Effort>,
    /** The note. */
    pub note: Option<Note>,
}

impl TryFrom<NewSetDto> for NewSet {
    type Error = Invalid;

    fn try_from(dto: NewSetDto) -> Result<Self, Invalid> {
        Ok(Self {
            set_type: dto.set_type.into(),
            metrics: SetMetrics::try_from(dto.metrics).map_err(|e| e.within("metrics"))?,
            effort: dto
                .effort
                .map(Effort::try_from)
                .transpose()
                .map_err(|e| e.within("effort"))?,
            note: dto
                .note
                .as_deref()
                .map(Note::new)
                .transpose()
                .map_err(|e| Invalid::new("note", e))?,
        })
    }
}

/** A logged set. */
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LoggedSetDto {
    /** The set's ID. */
    pub id: String,
    /** The role it played. */
    pub set_type: SetTypeDto,
    /** What was measured. */
    pub metrics: SetMetricsDto,
    /** RPE or RIR, if recorded. */
    pub effort: Option<EffortDto>,
    /** The note, if any. */
    pub note: Option<String>,
}

impl From<&LoggedSet> for LoggedSetDto {
    fn from(set: &LoggedSet) -> Self {
        Self {
            id: set.id.to_string(),
            set_type: set.set_type.into(),
            metrics: set.metrics.into(),
            effort: set.effort.map(EffortDto::from),
            note: set.note.as_ref().map(|n| n.as_str().to_owned()),
        }
    }
}
