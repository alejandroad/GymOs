/*! An exercise and how it progresses. */

use gymos_domain::progression::{ProgressionScheme, RepRange, SchemeError};
use gymos_domain::{Exercise, ExerciseId, Reps};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::codes::{Code, ModeDto};
use super::object::Object;
use super::text::{IdDto, NameDto};
use super::units::{LoadDto, whole};
use crate::ArchiveError;
use crate::path::Path;

/** An exercise. */
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schemars(rename = "Exercise")]
pub(super) struct ExerciseDto {
    /** Unique among exercises. */
    id: IdDto,
    /** What it is called. */
    name: NameDto,
    /** How its sets are measured. */
    mode: Code<ModeDto>,
    /** How it progresses. */
    #[serde(skip_serializing_if = "Option::is_none")]
    scheme: Option<Object<SchemeDto>>,
}

/** How an exercise progresses: a rep range and the load to add at its top. */
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schemars(rename = "Scheme")]
struct SchemeDto {
    /** The bottom of the rep range. At most `maxReps`. */
    #[schemars(range(min = Reps::MIN, max = Reps::MAX))]
    min_reps: i64,
    /** The top of the rep range. */
    #[schemars(range(min = Reps::MIN, max = Reps::MAX))]
    max_reps: i64,
    /** The load to add at the top of the range. More than 0. */
    increment: Object<LoadDto>,
}

impl ExerciseDto {
    pub(super) fn from_domain(exercise: &Exercise) -> Self {
        Self {
            id: IdDto::write(exercise.id.as_uuid()),
            name: NameDto::write(&exercise.name),
            mode: Code::write(exercise.mode),
            scheme: exercise
                .scheme
                .map(|scheme| Object(SchemeDto::from_domain(scheme))),
        }
    }

    pub(super) fn into_domain(self, path: Path<'_>) -> Result<Exercise, ArchiveError> {
        Ok(Exercise {
            id: ExerciseId::from_uuid(self.id.read(path.field("id"))?),
            name: self.name.read(path.field("name"))?,
            mode: self.mode.read(path.field("mode"))?,
            scheme: self
                .scheme
                .map(|Object(scheme)| scheme.into_domain(path.field("scheme")))
                .transpose()?,
        })
    }
}

impl SchemeDto {
    fn from_domain(scheme: ProgressionScheme) -> Self {
        Self {
            min_reps: i64::from(scheme.reps().min().get()),
            max_reps: i64::from(scheme.reps().max().get()),
            increment: Object(LoadDto::write(scheme.increment())),
        }
    }

    fn into_domain(self, path: Path<'_>) -> Result<ProgressionScheme, ArchiveError> {
        let min = whole(self.min_reps, path.field("minReps"), Reps::new)?;
        let max = whole(self.max_reps, path.field("maxReps"), Reps::new)?;
        let Object(increment) = self.increment;
        let increment = increment.read(path.field("increment"))?;
        RepRange::new(min, max)
            .and_then(|reps| ProgressionScheme::new(reps, increment))
            .map_err(|error| match error {
                SchemeError::InvertedRepRange { .. } => {
                    path.field("minReps").invalid("is above maxReps")
                }
                SchemeError::ZeroIncrement => path
                    .field("increment")
                    .field("value")
                    .invalid("must be more than 0"),
            })
    }
}
