/*! Sessions: a whole session, summaries and pages of them, and provenance. */

use gymos_domain::{
    ExerciseId, ImportFormat, Name, Note, Session, SessionExercise, SessionId, Source, Timestamp,
};
use gymos_engine::{EditSession, SessionSummary, StartSession};
use serde::{Deserialize, Serialize};
use specta::Type;

use super::sets::LoggedSetDto;
use super::time::TimestampDto;
use super::units::TrackingModeDto;
use super::{Invalid, session_id};

/** The most sessions or runs one page may ask for. */
pub const MAX_PAGE: u16 = 200;

/**
 * A page size from the UI: 1 to [`MAX_PAGE`].
 *
 * # Errors
 *
 * [`Invalid`] at `limit` otherwise.
 */
pub fn page_limit(raw: u32) -> Result<u16, Invalid> {
    u16::try_from(raw)
        .ok()
        .filter(|n| (1..=MAX_PAGE).contains(n))
        .ok_or_else(|| Invalid::new("limit", format!("a page holds 1 to {MAX_PAGE} items")))
}

/** A file format GymOs can import. */
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum ImportFormatDto {
    /** Strong app CSV export. */
    Strong,
    /** Hevy app CSV export. */
    Hevy,
    /** Garmin Connect activities CSV export. */
    GarminActivities,
    /** Garmin Connect VO2 max report CSV. */
    GarminVo2Max,
}

impl From<ImportFormat> for ImportFormatDto {
    fn from(format: ImportFormat) -> Self {
        match format {
            ImportFormat::Strong => Self::Strong,
            ImportFormat::Hevy => Self::Hevy,
            ImportFormat::GarminActivities => Self::GarminActivities,
            ImportFormat::GarminVo2Max => Self::GarminVo2Max,
        }
    }
}

/** Where a session came from (data-model rule 4). */
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum SourceDto {
    /** Typed in by the user. */
    Manual,
    /** Produced by an importer. */
    Import {
        /** The file format that was read. */
        format: ImportFormatDto,
        /** The importer's version. */
        importer_version: u16,
    },
}

impl From<Source> for SourceDto {
    fn from(source: Source) -> Self {
        match source {
            Source::Manual => Self::Manual,
            Source::Import {
                format,
                importer_version,
            } => Self::Import {
                format: format.into(),
                importer_version,
            },
        }
    }
}

/** A session to start. */
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NewSessionDto {
    /** An optional title, 1–100 characters on one line. */
    pub title: Option<String>,
    /** When it started, if it already happened; `null` for now. */
    pub started_at: Option<TimestampDto>,
    /**
     * A session to repeat: its exercises and, without a `title`, its title
     * are copied. Its sets are not.
     */
    pub repeat: Option<String>,
}

impl NewSessionDto {
    /**
     * The command to start it. The engine's clock dates it unless the user
     * entered a start, which can't be after `now`.
     */
    pub(crate) fn start(&self, now: Timestamp) -> Result<StartSession, Invalid> {
        Ok(StartSession {
            started_at: self
                .started_at
                .map(|at| at.entered_by(now, "startedAt"))
                .transpose()?,
            template: None,
            title: title(self.title.as_deref())?,
            repeat: self
                .repeat
                .as_deref()
                .map(|id| session_id(id, "repeat"))
                .transpose()?,
            source: Source::Manual,
        })
    }
}

/** A title the user typed, if any. */
fn title(raw: Option<&str>) -> Result<Option<Name>, Invalid> {
    raw.map(Name::new)
        .transpose()
        .map_err(|e| Invalid::new("title", e))
}

/**
 * The complete new details of a session: a `null` title or note clears it.
 * Only `endedAt` is different, because an edit never reopens a session.
 */
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionChangesDto {
    /** Its title, 1–100 characters on one line. */
    pub title: Option<String>,
    /** A note on the whole session. */
    pub note: Option<String>,
    /** When it started. */
    pub started_at: TimestampDto,
    /** When it ended; `null` keeps the end as it is. */
    pub ended_at: Option<TimestampDto>,
}

impl SessionChangesDto {
    /** The command to apply them. Neither time can be after `now`. */
    pub(crate) fn edit(&self, session: SessionId, now: Timestamp) -> Result<EditSession, Invalid> {
        Ok(EditSession {
            session,
            title: title(self.title.as_deref())?,
            note: self
                .note
                .as_deref()
                .map(Note::new)
                .transpose()
                .map_err(|e| Invalid::new("note", e))?,
            started_at: self.started_at.entered_by(now, "startedAt")?,
            ended_at: self
                .ended_at
                .map(|at| at.entered_by(now, "endedAt"))
                .transpose()?,
        })
    }
}

