/*!
 * Stable text codes for every enum the store writes (S-4).
 *
 * Each enum has one function per direction. Encoding is an exhaustive
 * `match`, so a new variant fails to compile until it has a code. Decoding
 * returns `None` for an unknown code, which the caller reports as corrupt.
 * Codes are part of the schema: never rename one. A new code needs a
 * migration that extends the column's `CHECK`, except outcome kinds (since
 * schema v2) and an activity's kind and environment, which have none.
 */

use gymos_domain::{
    ActivityId, ActivityKind, Effort, Environment, ExerciseId, ImportFormat, Rir, Rpe,
    SessionExerciseId, SessionId, SetId, SetType, Source, TrackingMode, Uuid, WeightUnit,
};
use gymos_engine::CommandOutcome;

/** A tracking mode's code. */
pub(crate) const fn mode_code(mode: TrackingMode) -> &'static str {
    match mode {
        TrackingMode::WeightReps => "weight_reps",
        TrackingMode::BodyweightReps => "bodyweight_reps",
        TrackingMode::WeightedBodyweight => "weighted_bodyweight",
        TrackingMode::AssistedBodyweight => "assisted_bodyweight",
        TrackingMode::Duration => "duration",
        TrackingMode::DistanceLoad => "distance_load",
        TrackingMode::RepsOnly => "reps_only",
        TrackingMode::TimeReps => "time_reps",
    }
}

/** The tracking mode for a code. */
pub(crate) fn mode(code: &str) -> Option<TrackingMode> {
    Some(match code {
        "weight_reps" => TrackingMode::WeightReps,
        "bodyweight_reps" => TrackingMode::BodyweightReps,
        "weighted_bodyweight" => TrackingMode::WeightedBodyweight,
        "assisted_bodyweight" => TrackingMode::AssistedBodyweight,
        "duration" => TrackingMode::Duration,
        "distance_load" => TrackingMode::DistanceLoad,
        "reps_only" => TrackingMode::RepsOnly,
        "time_reps" => TrackingMode::TimeReps,
        _ => return None,
    })
}

/** A set type's code. */
pub(crate) const fn set_type_code(set_type: SetType) -> &'static str {
    match set_type {
        SetType::Warmup => "warmup",
        SetType::Working => "working",
        SetType::Drop => "drop",
        SetType::Failure => "failure",
        SetType::TopSet => "top_set",
        SetType::Backoff => "backoff",
    }
}

/** The set type for a code. */
pub(crate) fn set_type(code: &str) -> Option<SetType> {
    Some(match code {
        "warmup" => SetType::Warmup,
        "working" => SetType::Working,
        "drop" => SetType::Drop,
        "failure" => SetType::Failure,
        "top_set" => SetType::TopSet,
        "backoff" => SetType::Backoff,
        _ => return None,
    })
}

/** A weight unit's code. */
pub(crate) const fn unit_code(unit: WeightUnit) -> &'static str {
    match unit {
        WeightUnit::Kilograms => "kg",
        WeightUnit::Pounds => "lb",
    }
}

/** The weight unit for a code. */
pub(crate) fn unit(code: &str) -> Option<WeightUnit> {
    Some(match code {
        "kg" => WeightUnit::Kilograms,
        "lb" => WeightUnit::Pounds,
        _ => return None,
    })
}

/** An import format's code. */
pub(crate) const fn import_format_code(format: ImportFormat) -> &'static str {
    match format {
        ImportFormat::Strong => "strong",
        ImportFormat::Hevy => "hevy",
        ImportFormat::GarminActivities => "garmin_activities",
        ImportFormat::GarminVo2Max => "garmin_vo2max",
    }
}

/** The import format for a code. */
pub(crate) fn import_format(code: &str) -> Option<ImportFormat> {
    Some(match code {
        "strong" => ImportFormat::Strong,
        "hevy" => ImportFormat::Hevy,
        "garmin_activities" => ImportFormat::GarminActivities,
        "garmin_vo2max" => ImportFormat::GarminVo2Max,
        _ => return None,
    })
}

