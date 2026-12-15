/*! Logging a session, and reading it and the history back. */

use gymos_domain::{SessionId, Timestamp};
use gymos_engine::{AddExercise, CommandOutcome, FinishSession, GymOs, LogSet, Ports, SetDeload};

use super::{execute, expect_done, invalid, unexpected};
use crate::dto::{
    self, NewSessionDto, NewSet, NewSetDto, SessionChangesDto, SessionCursorDto, SessionDto,
    SessionPageDto, SessionSummaryDto, TimestampDto,
};
use crate::error::{self, IpcError};

/**
 * Starts a session, empty or repeating a past one, and returns its ID.
 * Without a `startedAt` it starts now, on the engine's clock.
 *
 * # Errors
 *
 * `INVALID_INPUT` for a malformed ID, a rejected title, or a start after
 * `now`; `SESSION_NOT_FOUND` if the one to repeat is missing;
 * `STORAGE_FAILED` if the store fails.
 */
pub fn start_session<P: Ports>(
    os: &GymOs<P>,
    now: Timestamp,
    command_id: &str,
    session: &NewSessionDto,
) -> Result<String, IpcError> {
    const COMMAND: &str = "start_session";
    let id = dto::command_id(command_id).map_err(|e| invalid(COMMAND, &e))?;
    let start = session
        .start(now)
        .map_err(|e| invalid(COMMAND, &e.within("session")))?;
    let outcome = execute(os, COMMAND, id, start)?;
    let CommandOutcome::SessionStarted(session) = outcome else {
        return Err(unexpected(COMMAND, outcome));
    };
    Ok(session.to_string())
}

/**
 * Adds an entry for `exercise` to `session` and returns the entry's ID.
 *
 * # Errors
 *
 * `INVALID_INPUT` for a malformed ID; `SESSION_NOT_FOUND` or
 * `EXERCISE_NOT_FOUND`; `STORAGE_FAILED` if the store fails.
 */
pub fn add_exercise<P: Ports>(
    os: &GymOs<P>,
    command_id: &str,
    session: &str,
    exercise: &str,
) -> Result<String, IpcError> {
    const COMMAND: &str = "add_exercise";
    let parse = || {
        Ok::<_, dto::Invalid>((
            dto::command_id(command_id)?,
            AddExercise {
                session: dto::session_id(session, "session")?,
                exercise: dto::exercise_id(exercise, "exercise")?,
            },
        ))
    };
    let (id, add) = parse().map_err(|e| invalid(COMMAND, &e))?;
    let outcome = execute(os, COMMAND, id, add)?;
    let CommandOutcome::ExerciseAdded(entry) = outcome else {
        return Err(unexpected(COMMAND, outcome));
    };
    Ok(entry.to_string())
}

/**
 * Appends a set to one entry of a session and returns the set's ID. A
 * replay with the same command ID returns the same set ID and adds
 * nothing (S-7).
 *
 * # Errors
 *
 * `INVALID_INPUT` for a malformed ID or a value the domain rejects;
 * `SESSION_NOT_FOUND` or `ENTRY_NOT_FOUND`; `MODE_MISMATCH` if the set
 * doesn't fit the exercise's tracking mode; `STORAGE_FAILED` if the store
 * fails.
 */
pub fn log_set<P: Ports>(
    os: &GymOs<P>,
    command_id: &str,
    session: &str,
    entry: &str,
    set: NewSetDto,
) -> Result<String, IpcError> {
    const COMMAND: &str = "log_set";
    let parse = || {
        let id = dto::command_id(command_id)?;
        let session = dto::session_id(session, "session")?;
        let entry = dto::entry_id(entry, "entry")?;
        let set = NewSet::try_from(set).map_err(|e| e.within("set"))?;
        Ok::<_, dto::Invalid>((
            id,
            LogSet {
                session,
                entry,
                set_type: set.set_type,
                metrics: set.metrics,
                effort: set.effort,
                note: set.note,
            },
        ))
    };
    let (id, log) = parse().map_err(|e| invalid(COMMAND, &e))?;
    let outcome = execute(os, COMMAND, id, log)?;
    let CommandOutcome::SetLogged(set) = outcome else {
        return Err(unexpected(COMMAND, outcome));
    };
    Ok(set.to_string())
}

/**
 * Marks or unmarks a session as a deload.
 *
 * # Errors
 *
 * `INVALID_INPUT` for a malformed ID; `SESSION_NOT_FOUND`;
 * `STORAGE_FAILED` if the store fails.
 */
pub fn set_deload<P: Ports>(
    os: &GymOs<P>,
    command_id: &str,
    session: &str,
    deload: bool,
) -> Result<(), IpcError> {
    const COMMAND: &str = "set_deload";
    let parse = || {
        Ok::<_, dto::Invalid>((
            dto::command_id(command_id)?,
            SetDeload {
                session: dto::session_id(session, "session")?,
                deload,
            },
        ))
    };
    let (id, mark) = parse().map_err(|e| invalid(COMMAND, &e))?;
    expect_done(
        COMMAND,
        execute(os, COMMAND, id, mark)?,
        CommandOutcome::DeloadSet,
    )
}

