/*!
 * Runs: activities of kind `Run` (product §3.6).
 *
 * Distances are stored in whole millimetres and cross as integers. What the
 * UI shows (a distance and its pace, in kilometres and in miles) is
 * formatted here, so switching units computes nothing in the web view.
 */

use gymos_domain::{
    Activity, ActivityDetails, ActivityId, ActivityKind, Distance, DistanceUnit, ElapsedTime,
    ElevationGain, Energy, Environment, HeartRate, Name, Note, PerceivedEffort, Source, Timestamp,
};
use serde::{Deserialize, Serialize};
use specta::Type;

use super::time::TimestampDto;
use super::{Invalid, activity_id};
use crate::format;

/** The unit a distance is typed or shown in. */
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum DistanceUnitDto {
    /** Kilometres. */
    Km,
    /** Miles. */
    Mi,
}

impl From<DistanceUnitDto> for DistanceUnit {
    fn from(unit: DistanceUnitDto) -> Self {
        match unit {
            DistanceUnitDto::Km => Self::Kilometres,
            DistanceUnitDto::Mi => Self::Miles,
        }
    }
}

/** Where a run took place. */
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum EnvironmentDto {
    /** A treadmill or an indoor track. */
    Indoor,
    /** Road, trail or track. */
    Outdoor,
}

impl From<Environment> for EnvironmentDto {
    fn from(environment: Environment) -> Self {
        match environment {
            Environment::Indoor => Self::Indoor,
            Environment::Outdoor => Self::Outdoor,
        }
    }
}

impl From<EnvironmentDto> for Environment {
    fn from(environment: EnvironmentDto) -> Self {
        match environment {
            EnvironmentDto::Indoor => Self::Indoor,
            EnvironmentDto::Outdoor => Self::Outdoor,
        }
    }
}

/** A distance from the UI. */
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum DistanceInputDto {
    /** As typed: 3.1 miles is `{ hundredths: 310, unit: "mi" }`. */
    Typed {
        /** Hundredths of the unit. */
        hundredths: u32,
        /** The unit. */
        unit: DistanceUnitDto,
    },
    /**
     * A stored distance sent back untouched, so editing a run's note while
     * viewing the other unit can't round its distance.
     */
    Stored {
        /** [`RunDistanceDto::millimetres`], unchanged. */
        millimetres: u32,
    },
}

impl TryFrom<DistanceInputDto> for Distance {
    type Error = Invalid;

    fn try_from(dto: DistanceInputDto) -> Result<Self, Invalid> {
        match dto {
            DistanceInputDto::Typed { hundredths, unit } => {
                Self::from_hundredths(hundredths, unit.into())
            }
            DistanceInputDto::Stored { millimetres } => Self::from_millimetres(millimetres),
        }
        .map_err(|e| Invalid::new("", e))
    }
}

/**
 * Everything recorded about a run except when it started, to log a new one
 * or to correct one. Complete, not a patch: a value left out is cleared.
 */
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RunValuesDto {
    /** Total time in seconds, including stops (1 s to 7 days). */
    pub seconds: u32,
    /** Distance covered. */
    pub distance: Option<DistanceInputDto>,
    /** Treadmill or outdoors. */
    pub environment: Option<EnvironmentDto>,
    /** How hard it felt, 1–10. */
    pub effort: Option<u32>,
    /** A title, 1–100 characters on one line. */
    pub title: Option<String>,
    /** Time spent moving, in seconds; at most `seconds`. */
    pub moving_seconds: Option<u32>,
    /** Total climb in metres. */
    pub elevation_metres: Option<u32>,
    /** Average heart rate in beats per minute. */
    pub average_heart_rate: Option<u32>,
    /** Maximum heart rate, at least the average. */
    pub max_heart_rate: Option<u32>,
    /** Energy in kilocalories. */
    pub energy_kcal: Option<u32>,
    /** A note, up to 2000 characters. */
    pub note: Option<String>,
}

/** The domain values of a [`RunValuesDto`]. */
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunValues {
    /** Total time, including stops. */
    pub elapsed: ElapsedTime,
    /** The optional details. */
    pub details: ActivityDetails,
}

impl TryFrom<RunValuesDto> for RunValues {
    type Error = Invalid;

    fn try_from(dto: RunValuesDto) -> Result<Self, Invalid> {
        let elapsed =
            |raw: u32, field: &str| ElapsedTime::new(raw).map_err(|e| Invalid::new(field, e));
        let heart_rate = |raw: Option<u32>, field: &str| {
            raw.map(|raw| {
                let bpm = u8::try_from(raw).map_err(|e| Invalid::new(field, e))?;
                HeartRate::from_bpm(bpm).map_err(|e| Invalid::new(field, e))
            })
            .transpose()
        };
        let effort = |raw: u32| {
            let narrow = u8::try_from(raw).map_err(|e| Invalid::new("perceivedEffort", e))?;
            PerceivedEffort::new(narrow).map_err(|e| Invalid::new("perceivedEffort", e))
        };
        Ok(Self {
            elapsed: elapsed(dto.seconds, "seconds")?,
            details: ActivityDetails {
                title: dto
                    .title
                    .as_deref()
                    .map(Name::new)
                    .transpose()
                    .map_err(|e| Invalid::new("title", e))?,
                environment: dto.environment.map(Environment::from),
                /* Only a strength-training activity links to a session. */
                linked_session: None,
                moving: dto
                    .moving_seconds
                    .map(|s| elapsed(s, "movingSeconds"))
                    .transpose()?,
                distance: dto
                    .distance
                    .map(Distance::try_from)
                    .transpose()
                    .map_err(|e| e.within("distance"))?,
                elevation_gain: dto
                    .elevation_metres
                    .map(ElevationGain::from_metres)
                    .transpose()
                    .map_err(|e| Invalid::new("elevationMetres", e))?,
                average_heart_rate: heart_rate(dto.average_heart_rate, "averageHeartRate")?,
                max_heart_rate: heart_rate(dto.max_heart_rate, "maxHeartRate")?,
                energy: dto
                    .energy_kcal
                    .map(Energy::from_kcal)
                    .transpose()
                    .map_err(|e| Invalid::new("energyKcal", e))?,
                effort: dto.effort.map(effort).transpose()?,
                note: dto
                    .note
                    .as_deref()
                    .map(Note::new)
                    .transpose()
                    .map_err(|e| Invalid::new("note", e))?,
            },
        })
    }
}