/** An activity kind's code. */
pub(crate) const fn activity_kind_code(kind: ActivityKind) -> &'static str {
    match kind {
        ActivityKind::Run => "run",
        ActivityKind::Ride => "ride",
        ActivityKind::Swim => "swim",
        ActivityKind::Walk => "walk",
        ActivityKind::Hike => "hike",
        ActivityKind::Row => "row",
        ActivityKind::Elliptical => "elliptical",
        ActivityKind::StairStepper => "stair_stepper",
        ActivityKind::Paddle => "paddle",
        ActivityKind::Ski => "ski",
        ActivityKind::Skate => "skate",
        ActivityKind::StrengthTraining => "strength_training",
        ActivityKind::Hiit => "hiit",
        ActivityKind::Pilates => "pilates",
        ActivityKind::Yoga => "yoga",
        ActivityKind::Dance => "dance",
        ActivityKind::Combat => "combat",
        ActivityKind::Climbing => "climbing",
        ActivityKind::TeamSport => "team_sport",
        ActivityKind::RacketSport => "racket_sport",
        ActivityKind::Golf => "golf",
        ActivityKind::Other => "other",
    }
}

/** The activity kind for a code. */
pub(crate) fn activity_kind(code: &str) -> Option<ActivityKind> {
    Some(match code {
        "run" => ActivityKind::Run,
        "ride" => ActivityKind::Ride,
        "swim" => ActivityKind::Swim,
        "walk" => ActivityKind::Walk,
        "hike" => ActivityKind::Hike,
        "row" => ActivityKind::Row,
        "elliptical" => ActivityKind::Elliptical,
        "stair_stepper" => ActivityKind::StairStepper,
        "paddle" => ActivityKind::Paddle,
        "ski" => ActivityKind::Ski,
        "skate" => ActivityKind::Skate,
        "strength_training" => ActivityKind::StrengthTraining,
        "hiit" => ActivityKind::Hiit,
        "pilates" => ActivityKind::Pilates,
        "yoga" => ActivityKind::Yoga,
        "dance" => ActivityKind::Dance,
        "combat" => ActivityKind::Combat,
        "climbing" => ActivityKind::Climbing,
        "team_sport" => ActivityKind::TeamSport,
        "racket_sport" => ActivityKind::RacketSport,
        "golf" => ActivityKind::Golf,
        "other" => ActivityKind::Other,
        _ => return None,
    })
}

/** An environment's code. */
pub(crate) const fn environment_code(environment: Environment) -> &'static str {
    match environment {
        Environment::Indoor => "indoor",
        Environment::Outdoor => "outdoor",
    }
}

/** The environment for a code. */
pub(crate) fn environment(code: &str) -> Option<Environment> {
    Some(match code {
        "indoor" => Environment::Indoor,
        "outdoor" => Environment::Outdoor,
        _ => return None,
    })
}

/*
 * Enums that carry data are stored as a code plus columns for the data.
 * Their mappings live here too, so every stored code is in one file.
 */

/** An effort's scale code and stored value: RPE in half points, RIR in reps. */
pub(crate) fn effort_code(effort: Effort) -> (&'static str, i64) {
    match effort {
        Effort::Rpe(rpe) => ("rpe", i64::from(rpe.half_points())),
        Effort::Rir(rir) => ("rir", i64::from(rir.get())),
    }
}

/** The effort for a scale code and value, if both are valid. */
pub(crate) fn effort(scale: &str, value: i64) -> Option<Effort> {
    let value = u8::try_from(value).ok()?;
    match scale {
        "rpe" => Rpe::from_half_points(value).ok().map(Effort::Rpe),
        "rir" => Rir::new(value).ok().map(Effort::Rir),
        _ => None,
    }
}

/** Provenance as columns: kind code, import format code, importer version. */
pub(crate) const fn source_code(
    source: Source,
) -> (&'static str, Option<&'static str>, Option<u16>) {
    match source {
        Source::Manual => ("manual", None, None),
        Source::Import {
            format,
            importer_version,
        } => (
            "import",
            Some(import_format_code(format)),
            Some(importer_version),
        ),
    }
}

/** Provenance from its columns, if they are valid and fit together. */
pub(crate) fn source(kind: &str, format: Option<&str>, version: Option<i64>) -> Option<Source> {
    match (kind, format, version) {
        ("manual", None, None) => Some(Source::Manual),
        ("import", Some(format), Some(version)) => Some(Source::Import {
            format: import_format(format)?,
            importer_version: u16::try_from(version).ok()?,
        }),
        _ => None,
    }
}