/**
 * Finishes a session and removes the exercises nothing was logged for
 * (W-4); the screen says so before. Without `ended_at` it ends now, on the
 * engine's clock. On a finished session, this moves its end.
 *
 * # Errors
 *
 * `INVALID_INPUT` for a malformed ID or an end after `now`;
 * `SESSION_NOT_FOUND`; `ENDS_BEFORE_START` if it would end before it
 * starts; `STORAGE_FAILED` if the store fails.
 */
pub fn finish_session<P: Ports>(
    os: &GymOs<P>,
    now: Timestamp,
    command_id: &str,
    session: &str,
    ended_at: Option<TimestampDto>,
) -> Result<(), IpcError> {
    const COMMAND: &str = "finish_session";
    let parse = || {
        Ok::<_, dto::Invalid>((
            dto::command_id(command_id)?,
            FinishSession {
                session: dto::session_id(session, "session")?,
                ended_at: ended_at
                    .map(|at| at.entered_by(now, "endedAt"))
                    .transpose()?,
                remove_empty: true,
            },
        ))
    };
    let (id, finish) = parse().map_err(|e| invalid(COMMAND, &e))?;
    expect_done(
        COMMAND,
        execute(os, COMMAND, id, finish)?,
        CommandOutcome::SessionFinished,
    )
}

/**
 * Replaces a session's title, note and times.
 *
 * # Errors
 *
 * `INVALID_INPUT` for a malformed ID, a rejected value or a time after
 * `now`; `SESSION_NOT_FOUND`; `ENDS_BEFORE_START` if it would end before it
 * starts; `SESSION_NOT_FINISHED` if an end is given for a session in
 * progress; `STORAGE_FAILED` if the store fails.
 */
pub fn edit_session<P: Ports>(
    os: &GymOs<P>,
    now: Timestamp,
    command_id: &str,
    session: &str,
    changes: &SessionChangesDto,
) -> Result<(), IpcError> {
    const COMMAND: &str = "edit_session";
    let parse = || {
        let id = dto::command_id(command_id)?;
        let session = dto::session_id(session, "session")?;
        let edit = changes
            .edit(session, now)
            .map_err(|e| e.within("changes"))?;
        Ok::<_, dto::Invalid>((id, edit))
    };
    let (id, edit) = parse().map_err(|e| invalid(COMMAND, &e))?;
    expect_done(
        COMMAND,
        execute(os, COMMAND, id, edit)?,
        CommandOutcome::SessionEdited,
    )
}

/**
 * One whole session, with its entries and sets.
 *
 * # Errors
 *
 * `INVALID_INPUT` for a malformed ID; `SESSION_NOT_FOUND`; `DATA_CORRUPT`
 * or `STORAGE_FAILED` if the store fails.
 */
pub fn get_session<P: Ports>(os: &GymOs<P>, session: &str) -> Result<SessionDto, IpcError> {
    const COMMAND: &str = "get_session";
    let session = dto::session_id(session, "session").map_err(|e| invalid(COMMAND, &e))?;
    let session = os
        .session(session)
        .map_err(|e| error::report(COMMAND, &e))?;
    Ok(SessionDto::from(&session))
}

/**
 * One page of history, newest first, starting after `cursor`.
 *
 * # Errors
 *
 * `INVALID_INPUT` for a malformed cursor or a `limit` outside 1–200;
 * `DATA_CORRUPT` or `STORAGE_FAILED` if the store fails.
 */
pub fn list_sessions<P: Ports>(
    os: &GymOs<P>,
    cursor: Option<SessionCursorDto>,
    limit: u32,
) -> Result<SessionPageDto, IpcError> {
    const COMMAND: &str = "list_sessions";
    let parse = || {
        let cursor = cursor
            .map(<(Timestamp, SessionId)>::try_from)
            .transpose()
            .map_err(|e| e.within("cursor"))?;
        Ok::<_, dto::Invalid>((cursor, dto::page_limit(limit)?))
    };
    let (cursor, limit) = parse().map_err(|e| invalid(COMMAND, &e))?;
    let summaries = os
        .sessions_before(cursor, limit)
        .map_err(|e| error::report(COMMAND, &e))?;
    Ok(SessionPageDto::new(&summaries, limit))
}

/**
 * Every session in progress, newest first. There can be several, and one
 * can be older than a finished session.
 *
 * # Errors
 *
 * `DATA_CORRUPT` or `STORAGE_FAILED` if the store fails.
 */
pub fn unfinished_sessions<P: Ports>(os: &GymOs<P>) -> Result<Vec<SessionSummaryDto>, IpcError> {
    const COMMAND: &str = "unfinished_sessions";
    let summaries = os
        .unfinished_sessions()
        .map_err(|e| error::report(COMMAND, &e))?;
    Ok(summaries.iter().map(SessionSummaryDto::from).collect())
}
