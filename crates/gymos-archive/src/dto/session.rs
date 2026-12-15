/*! A session and its entries. */

use std::collections::BTreeSet;

use gymos_domain::{
    Exercise, ExerciseId, Name, Session, SessionError, SessionExercise, SessionExerciseId,
    SessionId, TemplateId, TrackingMode,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::codes::{Code, ModeDto};
use super::each;
use super::object::Object;
use super::set::SetDto;
use super::source::SourceDto;
use super::text::{IdDto, NameDto, NoteDto, TimestampDto};
use crate::ArchiveError;
use crate::path::Path;

/** A workout session. */
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schemars(rename = "Session")]
pub(super) struct SessionDto {
    /** Unique among sessions. */
    id: IdDto,
    /** When it started. */
    started_at: TimestampDto,
    /** When it ended. Left out while it is unfinished. Not before `startedAt`. */
    #[serde(skip_serializing_if = "Option::is_none")]
    ended_at: Option<TimestampDto>,
    /** What the user called it. */
    #[serde(skip_serializing_if = "Option::is_none")]
    title: Option<NameDto>,
    /** The template it was started from. Templates are not in the archive. */
    #[serde(skip_serializing_if = "Option::is_none")]
    template: Option<IdDto>,
    /** Whether the user marked it as a deload. */
    deload: bool,
    /** A note on the whole session. */
    #[serde(skip_serializing_if = "Option::is_none")]
    note: Option<NoteDto>,
    /** Where it came from. */
    source: SourceDto,
    /** The exercises done, in order. */
    entries: Vec<Object<EntryDto>>,
}

/** One exercise within a session. */
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schemars(rename = "Entry")]
struct EntryDto {
    /** Unique among entries. */
    id: IdDto,
    /** The exercise done. */
    exercise: IdDto,
    /** The exercise's tracking mode, which decides the fields of every set. */
    mode: Code<ModeDto>,
    /** A note on this exercise in this session. */
    #[serde(skip_serializing_if = "Option::is_none")]
    note: Option<NoteDto>,
    /** The sets, in order. */
    sets: Vec<Object<SetDto>>,
}

impl SessionDto {
    pub(super) fn from_domain(session: &Session, path: Path<'_>) -> Result<Self, ArchiveError> {
        Ok(Self {
            id: IdDto::write(session.id().as_uuid()),
            started_at: TimestampDto::write(session.started_at(), path.field("startedAt"))?,
            ended_at: session
                .ended_at()
                .map(|at| TimestampDto::write(at, path.field("endedAt")))
                .transpose()?,
            title: session.title().map(NameDto::write),
            template: session.template().map(|id| IdDto::write(id.as_uuid())),
            deload: session.is_deload(),
            note: session.note().map(NoteDto::write),
            source: SourceDto::write(session.source()),
            entries: session
                .exercises()
                .iter()
                .map(|entry| Object(EntryDto::from_domain(entry)))
                .collect(),
        })
    }

    pub(super) fn into_domain(self, path: Path<'_>) -> Result<Session, ArchiveError> {
        let mut session = Session::start(
            SessionId::from_uuid(self.id.read(path.field("id"))?),
            self.started_at.read(path.field("startedAt"))?,
            self.source.read(path.field("source"))?,
        );
        if let Some(ended_at) = self.ended_at {
            let path = path.field("endedAt");
            session
                .finish(ended_at.read(path)?)
                .map_err(|_| path.invalid("is before startedAt"))?;
        }
        session.set_title(
            self.title
                .map(|title| title.read(path.field("title")))
                .transpose()?,
        );
        session.set_template(
            self.template
                .map(|id| id.read(path.field("template")).map(TemplateId::from_uuid))
                .transpose()?,
        );
        session.set_deload(self.deload);
        session.set_note(
            self.note
                .map(|note| note.read(path.field("note")))
                .transpose()?,
        );
        let path = path.field("entries");
        let mut ids = BTreeSet::new();
        let mut entries = Vec::with_capacity(self.entries.len());
        for (index, Object(entry)) in self.entries.into_iter().enumerate() {
            let path = path.item(index);
            let entry = entry.into_domain(path)?;
            if !ids.insert(entry.id()) {
                return Err(path.field("id").invalid("is used twice in this session"));
            }
            entries.push(entry);
        }
        /* The IDs were just checked, so this never fails. */
        session
            .set_exercises(entries)
            .map_err(|_| path.invalid("use an ID twice"))?;
        Ok(session)
    }
}

impl EntryDto {
    fn from_domain(entry: &SessionExercise) -> Self {
        Self {
            id: IdDto::write(entry.id().as_uuid()),
            exercise: IdDto::write(entry.exercise().as_uuid()),
            mode: Code::write(entry.mode()),
            note: entry.note().map(NoteDto::write),
            sets: entry
                .sets()
                .iter()
                .map(|set| Object(SetDto::from_domain(set)))
                .collect(),
        }
    }

    fn into_domain(self, path: Path<'_>) -> Result<SessionExercise, ArchiveError> {
        let id = SessionExerciseId::from_uuid(self.id.read(path.field("id"))?);
        let exercise = ExerciseId::from_uuid(self.exercise.read(path.field("exercise"))?);
        let mode: TrackingMode = self.mode.read(path.field("mode"))?;
        /* The carrier's name is a valid literal, so this never fails. */
        let carrier = carrier(exercise, mode)
            .ok_or_else(|| path.field("exercise").invalid("could not be read"))?;
        let mut entry = SessionExercise::new(id, &carrier);
        entry.set_note(
            self.note
                .map(|note| note.read(path.field("note")))
                .transpose()?,
        );
        let sets = each(self.sets, path.field("sets"), |Object(set), path| {
            set.into_domain(mode, path)
        })?;
        for set in sets {
            /* Each set was just read in this mode, so this never fails. */
            entry
                .push_set(set)
                .map_err(|_: SessionError| path.field("sets").invalid("do not fit the mode"))?;
        }
        Ok(entry)
    }
}

/**
 * `SessionExercise::new` takes an exercise to capture its ID and tracking
 * mode. The entry states both itself, so this builds a value carrying
 * exactly those two. Its name and scheme are never read.
 */
fn carrier(id: ExerciseId, mode: TrackingMode) -> Option<Exercise> {
    Some(Exercise {
        id,
        name: Name::new("entry").ok()?,
        mode,
        scheme: None,
    })
}
