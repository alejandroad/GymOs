/*!
 * The format's code words, one enum per domain enum.
 *
 * `serde` derives each word from the variant's name in `snake_case`, so
 * renaming a variant here changes the format; the tests below spell every
 * word out. Both conversions are exhaustive matches: a new domain variant
 * fails to compile until it has a word, and that is a new format version.
 */

use std::borrow::Cow;

use gymos_domain::{ActivityKind, Environment, ImportFormat, SetType, TrackingMode, WeightUnit};
use schemars::{JsonSchema, Schema, SchemaGenerator};
use serde::de::IntoDeserializer;
use serde::de::value::{Error, StrDeserializer};
use serde::{Deserialize, Deserializer, Serialize};

use crate::ArchiveError;
use crate::path::Path;

/**
 * A code word as found in a file: `None` if it isn't one of `T`'s.
 *
 * Reading the word as plain text first lets an unknown one be reported by
 * its field. It also refuses `{"kg": null}`, which a derived enum would
 * take for `"kg"`.
 */
#[derive(Serialize)]
#[serde(transparent)]
pub(super) struct Code<T>(Option<T>);

impl<T> Code<T> {
    pub(super) fn write(value: impl Into<T>) -> Self {
        Self(Some(value.into()))
    }

    pub(super) fn read<D: From<T>>(self, path: Path<'_>) -> Result<D, ArchiveError> {
        self.0
            .map(D::from)
            .ok_or_else(|| path.invalid("is not one of the format's codes"))
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Code<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let word = String::deserialize(deserializer)?;
        let word: StrDeserializer<'_, Error> = word.as_str().into_deserializer();
        Ok(Self(T::deserialize(word).ok()))
    }
}

/** In the schema, the same type as `T`. */
impl<T: JsonSchema> JsonSchema for Code<T> {
    fn inline_schema() -> bool {
        T::inline_schema()
    }

    fn schema_name() -> Cow<'static, str> {
        T::schema_name()
    }

    fn schema_id() -> Cow<'static, str> {
        T::schema_id()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        T::json_schema(generator)
    }
}

/** How an exercise's sets are measured. */
#[derive(Clone, Copy, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "Mode")]
pub(super) enum ModeDto {
    WeightReps,
    BodyweightReps,
    WeightedBodyweight,
    AssistedBodyweight,
    Duration,
    DistanceLoad,
    RepsOnly,
    TimeReps,
}

impl From<TrackingMode> for ModeDto {
    fn from(value: TrackingMode) -> Self {
        match value {
            TrackingMode::WeightReps => Self::WeightReps,
            TrackingMode::BodyweightReps => Self::BodyweightReps,
            TrackingMode::WeightedBodyweight => Self::WeightedBodyweight,
            TrackingMode::AssistedBodyweight => Self::AssistedBodyweight,
            TrackingMode::Duration => Self::Duration,
            TrackingMode::DistanceLoad => Self::DistanceLoad,
            TrackingMode::RepsOnly => Self::RepsOnly,
            TrackingMode::TimeReps => Self::TimeReps,
        }
    }
}

impl From<ModeDto> for TrackingMode {
    fn from(value: ModeDto) -> Self {
        match value {
            ModeDto::WeightReps => Self::WeightReps,
            ModeDto::BodyweightReps => Self::BodyweightReps,
            ModeDto::WeightedBodyweight => Self::WeightedBodyweight,
            ModeDto::AssistedBodyweight => Self::AssistedBodyweight,
            ModeDto::Duration => Self::Duration,
            ModeDto::DistanceLoad => Self::DistanceLoad,
            ModeDto::RepsOnly => Self::RepsOnly,
            ModeDto::TimeReps => Self::TimeReps,
        }
    }
}

/** The role a set played. */
#[derive(Clone, Copy, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "SetType")]
pub(super) enum SetTypeDto {
    Warmup,
    Working,
    Drop,
    Failure,
    TopSet,
    Backoff,
}

