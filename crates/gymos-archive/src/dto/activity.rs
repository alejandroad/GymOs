/*! An activity. */

use gymos_domain::{
    Activity, ActivityDetails, ActivityError, ActivityId, ElapsedTime, ElevationGain, Energy,
    HeartRate, PerceivedEffort, SessionId,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::codes::{ActivityKindDto, Code, EnvironmentDto};
use super::source::SourceDto;
use super::text::{IdDto, NameDto, NoteDto, TimestampDto};
use super::units::{DistanceDto, whole};
use crate::ArchiveError;
use crate::path::Path;

/** A run, a ride, a class and so on. */
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schemars(rename = "Activity")]
pub(super) struct ActivityDto {
    /** Unique among activities. */
    id: IdDto,
    /** What kind of activity it was. */
    kind: Code<ActivityKindDto>,
    /** When it started. */
    started_at: TimestampDto,
    /** Seconds from start to finish, stops included. */
    #[schemars(range(min = ElapsedTime::MIN, max = ElapsedTime::MAX))]
    elapsed_seconds: i64,
    /** Seconds spent moving. At most `elapsedSeconds`. */
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = ElapsedTime::MIN, max = ElapsedTime::MAX))]
    moving_seconds: Option<i64>,
    /** Distance covered. Only for kinds that cover one. */
    #[serde(skip_serializing_if = "Option::is_none")]
    distance_metres: Option<DistanceDto>,
    /** Total climb, in metres. */
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0, max = ElevationGain::MAX_M))]
    elevation_gain_metres: Option<i64>,
    /** Beats per minute. */
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = HeartRate::MIN_BPM, max = HeartRate::MAX_BPM))]
    average_heart_rate: Option<i64>,
    /** Beats per minute. Not below `averageHeartRate`. */
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = HeartRate::MIN_BPM, max = HeartRate::MAX_BPM))]
    max_heart_rate: Option<i64>,
    /** Energy expended, in kilocalories. */
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0, max = Energy::MAX_KCAL))]
    energy_kcal: Option<i64>,
    /** How hard it felt, from very easy to maximal. */
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = PerceivedEffort::MIN, max = PerceivedEffort::MAX))]
    perceived_effort: Option<i64>,
    /** Indoors or outdoors. */
    #[serde(skip_serializing_if = "Option::is_none")]
    environment: Option<Code<EnvironmentDto>>,
    /** What the user called it. */
    #[serde(skip_serializing_if = "Option::is_none")]
    title: Option<NameDto>,
    /** A note on it. */
    #[serde(skip_serializing_if = "Option::is_none")]
    note: Option<NoteDto>,
    /** The session it summarizes. Only for `strength_training`. */
    #[serde(skip_serializing_if = "Option::is_none")]
    linked_session: Option<IdDto>,
    /** Where it came from. */
    source: SourceDto,
}

impl ActivityDto {
    pub(super) fn from_domain(activity: &Activity, path: Path<'_>) -> Result<Self, ArchiveError> {
        /* Destructured so that a new detail fails to compile until written. */
        let ActivityDetails {
            title,
            environment,
            linked_session,
            moving,
            distance,
            elevation_gain,
            average_heart_rate,
            max_heart_rate,
            energy,
            effort,
            note,
        } = activity.details();
        Ok(Self {
            id: IdDto::write(activity.id().as_uuid()),
            kind: Code::write(activity.kind()),
            started_at: TimestampDto::write(activity.started_at(), path.field("startedAt"))?,
            elapsed_seconds: i64::from(activity.elapsed().seconds()),
            moving_seconds: moving.map(|time| i64::from(time.seconds())),
            distance_metres: distance.map(DistanceDto::write),
            elevation_gain_metres: elevation_gain.map(|climb| i64::from(climb.metres())),
            average_heart_rate: average_heart_rate.map(|rate| i64::from(rate.bpm())),
            max_heart_rate: max_heart_rate.map(|rate| i64::from(rate.bpm())),
            energy_kcal: energy.map(|energy| i64::from(energy.kcal())),
            perceived_effort: effort.map(|effort| i64::from(effort.get())),
            environment: environment.map(Code::write),
            title: title.as_ref().map(NameDto::write),
            note: note.as_ref().map(NoteDto::write),
            linked_session: linked_session.map(|id| IdDto::write(id.as_uuid())),
            source: SourceDto::write(activity.source()),
        })
    }

    pub(super) fn into_domain(self, path: Path<'_>) -> Result<Activity, ArchiveError> {
        let bpm = |rate: Option<i64>, name| {
            rate.map(|rate| whole(rate, path.field(name), HeartRate::from_bpm))
                .transpose()
        };
        let details = ActivityDetails {
            moving: self
                .moving_seconds
                .map(|time| whole(time, path.field("movingSeconds"), ElapsedTime::new))
                .transpose()?,
            distance: self
                .distance_metres
                .map(|distance| distance.read(path.field("distanceMetres")))
                .transpose()?,
            elevation_gain: self
                .elevation_gain_metres
                .map(|climb| {
                    let path = path.field("elevationGainMetres");
                    whole(climb, path, ElevationGain::from_metres)
                })
                .transpose()?,
            average_heart_rate: bpm(self.average_heart_rate, "averageHeartRate")?,
            max_heart_rate: bpm(self.max_heart_rate, "maxHeartRate")?,
            energy: self
                .energy_kcal
                .map(|energy| whole(energy, path.field("energyKcal"), Energy::from_kcal))
                .transpose()?,
            effort: self
                .perceived_effort
                .map(|effort| whole(effort, path.field("perceivedEffort"), PerceivedEffort::new))
                .transpose()?,
            environment: self
                .environment
                .map(|environment| environment.read(path.field("environment")))
                .transpose()?,
            title: self
                .title
                .map(|title| title.read(path.field("title")))
                .transpose()?,
            note: self
                .note
                .map(|note| note.read(path.field("note")))
                .transpose()?,
            linked_session: self
                .linked_session
                .map(|id| {
                    id.read(path.field("linkedSession"))
                        .map(SessionId::from_uuid)
                })
                .transpose()?,
        };
        Activity::new(
            ActivityId::from_uuid(self.id.read(path.field("id"))?),
            self.kind.read(path.field("kind"))?,
            self.started_at.read(path.field("startedAt"))?,
            whole(
                self.elapsed_seconds,
                path.field("elapsedSeconds"),
                ElapsedTime::new,
            )?,
            details,
            self.source.read(path.field("source"))?,
        )
        .map_err(|error| rule_error(error, path))
    }
}

/** Names the field each rule across fields is written on in the spec. */
fn rule_error(error: ActivityError, path: Path<'_>) -> ArchiveError {
    match error {
        ActivityError::DistanceNotTracked(_) => path
            .field("distanceMetres")
            .invalid("is only for kinds that cover a distance"),
        ActivityError::MovingExceedsElapsed => path
            .field("movingSeconds")
            .invalid("is more than elapsedSeconds"),
        ActivityError::MaxHeartRateBelowAverage => path
            .field("maxHeartRate")
            .invalid("is below averageHeartRate"),
        ActivityError::SessionLinkNotAllowed(_) => path
            .field("linkedSession")
            .invalid("is only for strength_training"),
    }
}
