/*!
 * A set.
 *
 * The file has one flat object whatever the tracking mode, so that it reads
 * well in an editor. The domain has one variant per mode. This is where a
 * missing or unexpected measurement is caught.
 */

use gymos_domain::{
    DurationSecs, Effort, LoggedSet, Reps, Rir, Rpe, SetId, SetMetrics, TrackingMode,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::codes::{Code, SetTypeDto};
use super::object::Object;
use super::text::{IdDto, NoteDto};
use super::units::{DistanceDto, LoadDto, OUT_OF_RANGE, decimal, whole};
use crate::ArchiveError;
use crate::path::Path;

/** One set. The entry's `mode` decides which measurements it has. */
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schemars(rename = "Set")]
pub(super) struct SetDto {
    /** Unique among sets. */
    id: IdDto,
    /** The role it played. */
    #[serde(rename = "type")]
    set_type: Code<SetTypeDto>,
    /** The load lifted, held or carried. */
    #[serde(skip_serializing_if = "Option::is_none")]
    load: Option<Object<LoadDto>>,
    /** Load added to body weight. */
    #[serde(skip_serializing_if = "Option::is_none")]
    added_load: Option<Object<LoadDto>>,
    /** Load taken off body weight by a band or machine. */
    #[serde(skip_serializing_if = "Option::is_none")]
    assistance: Option<Object<LoadDto>>,
    /** Reps completed. */
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = Reps::MIN, max = Reps::MAX))]
    reps: Option<i64>,
    /** Time taken, in whole seconds. */
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = DurationSecs::MIN, max = DurationSecs::MAX))]
    duration_seconds: Option<i64>,
    /** Distance covered. */
    #[serde(skip_serializing_if = "Option::is_none")]
    distance_metres: Option<DistanceDto>,
    /** How hard it was. */
    #[serde(skip_serializing_if = "Option::is_none")]
    effort: Option<EffortDto>,
    /** A note on this set. */
    #[serde(skip_serializing_if = "Option::is_none")]
    note: Option<NoteDto>,
}