/** A command outcome's kind code and the ID it carries, if any. */
pub(crate) const fn outcome_code(outcome: CommandOutcome) -> (&'static str, Option<Uuid>) {
    match outcome {
        CommandOutcome::ExerciseCreated(id) => ("exercise_created", Some(id.as_uuid())),
        CommandOutcome::SessionStarted(id) => ("session_started", Some(id.as_uuid())),
        CommandOutcome::ExerciseAdded(id) => ("exercise_added", Some(id.as_uuid())),
        CommandOutcome::SetLogged(id) => ("set_logged", Some(id.as_uuid())),
        CommandOutcome::SessionFinished => ("session_finished", None),
        CommandOutcome::DeloadSet => ("deload_set", None),
        CommandOutcome::SetEdited => ("set_edited", None),
        CommandOutcome::SetDeleted => ("set_deleted", None),
        CommandOutcome::ExerciseRemoved => ("exercise_removed", None),
        CommandOutcome::SessionDeleted => ("session_deleted", None),
        CommandOutcome::SessionEdited => ("session_edited", None),
        CommandOutcome::ExerciseUpdated => ("exercise_updated", None),
        CommandOutcome::ActivityLogged(id) => ("activity_logged", Some(id.as_uuid())),
        CommandOutcome::ActivityEdited => ("activity_edited", None),
        CommandOutcome::ActivityDeleted => ("activity_deleted", None),
        CommandOutcome::ArchiveImported => ("archive_imported", None),
    }
}