impl From<SetType> for SetTypeDto {
    fn from(value: SetType) -> Self {
        match value {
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
    fn from(value: SetTypeDto) -> Self {
        match value {
            SetTypeDto::Warmup => Self::Warmup,
            SetTypeDto::Working => Self::Working,
            SetTypeDto::Drop => Self::Drop,
            SetTypeDto::Failure => Self::Failure,
            SetTypeDto::TopSet => Self::TopSet,
            SetTypeDto::Backoff => Self::Backoff,
        }
    }
}

/** The unit a load was entered in. */
#[derive(Clone, Copy, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "Unit")]
pub(super) enum UnitDto {
    Kg,
    Lb,
}

impl From<WeightUnit> for UnitDto {
    fn from(value: WeightUnit) -> Self {
        match value {
            WeightUnit::Kilograms => Self::Kg,
            WeightUnit::Pounds => Self::Lb,
        }
    }
}

impl From<UnitDto> for WeightUnit {
    fn from(value: UnitDto) -> Self {
        match value {
            UnitDto::Kg => Self::Kilograms,
            UnitDto::Lb => Self::Pounds,
        }
    }
}

/** The app an import came from. */
#[derive(Clone, Copy, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "ImportFormat")]
pub(super) enum ImportFormatDto {
    Strong,
    Hevy,
    GarminActivities,
    GarminVo2max,
}

impl From<ImportFormat> for ImportFormatDto {
    fn from(value: ImportFormat) -> Self {
        match value {
            ImportFormat::Strong => Self::Strong,
            ImportFormat::Hevy => Self::Hevy,
            ImportFormat::GarminActivities => Self::GarminActivities,
            ImportFormat::GarminVo2Max => Self::GarminVo2max,
        }
    }
}

impl From<ImportFormatDto> for ImportFormat {
    fn from(value: ImportFormatDto) -> Self {
        match value {
            ImportFormatDto::Strong => Self::Strong,
            ImportFormatDto::Hevy => Self::Hevy,
            ImportFormatDto::GarminActivities => Self::GarminActivities,
            ImportFormatDto::GarminVo2max => Self::GarminVo2Max,
        }
    }
}

/** The kind of activity. */
#[derive(Clone, Copy, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "ActivityKind")]
pub(super) enum ActivityKindDto {
    Run,
    Ride,
    Swim,
    Walk,
    Hike,
    Row,
    Elliptical,
    StairStepper,
    Paddle,
    Ski,
    Skate,
    StrengthTraining,
    Hiit,
    Pilates,
    Yoga,
    Dance,
    Combat,
    Climbing,
    TeamSport,
    RacketSport,
    Golf,
    Other,
}

impl From<ActivityKind> for ActivityKindDto {
    fn from(value: ActivityKind) -> Self {
        match value {
            ActivityKind::Run => Self::Run,
            ActivityKind::Ride => Self::Ride,
            ActivityKind::Swim => Self::Swim,
            ActivityKind::Walk => Self::Walk,
            ActivityKind::Hike => Self::Hike,
            ActivityKind::Row => Self::Row,
            ActivityKind::Elliptical => Self::Elliptical,
            ActivityKind::StairStepper => Self::StairStepper,
            ActivityKind::Paddle => Self::Paddle,
            ActivityKind::Ski => Self::Ski,
            ActivityKind::Skate => Self::Skate,
            ActivityKind::StrengthTraining => Self::StrengthTraining,
            ActivityKind::Hiit => Self::Hiit,
            ActivityKind::Pilates => Self::Pilates,
            ActivityKind::Yoga => Self::Yoga,
            ActivityKind::Dance => Self::Dance,
            ActivityKind::Combat => Self::Combat,
            ActivityKind::Climbing => Self::Climbing,
            ActivityKind::TeamSport => Self::TeamSport,
            ActivityKind::RacketSport => Self::RacketSport,
            ActivityKind::Golf => Self::Golf,
            ActivityKind::Other => Self::Other,
        }
    }
}

impl From<ActivityKindDto> for ActivityKind {
    fn from(value: ActivityKindDto) -> Self {
        match value {
            ActivityKindDto::Run => Self::Run,
            ActivityKindDto::Ride => Self::Ride,
            ActivityKindDto::Swim => Self::Swim,
            ActivityKindDto::Walk => Self::Walk,
            ActivityKindDto::Hike => Self::Hike,
            ActivityKindDto::Row => Self::Row,
            ActivityKindDto::Elliptical => Self::Elliptical,
            ActivityKindDto::StairStepper => Self::StairStepper,
            ActivityKindDto::Paddle => Self::Paddle,
            ActivityKindDto::Ski => Self::Ski,
            ActivityKindDto::Skate => Self::Skate,
            ActivityKindDto::StrengthTraining => Self::StrengthTraining,
            ActivityKindDto::Hiit => Self::Hiit,
            ActivityKindDto::Pilates => Self::Pilates,
            ActivityKindDto::Yoga => Self::Yoga,
            ActivityKindDto::Dance => Self::Dance,
            ActivityKindDto::Combat => Self::Combat,
            ActivityKindDto::Climbing => Self::Climbing,
            ActivityKindDto::TeamSport => Self::TeamSport,
            ActivityKindDto::RacketSport => Self::RacketSport,
            ActivityKindDto::Golf => Self::Golf,
            ActivityKindDto::Other => Self::Other,
        }
    }
}

/** Where an activity took place. */
#[derive(Clone, Copy, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "Environment")]
pub(super) enum EnvironmentDto {
    Indoor,
    Outdoor,
}

impl From<Environment> for EnvironmentDto {
    fn from(value: Environment) -> Self {
        match value {
            Environment::Indoor => Self::Indoor,
            Environment::Outdoor => Self::Outdoor,
        }
    }
}

impl From<EnvironmentDto> for Environment {
    fn from(value: EnvironmentDto) -> Self {
        match value {
            EnvironmentDto::Indoor => Self::Indoor,
            EnvironmentDto::Outdoor => Self::Outdoor,
        }
    }
}

#[cfg(test)]
mod tests {
    use core::fmt::Debug;

    use super::*;

    /**
     * Each list names every variant. The exhaustive matches catch a new one
     * at compile time; add it here too.
     */
    fn check<T, D>(all: &[(D, &str)])
    where
        T: From<D> + Serialize + for<'de> Deserialize<'de>,
        D: From<T> + Copy + PartialEq + Debug,
    {
        for &(value, word) in all {
            let json = format!("\"{word}\"");
            assert_eq!(
                serde_json::to_string(&Code::<T>::write(value)).unwrap(),
                json
            );
            let code: Code<T> = serde_json::from_str(&json).unwrap();
            assert_eq!(code.read::<D>(Path::Root).unwrap(), value);
        }
        for word in ["", "marker", "Run", "KG", "weightReps", " run", "run "] {
            let code: Code<T> = serde_json::from_str(&format!("\"{word}\"")).unwrap();
            assert!(code.read::<D>(Path::Root).is_err(), "{word:?}");
        }
        assert!(serde_json::from_str::<Code<T>>(&format!("{{\"{}\":null}}", all[0].1)).is_err());
    }

    #[test]
    fn every_mode_has_its_word() {
        check::<ModeDto, _>(&[
            (TrackingMode::WeightReps, "weight_reps"),
            (TrackingMode::BodyweightReps, "bodyweight_reps"),
            (TrackingMode::WeightedBodyweight, "weighted_bodyweight"),
            (TrackingMode::AssistedBodyweight, "assisted_bodyweight"),
            (TrackingMode::Duration, "duration"),
            (TrackingMode::DistanceLoad, "distance_load"),
            (TrackingMode::RepsOnly, "reps_only"),
            (TrackingMode::TimeReps, "time_reps"),
        ]);
    }

    #[test]
    fn every_set_type_has_its_word() {
        check::<SetTypeDto, _>(&[
            (SetType::Warmup, "warmup"),
            (SetType::Working, "working"),
            (SetType::Drop, "drop"),
            (SetType::Failure, "failure"),
            (SetType::TopSet, "top_set"),
            (SetType::Backoff, "backoff"),
        ]);
    }

    #[test]
    fn every_unit_has_its_word() {
        check::<UnitDto, _>(&[(WeightUnit::Kilograms, "kg"), (WeightUnit::Pounds, "lb")]);
    }

    #[test]
    fn every_import_format_has_its_word() {
        check::<ImportFormatDto, _>(&[
            (ImportFormat::Strong, "strong"),
            (ImportFormat::Hevy, "hevy"),
            (ImportFormat::GarminActivities, "garmin_activities"),
            (ImportFormat::GarminVo2Max, "garmin_vo2max"),
        ]);
    }

    #[test]
    fn every_activity_kind_has_its_word() {
        check::<ActivityKindDto, _>(&[
            (ActivityKind::Run, "run"),
            (ActivityKind::Ride, "ride"),
            (ActivityKind::Swim, "swim"),
            (ActivityKind::Walk, "walk"),
            (ActivityKind::Hike, "hike"),
            (ActivityKind::Row, "row"),
            (ActivityKind::Elliptical, "elliptical"),
            (ActivityKind::StairStepper, "stair_stepper"),
            (ActivityKind::Paddle, "paddle"),
            (ActivityKind::Ski, "ski"),
            (ActivityKind::Skate, "skate"),
            (ActivityKind::StrengthTraining, "strength_training"),
            (ActivityKind::Hiit, "hiit"),
            (ActivityKind::Pilates, "pilates"),
            (ActivityKind::Yoga, "yoga"),
            (ActivityKind::Dance, "dance"),
            (ActivityKind::Combat, "combat"),
            (ActivityKind::Climbing, "climbing"),
            (ActivityKind::TeamSport, "team_sport"),
            (ActivityKind::RacketSport, "racket_sport"),
            (ActivityKind::Golf, "golf"),
            (ActivityKind::Other, "other"),
        ]);
    }

    #[test]
    fn every_environment_has_its_word() {
        check::<EnvironmentDto, _>(&[
            (Environment::Indoor, "indoor"),
            (Environment::Outdoor, "outdoor"),
        ]);
    }
}