impl RunValues {
    /** The command that logs this run. `None` means it just ended. */
    pub fn log(self, started_at: Option<Timestamp>) -> gymos_engine::LogActivity {
        gymos_engine::LogActivity {
            kind: ActivityKind::Run,
            started_at,
            elapsed: self.elapsed,
            details: self.details,
            source: Source::Manual,
        }
    }
}

/** A distance and its average pace in one unit, as text. */
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DistanceTextDto {
    /** The distance, to two decimals: `"5"`, `"3.11"`. */
    pub distance: String,
    /** Time per unit, from the moving time if recorded: `"8:03"`. */
    pub pace: String,
}

/** A run's distance, exactly and as shown. */
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RunDistanceDto {
    /** The stored value. */
    pub millimetres: u32,
    /** In kilometres. */
    pub km: DistanceTextDto,
    /** In miles. */
    pub mi: DistanceTextDto,
}

/** A logged run. */
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RunDto {
    /** The run's ID. */
    pub id: String,
    /** When it started. */
    pub started_at: TimestampDto,
    /** Total time in seconds, including stops. */
    pub seconds: u32,
    /** Distance and pace, if a distance was recorded. */
    pub distance: Option<RunDistanceDto>,
    /** Treadmill or outdoors. */
    pub environment: Option<EnvironmentDto>,
    /** How hard it felt, 1–10. */
    pub effort: Option<u32>,
    /** Its title. */
    pub title: Option<String>,
    /** Time spent moving, in seconds. */
    pub moving_seconds: Option<u32>,
    /** Total climb in metres. */
    pub elevation_metres: Option<u32>,
    /** Average heart rate in beats per minute. */
    pub average_heart_rate: Option<u32>,
    /** Maximum heart rate. */
    pub max_heart_rate: Option<u32>,
    /** Energy in kilocalories. */
    pub energy_kcal: Option<u32>,
    /** A note. */
    pub note: Option<String>,
}

impl From<&Activity> for RunDto {
    fn from(run: &Activity) -> Self {
        let details = run.details();
        let distance = details.distance.and_then(|distance| {
            let text = |unit| {
                Some(DistanceTextDto {
                    distance: format::hundredths(distance.hundredths(unit).into()),
                    pace: format::duration(run.pace(unit)?.seconds()),
                })
            };
            Some(RunDistanceDto {
                millimetres: distance.millimetres(),
                km: text(DistanceUnit::Kilometres)?,
                mi: text(DistanceUnit::Miles)?,
            })
        });
        let bpm = |rate: HeartRate| u32::from(rate.bpm());
        Self {
            id: run.id().to_string(),
            started_at: run.started_at().into(),
            seconds: run.elapsed().seconds(),
            distance,
            environment: details.environment.map(EnvironmentDto::from),
            effort: details.effort.map(|e| u32::from(e.get())),
            title: details.title.as_ref().map(|t| t.as_str().to_owned()),
            moving_seconds: details.moving.map(ElapsedTime::seconds),
            elevation_metres: details.elevation_gain.map(ElevationGain::metres),
            average_heart_rate: details.average_heart_rate.map(bpm),
            max_heart_rate: details.max_heart_rate.map(bpm),
            energy_kcal: details.energy.map(Energy::kcal),
            note: details.note.as_ref().map(|n| n.as_str().to_owned()),
        }
    }
}

/** Where the next page of runs starts: the last run already shown. */
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RunCursorDto {
    /** The last shown run's start. */
    pub started_at: TimestampDto,
    /** The last shown run's ID. */
    pub id: String,
}

impl TryFrom<RunCursorDto> for (Timestamp, ActivityId) {
    type Error = Invalid;

    fn try_from(dto: RunCursorDto) -> Result<Self, Invalid> {
        let at = Timestamp::try_from(dto.started_at).map_err(|e| e.within("startedAt"))?;
        Ok((at, activity_id(&dto.id, "id")?))
    }
}

/** One page of runs, newest first. */
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RunPageDto {
    /** The runs, newest first. */
    pub runs: Vec<RunDto>,
    /** The cursor for the next page, or `null` on the last one. */
    pub next: Option<RunCursorDto>,
}

impl RunPageDto {
    /** A page read with `limit`: full means there may be more. */
    pub fn new(runs: &[Activity], limit: u16) -> Self {
        let full = runs.len() == usize::from(limit);
        Self {
            runs: runs.iter().map(RunDto::from).collect(),
            next: runs.last().filter(|_| full).map(|last| RunCursorDto {
                started_at: last.started_at().into(),
                id: last.id().to_string(),
            }),
        }
    }
}