/** The outcome for a kind code and ID, if they fit together. */
pub(crate) fn outcome(kind: &str, id: Option<Uuid>) -> Option<CommandOutcome> {
    Some(match (kind, id) {
        ("exercise_created", Some(id)) => {
            CommandOutcome::ExerciseCreated(ExerciseId::from_uuid(id))
        }
        ("session_started", Some(id)) => CommandOutcome::SessionStarted(SessionId::from_uuid(id)),
        ("exercise_added", Some(id)) => {
            CommandOutcome::ExerciseAdded(SessionExerciseId::from_uuid(id))
        }
        ("set_logged", Some(id)) => CommandOutcome::SetLogged(SetId::from_uuid(id)),
        ("session_finished", None) => CommandOutcome::SessionFinished,
        ("deload_set", None) => CommandOutcome::DeloadSet,
        ("set_edited", None) => CommandOutcome::SetEdited,
        ("set_deleted", None) => CommandOutcome::SetDeleted,
        ("exercise_removed", None) => CommandOutcome::ExerciseRemoved,
        ("session_deleted", None) => CommandOutcome::SessionDeleted,
        ("session_edited", None) => CommandOutcome::SessionEdited,
        ("exercise_updated", None) => CommandOutcome::ExerciseUpdated,
        ("activity_logged", Some(id)) => CommandOutcome::ActivityLogged(ActivityId::from_uuid(id)),
        ("activity_edited", None) => CommandOutcome::ActivityEdited,
        ("activity_deleted", None) => CommandOutcome::ActivityDeleted,
        ("archive_imported", None) => CommandOutcome::ArchiveImported,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_effort_round_trips() {
        let all = [
            Effort::Rpe(Rpe::from_half_points(Rpe::MIN_HALF_POINTS).unwrap()),
            Effort::Rpe(Rpe::from_half_points(Rpe::MAX_HALF_POINTS).unwrap()),
            Effort::Rir(Rir::new(0).unwrap()),
            Effort::Rir(Rir::new(Rir::MAX).unwrap()),
        ];
        for e in all {
            let (scale, value) = effort_code(e);
            assert_eq!(effort(scale, value), Some(e));
        }
        assert_eq!(effort("rpe", 21), None, "out of range");
        assert_eq!(effort("rpe", -1), None);
        assert_eq!(effort("borg", 5), None);
    }

    #[test]
    fn every_source_round_trips() {
        let all = [
            Source::Manual,
            Source::Import {
                format: ImportFormat::Strong,
                importer_version: u16::MAX,
            },
            Source::Import {
                format: ImportFormat::GarminVo2Max,
                importer_version: 0,
            },
        ];
        for s in all {
            let (kind, format, version) = source_code(s);
            assert_eq!(source(kind, format, version.map(i64::from)), Some(s));
        }
        assert_eq!(source("manual", Some("hevy"), None), None, "parts must fit");
        assert_eq!(source("import", Some("hevy"), Some(70_000)), None);
    }

    #[test]
    fn every_outcome_round_trips() {
        let id = Uuid::from_u128(7);
        let all = [
            CommandOutcome::ExerciseCreated(ExerciseId::from_uuid(id)),
            CommandOutcome::SessionStarted(SessionId::from_uuid(id)),
            CommandOutcome::ExerciseAdded(SessionExerciseId::from_uuid(id)),
            CommandOutcome::SetLogged(SetId::from_uuid(id)),
            CommandOutcome::SessionFinished,
            CommandOutcome::DeloadSet,
            CommandOutcome::SetEdited,
            CommandOutcome::SetDeleted,
            CommandOutcome::ExerciseRemoved,
            CommandOutcome::SessionDeleted,
            CommandOutcome::SessionEdited,
            CommandOutcome::ExerciseUpdated,
            CommandOutcome::ActivityLogged(ActivityId::from_uuid(id)),
            CommandOutcome::ActivityEdited,
            CommandOutcome::ActivityDeleted,
            CommandOutcome::ArchiveImported,
        ];
        for o in all {
            let (kind, id) = outcome_code(o);
            assert_eq!(outcome(kind, id), Some(o));
        }
        assert_eq!(outcome("set_logged", None), None, "the ID is required");
        assert_eq!(outcome("deload_set", Some(id)), None, "and forbidden here");
    }

    /*
     * Each list names every variant. The encoders' exhaustive matches catch
     * a new variant at compile time; add it here too.
     */

    #[test]
    fn every_mode_round_trips() {
        let all = [
            TrackingMode::WeightReps,
            TrackingMode::BodyweightReps,
            TrackingMode::WeightedBodyweight,
            TrackingMode::AssistedBodyweight,
            TrackingMode::Duration,
            TrackingMode::DistanceLoad,
            TrackingMode::RepsOnly,
            TrackingMode::TimeReps,
        ];
        for m in all {
            assert_eq!(mode(mode_code(m)), Some(m));
        }
        assert_eq!(mode("WeightReps"), None, "never a Debug string");
    }

    #[test]
    fn every_activity_kind_round_trips() {
        let all = [
            ActivityKind::Run,
            ActivityKind::Ride,
            ActivityKind::Swim,
            ActivityKind::Walk,
            ActivityKind::Hike,
            ActivityKind::Row,
            ActivityKind::Elliptical,
            ActivityKind::StairStepper,
            ActivityKind::Paddle,
            ActivityKind::Ski,
            ActivityKind::Skate,
            ActivityKind::StrengthTraining,
            ActivityKind::Hiit,
            ActivityKind::Pilates,
            ActivityKind::Yoga,
            ActivityKind::Dance,
            ActivityKind::Combat,
            ActivityKind::Climbing,
            ActivityKind::TeamSport,
            ActivityKind::RacketSport,
            ActivityKind::Golf,
            ActivityKind::Other,
        ];
        for k in all {
            assert_eq!(activity_kind(activity_kind_code(k)), Some(k));
        }
        assert_eq!(activity_kind("parkour"), None);
    }

    #[test]
    fn every_environment_round_trips() {
        for e in [Environment::Indoor, Environment::Outdoor] {
            assert_eq!(environment(environment_code(e)), Some(e));
        }
        assert_eq!(environment("moon"), None);
    }

    #[test]
    fn every_set_type_round_trips() {
        let all = [
            SetType::Warmup,
            SetType::Working,
            SetType::Drop,
            SetType::Failure,
            SetType::TopSet,
            SetType::Backoff,
        ];
        for t in all {
            assert_eq!(set_type(set_type_code(t)), Some(t));
        }
        assert_eq!(set_type(""), None);
    }

    #[test]
    fn every_unit_round_trips() {
        for u in [WeightUnit::Kilograms, WeightUnit::Pounds] {
            assert_eq!(unit(unit_code(u)), Some(u));
        }
        assert_eq!(unit("KG"), None, "codes are case-sensitive");
    }

    #[test]
    fn every_import_format_round_trips() {
        let all = [
            ImportFormat::Strong,
            ImportFormat::Hevy,
            ImportFormat::GarminActivities,
            ImportFormat::GarminVo2Max,
        ];
        for f in all {
            assert_eq!(import_format(import_format_code(f)), Some(f));
        }
        assert_eq!(import_format("csv"), None);
    }
}
