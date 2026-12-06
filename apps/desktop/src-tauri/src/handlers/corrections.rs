/*!
 * Correcting a session: editing and deleting sets, removing an exercise
 * and deleting the whole session (product §3.5). A replay with the same
 * command ID changes nothing (S-7).
 */

use gymos_engine::{
    CommandOutcome, DeleteSession, DeleteSet, EditSet, GymOs, Ports, RemoveExercise,
};

use super::{execute, expect_done, invalid};
use crate::dto::{self, NewSet, NewSetDto};
use crate::error::IpcError;

/**
 * Replaces a logged set with `values`, which are complete: an effort or
 * note left out is cleared (C-3).
 *
 * # Errors
 *
 * `INVALID_INPUT` for a malformed ID or a value the domain rejects;
 * `SESSION_NOT_FOUND`, `ENTRY_NOT_FOUND` or `SET_NOT_FOUND`;
 * `MODE_MISMATCH` if the values don't fit the exercise's tracking mode;
 * `STORAGE_FAILED` if the store fails.
 */
pub fn edit_set<P: Ports>(
    os: &GymOs<P>,
    command_id: &str,
    session: &str,
    entry: &str,
    set: &str,
    values: NewSetDto,
) -> Result<(), IpcError> {
    const COMMAND: &str = "edit_set";
    let parse = || {
        let id = dto::command_id(command_id)?;
        let session = dto::session_id(session, "session")?;
        let entry = dto::entry_id(entry, "entry")?;
        let set = dto::set_id(set, "set")?;
        let values = NewSet::try_from(values).map_err(|e| e.within("values"))?;
        Ok::<_, dto::Invalid>((
            id,
            EditSet {
                session,
                entry,
                set,
                set_type: values.set_type,
                metrics: values.metrics,
                effort: values.effort,
                note: values.note,
            },
        ))
    };
    let (id, edit) = parse().map_err(|e| invalid(COMMAND, &e))?;
    expect_done(
        COMMAND,
        execute(os, COMMAND, id, edit)?,
        CommandOutcome::SetEdited,
    )
}

/**
 * Deletes a logged set.
 *
 * # Errors
 *
 * `INVALID_INPUT` for a malformed ID; `SESSION_NOT_FOUND`,
 * `ENTRY_NOT_FOUND` or `SET_NOT_FOUND`; `STORAGE_FAILED` if the store fails.
 */
pub fn delete_set<P: Ports>(
    os: &GymOs<P>,
    command_id: &str,
    session: &str,
    entry: &str,
    set: &str,
) -> Result<(), IpcError> {
    const COMMAND: &str = "delete_set";
    let parse = || {
        Ok::<_, dto::Invalid>((
            dto::command_id(command_id)?,
            DeleteSet {
                session: dto::session_id(session, "session")?,
                entry: dto::entry_id(entry, "entry")?,
                set: dto::set_id(set, "set")?,
            },
        ))
    };
    let (id, delete) = parse().map_err(|e| invalid(COMMAND, &e))?;
    expect_done(
        COMMAND,
        execute(os, COMMAND, id, delete)?,
        CommandOutcome::SetDeleted,
    )
}

/**
 * Removes an exercise entry, with its sets, from a session.
 *
 * # Errors
 *
 * `INVALID_INPUT` for a malformed ID; `SESSION_NOT_FOUND` or
 * `ENTRY_NOT_FOUND`; `STORAGE_FAILED` if the store fails.
 */
pub fn remove_exercise<P: Ports>(
    os: &GymOs<P>,
    command_id: &str,
    session: &str,
    entry: &str,
) -> Result<(), IpcError> {
    const COMMAND: &str = "remove_exercise";
    let parse = || {
        Ok::<_, dto::Invalid>((
            dto::command_id(command_id)?,
            RemoveExercise {
                session: dto::session_id(session, "session")?,
                entry: dto::entry_id(entry, "entry")?,
            },
        ))
    };
    let (id, remove) = parse().map_err(|e| invalid(COMMAND, &e))?;
    expect_done(
        COMMAND,
        execute(os, COMMAND, id, remove)?,
        CommandOutcome::ExerciseRemoved,
    )
}

/**
 * Deletes a session with everything logged in it.
 *
 * # Errors
 *
 * `INVALID_INPUT` for a malformed ID; `SESSION_NOT_FOUND`;
 * `STORAGE_FAILED` if the store fails.
 */
pub fn delete_session<P: Ports>(
    os: &GymOs<P>,
    command_id: &str,
    session: &str,
) -> Result<(), IpcError> {
    const COMMAND: &str = "delete_session";
    let parse = || {
        Ok::<_, dto::Invalid>((
            dto::command_id(command_id)?,
            DeleteSession {
                session: dto::session_id(session, "session")?,
            },
        ))
    };
    let (id, delete) = parse().map_err(|e| invalid(COMMAND, &e))?;
    expect_done(
        COMMAND,
        execute(os, COMMAND, id, delete)?,
        CommandOutcome::SessionDeleted,
    )
}
