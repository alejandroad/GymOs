/*!
 * # gymos-domain
 *
 * The pure core of GymOs: value types (newtypes such as reps and loads),
 * the set and session model, and the progression and PR rules.
 *
 * ## Rules for this crate
 *
 * - **Pure.** No I/O, no clock, no randomness, no environment. Every rule is
 *   a function from data to data, so it is deterministic and testable
 *   without infrastructure (product D9, DD-03).
 * - **Parse, don't validate.** Every value is constructed through a fallible
 *   constructor, so invalid states are unrepresentable (DD-08).
 * - **No wire formats.** Types here derive no `serde` or `specta`; the IPC,
 *   database and archive boundaries own their own representations.
 * - **Dependencies:** `std` and small pure crates only. Never `rusqlite`,
 *   `tauri` or anything that touches the OS.
 *
 * ## Model at a glance
 *
 * ```text
 * Session ──< SessionExercise ──< LoggedSet
 *   │             │                  ├─ SetType
 *   │             ├─ ExerciseId      ├─ SetMetrics (one variant per TrackingMode)
 *   │             └─ its own ID      └─ Effort (RPE | RIR)
 *   └─ Timestamp (UTC + offset)
 *
 * Measurement   time series: body weight, VO2 max, resting HR, custom metrics
 * Activity      runs, rides, classes: kind + elapsed time + checked details
 * Profile       display name, unit preferences, optional percentile inputs
 * Record        derived: Subject (open) × RecordKind (closed) → Quantity
 * ```
 *
 * The overload rules live in [`progression`], a public module because they
 * form one API of their own: schemes, e1RM, pairing, signals and verdicts.
 *
 * The stats and medals page is not a type here. It is a view the engine
 * builds from the profile, the latest measurements and the records.
 */

mod activity;
mod effort;
mod exercise;
mod health;
mod ids;
mod measurement;
mod metric;
mod pace;
mod profile;
pub mod progression;
mod provenance;
mod records;
mod session;
mod set;
mod text;
mod time;
mod units;

/**
 * The version of the derived-data rules (overload verdicts, records).
 * Bump it whenever a rule changes; derived data is then recomputed locally
 * (product §3.5, DD-13).
 */
pub const ALGORITHM_VERSION: u32 = 1;

/**
 * The version of the record and medal rules (PROMPT-8 §5.1–5.3), separate
 * from [`ALGORITHM_VERSION`] as `TARGET_VERSION` is: a new record rule
 * changes no verdict. Records are computed on read, so a bump reaches the
 * whole history on the next read.
 */
pub const RECORDS_VERSION: u32 = 1;

pub use activity::{Activity, ActivityDetails, ActivityError, ActivityKind, Environment};
pub use effort::{Effort, EffortError, PerceivedEffort, Rir, Rpe};
pub use exercise::{Exercise, TrackingMode};
pub use health::{BodyWeight, HealthError, HeartRate, Vo2Max};
pub use ids::{
    ActivityId, ExerciseId, MeasurementId, MetricId, SessionExerciseId, SessionId, SetId,
    TemplateId,
};
pub use measurement::{Measurement, MeasurementKind, MeasurementValue, body_weight_at};
pub use metric::{Better, CustomMetric, CustomValue, MetricError};
pub use pace::Pace;
pub use profile::{
    BirthYear, DistanceUnit, Profile, ProfileError, ReferencePopulation, UnitPreferences,
};
pub use provenance::{ImportFormat, Source};
pub use records::{
    Attempt, AttemptSource, Award, CalendarDay, CalendarMonth, Category, Honour, LiftSession,
    LiftSet, Medal, Period, Placing, Quantity, REP_MAX_LIMIT, Ranking, Record, RecordError,
    RecordKind, RecordSource, StandardDistance, Subject, honours, lift_categories,
    overall_categories, rank, run_categories,
};
pub use session::{Session, SessionError, SessionExercise};
pub use set::{LoggedSet, SetMetrics, SetType};
pub use text::{Name, Note, TextError, UnitLabel};
pub use time::{TimeError, Timestamp, UtcOffset};
pub use units::{
    Distance, DurationSecs, ElapsedTime, ElevationGain, Energy, Load, Mass, Reps, UnitError,
    WeightUnit,
};
/**
 * The UUID type every ID wraps, re-exported so that callers which generate
 * IDs (the engine's `IdGen` port, test fakes) need no direct `uuid`
 * dependency.
 */
pub use uuid::Uuid;
