/*! Exercises and their progression schemes. */

use gymos_domain::progression::{ProgressionScheme, RepRange};
use gymos_domain::{Exercise, Load, Name, Reps};
use gymos_engine::CreateExercise;
use serde::{Deserialize, Serialize};
use specta::Type;

use super::Invalid;
use super::units::{LoadDto, TrackingModeDto};

/**
 * Double progression: work up through `minReps`–`maxReps`, then add
 * `increment` and drop back to `minReps` (product §3.2).
 */
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SchemeDto {
    /** The bottom of the rep range. */
    pub min_reps: u32,
    /** The top of the rep range, at least `minReps`. */
    pub max_reps: u32,
    /** The load step, greater than zero. */
    pub increment: LoadDto,
}

impl From<ProgressionScheme> for SchemeDto {
    fn from(scheme: ProgressionScheme) -> Self {
        Self {
            min_reps: u32::from(scheme.reps().min().get()),
            max_reps: u32::from(scheme.reps().max().get()),
            increment: scheme.increment().into(),
        }
    }
}

impl TryFrom<SchemeDto> for ProgressionScheme {
    type Error = Invalid;

    fn try_from(dto: SchemeDto) -> Result<Self, Invalid> {
        let reps = |raw: u32, field: &str| {
            let narrow = u16::try_from(raw).map_err(|e| Invalid::new(field, e))?;
            Reps::new(narrow).map_err(|e| Invalid::new(field, e))
        };
        let range = RepRange::new(
            reps(dto.min_reps, "minReps")?,
            reps(dto.max_reps, "maxReps")?,
        )
        .map_err(|e| Invalid::new("maxReps", e))?;
        let increment = Load::try_from(dto.increment).map_err(|e| e.within("increment"))?;
        Self::new(range, increment).map_err(|e| Invalid::new("increment", e))
    }
}

/** An exercise in the catalog. */
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ExerciseDto {
    /** The exercise's ID. */
    pub id: String,
    /** Its display name. */
    pub name: String,
    /** How its sets are measured. */
    pub mode: TrackingModeDto,
    /** How it progresses, if a scheme was chosen. */
    pub scheme: Option<SchemeDto>,
}

impl From<&Exercise> for ExerciseDto {
    fn from(exercise: &Exercise) -> Self {
        Self {
            id: exercise.id.to_string(),
            name: exercise.name.as_str().to_owned(),
            mode: exercise.mode.into(),
            scheme: exercise.scheme.map(SchemeDto::from),
        }
    }
}

/** An exercise to create. */
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NewExerciseDto {
    /** Its display name: 1–100 characters on one line. */
    pub name: String,
    /** How its sets are measured. It can't change once sets exist. */
    pub mode: TrackingModeDto,
    /** How it progresses, if the user chose a scheme. */
    pub scheme: Option<SchemeDto>,
}

impl TryFrom<NewExerciseDto> for CreateExercise {
    type Error = Invalid;

    fn try_from(dto: NewExerciseDto) -> Result<Self, Invalid> {
        let ExerciseChanges { name, scheme } = ExerciseChangesDto {
            name: dto.name,
            scheme: dto.scheme,
        }
        .try_into()?;
        Ok(Self {
            name,
            mode: dto.mode.into(),
            scheme,
        })
    }
}

/**
 * Everything about an exercise that can be changed. Complete, not a patch:
 * a scheme left out is removed. The tracking mode is not here, because
 * logged sets depend on it (DD-15).
 */
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExerciseChangesDto {
    /** Its display name: 1–100 characters on one line. */
    pub name: String,
    /** How it progresses, or `null` for no scheme. */
    pub scheme: Option<SchemeDto>,
}

/** The domain values of an [`ExerciseChangesDto`]. */
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExerciseChanges {
    /** The display name. */
    pub name: Name,
    /** The progression scheme. */
    pub scheme: Option<ProgressionScheme>,
}

impl TryFrom<ExerciseChangesDto> for ExerciseChanges {
    type Error = Invalid;

    fn try_from(dto: ExerciseChangesDto) -> Result<Self, Invalid> {
        Ok(Self {
            name: Name::new(&dto.name).map_err(|e| Invalid::new("name", e))?,
            scheme: dto
                .scheme
                .map(ProgressionScheme::try_from)
                .transpose()
                .map_err(|e| e.within("scheme"))?,
        })
    }
}
