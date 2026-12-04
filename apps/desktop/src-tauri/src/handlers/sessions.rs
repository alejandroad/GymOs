/*! Logging a session, and reading it and the history back. */

use gymos_domain::{SessionId, Timestamp};
use gymos_engine::{
    AddExercise, CommandOutcome, FinishSession, GymOs, LogSet, Ports, SetDeload, StartSession,
};

use super::{execute, invalid, unexpected};
use crate::dto::{
    self, NewSessionDto, NewSet, NewSetDto, SessionCursorDto, SessionDto, SessionPageDto,
};
use crate::error::{self, IpcError};

/**
 * Starts a session now, on the shell's clock, and returns its ID.
 *
 * # Errors
 *
 * `INVALID_INPUT` for a malformed command ID or a rejected title;
 * `STORAGE_FAILED` if the store fails.
 */
pub fn start_session<P: Ports>(
    os: &GymOs<P>,
    command_id: &str,
    session: NewSessionDto,
) -> Result<String, IpcError> {
    const COMMAND: &str = "start_session";
    let id = dto::command_id(command_id).map_err(|e| invalid(COMMAND, &e))?;
    let start =
        StartSession::try_from(session).map_err(|e| invalid(COMMAND, &e.within("session")))?;
    match execute(os, COMMAND, id, start)? {
        CommandOutcome::SessionStarted(session) => Ok(session.to_string()),
        outcome @ (CommandOutcome::ExerciseCreated(_)
        | CommandOutcome::ExerciseAdded(_)
        | CommandOutcome::SetLogged(_)
        | CommandOutcome::SessionFinished
        | CommandOutcome::DeloadSet) => Err(unexpected(COMMAND, outcome)),
    }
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
    match execute(os, COMMAND, id, add)? {
        CommandOutcome::ExerciseAdded(entry) => Ok(entry.to_string()),
        outcome @ (CommandOutcome::ExerciseCreated(_)
        | CommandOutcome::SessionStarted(_)
        | CommandOutcome::SetLogged(_)
        | CommandOutcome::SessionFinished
        | CommandOutcome::DeloadSet) => Err(unexpected(COMMAND, outcome)),
    }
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
    match execute(os, COMMAND, id, log)? {
        CommandOutcome::SetLogged(set) => Ok(set.to_string()),
        outcome @ (CommandOutcome::ExerciseCreated(_)
        | CommandOutcome::SessionStarted(_)
        | CommandOutcome::ExerciseAdded(_)
        | CommandOutcome::SessionFinished
        | CommandOutcome::DeloadSet) => Err(unexpected(COMMAND, outcome)),
    }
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
    match execute(os, COMMAND, id, mark)? {
        CommandOutcome::DeloadSet => Ok(()),
        outcome @ (CommandOutcome::ExerciseCreated(_)
        | CommandOutcome::SessionStarted(_)
        | CommandOutcome::ExerciseAdded(_)
        | CommandOutcome::SetLogged(_)
        | CommandOutcome::SessionFinished) => Err(unexpected(COMMAND, outcome)),
    }
}

/**
 * Finishes a session now, on the shell's clock. On a finished session,
 * this moves its end to now.
 *
 * # Errors
 *
 * `INVALID_INPUT` for a malformed ID; `SESSION_NOT_FOUND`;
 * `ENDS_BEFORE_START` if the clock reads earlier than the start;
 * `STORAGE_FAILED` if the store fails.
 */
pub fn finish_session<P: Ports>(
    os: &GymOs<P>,
    command_id: &str,
    session: &str,
) -> Result<(), IpcError> {
    const COMMAND: &str = "finish_session";
    let parse = || {
        Ok::<_, dto::Invalid>((
            dto::command_id(command_id)?,
            FinishSession {
                session: dto::session_id(session, "session")?,
                ended_at: None,
            },
        ))
    };
    let (id, finish) = parse().map_err(|e| invalid(COMMAND, &e))?;
    match execute(os, COMMAND, id, finish)? {
        CommandOutcome::SessionFinished => Ok(()),
        outcome @ (CommandOutcome::ExerciseCreated(_)
        | CommandOutcome::SessionStarted(_)
        | CommandOutcome::ExerciseAdded(_)
        | CommandOutcome::SetLogged(_)
        | CommandOutcome::DeloadSet) => Err(unexpected(COMMAND, outcome)),
    }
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
    let headers = os
        .sessions_before(cursor, limit)
        .map_err(|e| error::report(COMMAND, &e))?;
    Ok(SessionPageDto::new(&headers, limit))
}