/** How hard a set was, on one scale or the other. */
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
#[schemars(rename = "Effort")]
enum EffortDto {
    /** Rate of perceived exertion, 1 to 10 in steps of 0.5. */
    Rpe(#[schemars(regex(pattern = r"^([1-9](\.[05])?|10(\.0)?)$"))] String),
    /** Reps in reserve. */
    Rir(#[schemars(range(min = 0, max = Rir::MAX))] i64),
}

const LOAD: &str = "load";
const ADDED_LOAD: &str = "addedLoad";
const ASSISTANCE: &str = "assistance";
const REPS: &str = "reps";
const DURATION: &str = "durationSeconds";
const DISTANCE: &str = "distanceMetres";

impl SetDto {
    pub(super) fn from_domain(set: &LoggedSet) -> Self {
        let mut dto = Self {
            id: IdDto::write(set.id.as_uuid()),
            set_type: Code::write(set.set_type),
            load: None,
            added_load: None,
            assistance: None,
            reps: None,
            duration_seconds: None,
            distance_metres: None,
            effort: set.effort.map(EffortDto::from_domain),
            note: set.note.as_ref().map(NoteDto::write),
        };
        let load = |load| Some(Object(LoadDto::write(load)));
        let count = |reps: Reps| Some(i64::from(reps.get()));
        let seconds = |duration: DurationSecs| Some(i64::from(duration.get()));
        match set.metrics {
            SetMetrics::WeightReps { load: lifted, reps } => {
                dto.load = load(lifted);
                dto.reps = count(reps);
            }
            SetMetrics::BodyweightReps { reps } | SetMetrics::RepsOnly { reps } => {
                dto.reps = count(reps);
            }
            SetMetrics::WeightedBodyweight { added, reps } => {
                dto.added_load = load(added);
                dto.reps = count(reps);
            }
            SetMetrics::AssistedBodyweight { assistance, reps } => {
                dto.assistance = load(assistance);
                dto.reps = count(reps);
            }
            SetMetrics::Duration {
                duration,
                load: held,
            } => {
                dto.load = held.and_then(load);
                dto.duration_seconds = seconds(duration);
            }
            SetMetrics::DistanceLoad {
                distance,
                load: carried,
                duration,
            } => {
                dto.load = load(carried);
                dto.duration_seconds = duration.and_then(seconds);
                dto.distance_metres = Some(DistanceDto::write(distance));
            }
            SetMetrics::TimeReps { reps, duration } => {
                dto.reps = count(reps);
                dto.duration_seconds = seconds(duration);
            }
        }
        dto
    }

    /** Reads the set as one of an entry in `mode`. */
    pub(super) fn into_domain(
        self,
        mode: TrackingMode,
        path: Path<'_>,
    ) -> Result<LoggedSet, ArchiveError> {
        self.refuse_extras(mode, path)?;
        let load = |dto: Option<Object<LoadDto>>, name| {
            dto.map(|Object(load)| load.read(path.field(name)))
                .transpose()
        };
        let lifted = load(self.load, LOAD)?;
        let added = load(self.added_load, ADDED_LOAD)?;
        let assistance = load(self.assistance, ASSISTANCE)?;
        let reps = self
            .reps
            .map(|reps| whole(reps, path.field(REPS), Reps::new))
            .transpose()?;
        let duration = self
            .duration_seconds
            .map(|seconds| whole(seconds, path.field(DURATION), DurationSecs::new))
            .transpose()?;
        let distance = self
            .distance_metres
            .map(|distance| distance.read(path.field(DISTANCE)))
            .transpose()?;

        let metrics = match mode {
            TrackingMode::WeightReps => SetMetrics::WeightReps {
                load: required(lifted, path.field(LOAD))?,
                reps: required(reps, path.field(REPS))?,
            },
            TrackingMode::BodyweightReps => SetMetrics::BodyweightReps {
                reps: required(reps, path.field(REPS))?,
            },
            TrackingMode::WeightedBodyweight => SetMetrics::WeightedBodyweight {
                added: required(added, path.field(ADDED_LOAD))?,
                reps: required(reps, path.field(REPS))?,
            },
            TrackingMode::AssistedBodyweight => SetMetrics::AssistedBodyweight {
                assistance: required(assistance, path.field(ASSISTANCE))?,
                reps: required(reps, path.field(REPS))?,
            },
            TrackingMode::Duration => SetMetrics::Duration {
                duration: required(duration, path.field(DURATION))?,
                load: lifted,
            },
            TrackingMode::DistanceLoad => SetMetrics::DistanceLoad {
                load: required(lifted, path.field(LOAD))?,
                distance: required(distance, path.field(DISTANCE))?,
                duration,
            },
            TrackingMode::RepsOnly => SetMetrics::RepsOnly {
                reps: required(reps, path.field(REPS))?,
            },
            TrackingMode::TimeReps => SetMetrics::TimeReps {
                reps: required(reps, path.field(REPS))?,
                duration: required(duration, path.field(DURATION))?,
            },
        };
        Ok(LoggedSet {
            id: SetId::from_uuid(self.id.read(path.field("id"))?),
            set_type: self.set_type.read(path.field("type"))?,
            metrics,
            effort: self
                .effort
                .map(|effort| effort.into_domain(path.field("effort")))
                .transpose()?,
            note: self
                .note
                .map(|note| note.read(path.field("note")))
                .transpose()?,
        })
    }

    /** Refuses a measurement `mode` doesn't have, rather than dropping it. */
    fn refuse_extras(&self, mode: TrackingMode, path: Path<'_>) -> Result<(), ArchiveError> {
        let allowed: &[&str] = match mode {
            TrackingMode::WeightReps => &[LOAD, REPS],
            TrackingMode::BodyweightReps | TrackingMode::RepsOnly => &[REPS],
            TrackingMode::WeightedBodyweight => &[ADDED_LOAD, REPS],
            TrackingMode::AssistedBodyweight => &[ASSISTANCE, REPS],
            TrackingMode::Duration => &[LOAD, DURATION],
            TrackingMode::DistanceLoad => &[LOAD, DURATION, DISTANCE],
            TrackingMode::TimeReps => &[REPS, DURATION],
        };
        let found = [
            (LOAD, self.load.is_some()),
            (ADDED_LOAD, self.added_load.is_some()),
            (ASSISTANCE, self.assistance.is_some()),
            (REPS, self.reps.is_some()),
            (DURATION, self.duration_seconds.is_some()),
            (DISTANCE, self.distance_metres.is_some()),
        ];
        match found
            .into_iter()
            .find(|(name, present)| *present && !allowed.contains(name))
        {
            Some((name, _)) => Err(path
                .field(name)
                .invalid("is not a measurement of the entry's mode")),
            None => Ok(()),
        }
    }
}

fn required<T>(value: Option<T>, path: Path<'_>) -> Result<T, ArchiveError> {
    value.ok_or_else(|| path.invalid("is missing, and the entry's mode requires it"))
}

impl EffortDto {
    fn from_domain(effort: Effort) -> Self {
        match effort {
            /* Half points to tenths: RPE 8.5 is 17 half points. */
            Effort::Rpe(rpe) => Self::Rpe(crate::decimal::write(
                u32::from(rpe.half_points()) * 5,
                RPE_PLACES,
            )),
            Effort::Rir(rir) => Self::Rir(i64::from(rir.get())),
        }
    }

    fn into_domain(self, path: Path<'_>) -> Result<Effort, ArchiveError> {
        match self {
            Self::Rpe(text) => {
                let path = path.field("rpe");
                let tenths = decimal(&text, RPE_PLACES, path)?;
                if tenths % 5 != 0 {
                    return Err(path.invalid("is not in steps of 0.5"));
                }
                u8::try_from(tenths / 5)
                    .ok()
                    .and_then(|half_points| Rpe::from_half_points(half_points).ok())
                    .map(Effort::Rpe)
                    .ok_or_else(|| path.invalid(OUT_OF_RANGE))
            }
            Self::Rir(rir) => whole(rir, path.field("rir"), Rir::new).map(Effort::Rir),
        }
    }
}

const RPE_PLACES: usize = 1;