/** One exercise as performed in a session, with its sets in order. */
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SessionEntryDto {
    /** The entry's ID: commands name the entry, not the exercise (DD-15). */
    pub id: String,
    /** The exercise performed. */
    pub exercise: String,
    /** The tracking mode every set here uses. */
    pub mode: TrackingModeDto,
    /** A note on this exercise for this session. */
    pub note: Option<String>,
    /** The sets, in the order performed. */
    pub sets: Vec<LoggedSetDto>,
}

impl From<&SessionExercise> for SessionEntryDto {
    fn from(entry: &SessionExercise) -> Self {
        Self {
            id: entry.id().to_string(),
            exercise: entry.exercise().to_string(),
            mode: entry.mode().into(),
            note: entry.note().map(|n| n.as_str().to_owned()),
            sets: entry.sets().iter().map(LoggedSetDto::from).collect(),
        }
    }
}

/** A whole session. */
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SessionDto {
    /** The session's ID. */
    pub id: String,
    /** When it started. */
    pub started_at: TimestampDto,
    /** When it ended, or `null` while in progress. */
    pub ended_at: Option<TimestampDto>,
    /** Its title, if any. */
    pub title: Option<String>,
    /** A note on the whole session. */
    pub note: Option<String>,
    /** The template it came from. */
    pub template: Option<String>,
    /** Whether it is marked as a deload. */
    pub deload: bool,
    /** Typed in, or imported. */
    pub source: SourceDto,
    /** The exercises, in order. */
    pub entries: Vec<SessionEntryDto>,
}

impl From<&Session> for SessionDto {
    fn from(session: &Session) -> Self {
        Self {
            id: session.id().to_string(),
            started_at: session.started_at().into(),
            ended_at: session.ended_at().map(TimestampDto::from),
            title: session.title().map(|t| t.as_str().to_owned()),
            note: session.note().map(|n| n.as_str().to_owned()),
            template: session.template().map(|t| t.to_string()),
            deload: session.is_deload(),
            source: session.source().into(),
            entries: session
                .exercises()
                .iter()
                .map(SessionEntryDto::from)
                .collect(),
        }
    }
}

/** A session in a list: what it was, without its sets. */
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SessionSummaryDto {
    /** The session's ID. */
    pub id: String,
    /** When it started. */
    pub started_at: TimestampDto,
    /** When it ended, or `null` while in progress. */
    pub ended_at: Option<TimestampDto>,
    /** The template it came from. */
    pub template: Option<String>,
    /** Whether it is marked as a deload. */
    pub deload: bool,
    /** Its title, if any. */
    pub title: Option<String>,
    /** The exercise of each entry, in order; one done twice is there twice. */
    pub exercises: Vec<String>,
    /** How many sets were logged, warm-ups included. */
    pub sets: u32,
}

impl From<&SessionSummary> for SessionSummaryDto {
    fn from(summary: &SessionSummary) -> Self {
        let header = summary.header;
        Self {
            id: header.id.to_string(),
            started_at: header.started_at.into(),
            ended_at: header.ended_at.map(TimestampDto::from),
            template: header.template.map(|t| t.to_string()),
            deload: header.deload,
            title: summary.title.as_ref().map(|t| t.as_str().to_owned()),
            exercises: summary
                .exercises
                .iter()
                .map(ExerciseId::to_string)
                .collect(),
            sets: u32::try_from(summary.sets).unwrap_or(u32::MAX),
        }
    }
}

/**
 * Where the next history page starts: the start time and ID of the last
 * session already shown (keyset pagination, T-6).
 */
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionCursorDto {
    /** The last shown session's start. */
    pub started_at: TimestampDto,
    /** The last shown session's ID. */
    pub id: String,
}

impl TryFrom<SessionCursorDto> for (Timestamp, SessionId) {
    type Error = Invalid;

    fn try_from(dto: SessionCursorDto) -> Result<Self, Invalid> {
        let at = Timestamp::try_from(dto.started_at).map_err(|e| e.within("startedAt"))?;
        Ok((at, session_id(&dto.id, "id")?))
    }
}

/** One page of history, newest first. */
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SessionPageDto {
    /** The sessions, newest first. */
    pub sessions: Vec<SessionSummaryDto>,
    /**
     * The cursor for the next page, or `null` when this page wasn't full
     * and so was the last.
     */
    pub next: Option<SessionCursorDto>,
}

impl SessionPageDto {
    /** A page read with `limit`: full means there may be more. */
    pub fn new(summaries: &[SessionSummary], limit: u16) -> Self {
        let full = summaries.len() == usize::from(limit);
        Self {
            sessions: summaries.iter().map(SessionSummaryDto::from).collect(),
            next: summaries
                .last()
                .filter(|_| full)
                .map(|last| SessionCursorDto {
                    started_at: last.header.started_at.into(),
                    id: last.header.id.to_string(),
                }),
        }
    }
}
