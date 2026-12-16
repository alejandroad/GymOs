/*!
 * IPC data transfer objects (T-7, kernel-architecture §5.5).
 *
 * The domain owns no wire format, so every value that crosses IPC has a
 * DTO here, and the TypeScript types are generated from these (T-3).
 *
 * ## Rules
 *
 * - **Shape:** camelCase fields; IDs as UUID strings; enums as tagged
 *   unions (`{ "mode": "weightReps", "load": …, "reps": … }`).
 * - **No floats, either way.** Loads cross as hundredths plus a unit,
 *   timestamps as UTC milliseconds plus an offset in minutes. Values the UI
 *   only shows (e1RM, volume) cross as decimal strings formatted in Rust
 *   (`crate::format`).
 * - **No integer beyond ±(2^53 − 1)** crosses as a JavaScript number. The
 *   one 64-bit field, `TimestampDto::utc_ms`, is checked on the way in and
 *   is a real clock reading on the way out.
 * - **Validation is conversion.** Each input DTO becomes domain values
 *   through `TryFrom`, which runs the domain's own constructors (DD-08). A
 *   rejection is an [`Invalid`] naming the field, which the handler turns
 *   into `INVALID_INPUT`. A payload that doesn't even match the DTO's shape
 *   (a wrong type, an unknown tag, an extra field) is refused by Tauri's
 *   deserializer before the command runs.
 */

mod archive;
mod exercise;
mod guide;
mod ids;
mod records;
mod run;
mod session;
mod sets;
mod time;
mod units;
mod verdict;

use core::fmt;

pub(crate) use archive::count as archive_count;
pub use archive::{ExportedDto, ImportCountsDto, ImportItemDto, ImportPreviewDto};
pub use exercise::{ExerciseChanges, ExerciseChangesDto, ExerciseDto, NewExerciseDto, SchemeDto};
pub use guide::{
    EntryGuideDto, NextTargetDto, NextTargetsDto, SetFeedbackDto, SetReasonDto, SetResultDto,
    TargetDto, TargetKindDto, TargetSetDto,
};
pub use ids::{activity_id, command_id, entry_id, exercise_id, session_id, set_id};
pub use records::{
    AchievementDto, AwardDto, DistanceAmountDto, FeatDto, MassTextDto, MedalCountsDto, MedalDto,
    MedalledDto, PaceDto, PeriodDto, RankedRowDto, RecordKindDto, RecordPageDto, RecordSummaryDto,
    RecordsBoardDto, RunMedalsDto, SessionMedalsDto, StandardDistanceDto, SubjectDto, TimeTextDto,
    ValueDto,
};
pub use run::{
    DistanceInputDto, DistanceTextDto, DistanceUnitDto, EnvironmentDto, RunCursorDto,
    RunDistanceDto, RunDto, RunPageDto, RunValues, RunValuesDto,
};
pub use session::{
    ImportFormatDto, MAX_PAGE, NewSessionDto, SessionChangesDto, SessionCursorDto, SessionDto,
    SessionEntryDto, SessionPageDto, SessionSummaryDto, SourceDto, page_limit,
};
pub use sets::{EffortDto, LoggedSetDto, NewSet, NewSetDto, SetMetricsDto, SetTypeDto};
pub use time::TimestampDto;
pub use units::{LoadDto, TrackingModeDto, WeightUnitDto};
pub use verdict::{
    BaselineDto, BaselineRuleDto, DirectionDto, EffortScaleDto, EffortTextDto, EntryOutcomeDto,
    EntryVerdictDto, LoadTextDto, SessionVerdictsDto, SignalDto, SkippedDto, TallyDto, VerdictDto,
};

/**
 * An input value the domain rejected: where it was, and why.
 *
 * The field is a camelCase path such as `set.metrics.reps`. The detail is
 * the domain's message, which may quote the rejected value, so it is only
 * ever logged at `debug` (T-10) and never sent to the UI.
 */
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invalid {
    field: String,
    detail: String,
}

impl Invalid {
    /** `field` was rejected because of `detail`. An empty field means "this value". */
    pub(crate) fn new(field: &str, detail: impl fmt::Display) -> Self {
        Self {
            field: field.to_owned(),
            detail: detail.to_string(),
        }
    }

    /** The same rejection one level down: `reps` within `metrics` is `metrics.reps`. */
    #[must_use]
    pub fn within(self, parent: &str) -> Self {
        let field = if self.field.is_empty() {
            parent.to_owned()
        } else {
            format!("{parent}.{}", self.field)
        };
        Self { field, ..self }
    }

    /** The path of the rejected value. */
    pub fn field(&self) -> &str {
        &self.field
    }

    /** Why it was rejected. May contain the value: log it at `debug` only. */
    pub fn detail(&self) -> &str {
        &self.detail
    }
}
