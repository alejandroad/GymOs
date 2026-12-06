/*! Logging, correcting and listing runs (product §3.6). */

use gymos_domain::{ActivityId, ActivityKind, Timestamp};
use gymos_engine::{CommandOutcome, DeleteActivity, EditActivity, GymOs, Ports};

use super::{execute, expect_done, invalid, unexpected};
use crate::dto::{self, RunCursorDto, RunPageDto, RunValues, RunValuesDto, TimestampDto};
use crate::error::{self, IpcError};

/**
 * Logs a run and returns its ID. Without `started_at`, it just ended.
 *
 * # Errors
 *
 * `INVALID_INPUT` for a malformed ID or a value the domain rejects;
 * `MOVING_EXCEEDS_ELAPSED` or `MAX_HEART_RATE_BELOW_AVERAGE` if two values
 * don't fit together; `STORAGE_FAILED` if the store fails.
 */
pub fn log_run<P: Ports>(
    os: &GymOs<P>,
    command_id: &str,
    started_at: Option<TimestampDto>,
    run: RunValuesDto,
) -> Result<String, IpcError> {
    const COMMAND: &str = "log_run";
    let parse = || {
        let id = dto::command_id(command_id)?;
        let started_at = started_at
            .map(Timestamp::try_from)
            .transpose()
            .map_err(|e| e.within("startedAt"))?;
        let run = RunValues::try_from(run).map_err(|e| e.within("run"))?;
        Ok::<_, dto::Invalid>((id, run.log(started_at)))
    };
    let (id, log) = parse().map_err(|e| invalid(COMMAND, &e))?;
    let outcome = execute(os, COMMAND, id, log)?;
    let CommandOutcome::ActivityLogged(run) = outcome else {
        return Err(unexpected(COMMAND, outcome));
    };
    Ok(run.to_string())
}

/**
 * Replaces everything recorded about a run with complete new values.
 *
 * # Errors
 *
 * As for [`log_run`], plus `ACTIVITY_NOT_FOUND`.
 */
pub fn edit_run<P: Ports>(
    os: &GymOs<P>,
    command_id: &str,
    run: &str,
    started_at: TimestampDto,
    values: RunValuesDto,
) -> Result<(), IpcError> {
    const COMMAND: &str = "edit_run";
    let parse = || {
        let id = dto::command_id(command_id)?;
        let activity = dto::activity_id(run, "run")?;
        let started_at = Timestamp::try_from(started_at).map_err(|e| e.within("startedAt"))?;
        let values = RunValues::try_from(values).map_err(|e| e.within("values"))?;
        Ok::<_, dto::Invalid>((
            id,
            EditActivity {
                activity,
                started_at,
                elapsed: values.elapsed,
                details: values.details,
            },
        ))
    };
    let (id, edit) = parse().map_err(|e| invalid(COMMAND, &e))?;
    expect_done(
        COMMAND,
        execute(os, COMMAND, id, edit)?,
        CommandOutcome::ActivityEdited,
    )
}

/**
 * Deletes a run.
 *
 * # Errors
 *
 * `INVALID_INPUT` for a malformed ID; `ACTIVITY_NOT_FOUND`;
 * `STORAGE_FAILED` if the store fails.
 */
pub fn delete_run<P: Ports>(os: &GymOs<P>, command_id: &str, run: &str) -> Result<(), IpcError> {
    const COMMAND: &str = "delete_run";
    let parse = || {
        Ok::<_, dto::Invalid>((
            dto::command_id(command_id)?,
            DeleteActivity {
                activity: dto::activity_id(run, "run")?,
            },
        ))
    };
    let (id, delete) = parse().map_err(|e| invalid(COMMAND, &e))?;
    expect_done(
        COMMAND,
        execute(os, COMMAND, id, delete)?,
        CommandOutcome::ActivityDeleted,
    )
}

/**
 * One page of runs, newest first, starting after `cursor`.
 *
 * # Errors
 *
 * `INVALID_INPUT` for a malformed cursor or a `limit` outside 1–200;
 * `DATA_CORRUPT` or `STORAGE_FAILED` if the store fails.
 */
pub fn list_runs<P: Ports>(
    os: &GymOs<P>,
    cursor: Option<RunCursorDto>,
    limit: u32,
) -> Result<RunPageDto, IpcError> {
    const COMMAND: &str = "list_runs";
    let parse = || {
        let cursor = cursor
            .map(<(Timestamp, ActivityId)>::try_from)
            .transpose()
            .map_err(|e| e.within("cursor"))?;
        Ok::<_, dto::Invalid>((cursor, dto::page_limit(limit)?))
    };
    let (cursor, limit) = parse().map_err(|e| invalid(COMMAND, &e))?;
    let runs = os
        .activities_before(ActivityKind::Run, cursor, limit)
        .map_err(|e| error::report(COMMAND, &e))?;
    Ok(RunPageDto::new(&runs, limit))
}
