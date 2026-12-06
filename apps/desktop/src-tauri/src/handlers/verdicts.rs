/*! "Last time" and session verdicts, computed on read (DD-15). */

use gymos_engine::{GymOs, Ports};

use super::invalid;
use crate::dto::{self, BaselineDto, SessionVerdictsDto};
use crate::error::{self, IpcError};

/**
 * One verdict per entry of `session`, with each baseline and signal.
 *
 * # Errors
 *
 * `INVALID_INPUT` for a malformed ID; `SESSION_NOT_FOUND` or
 * `EXERCISE_NOT_FOUND`; `DATA_INCONSISTENT` if stored data doesn't fit
 * together; `DATA_CORRUPT` or `STORAGE_FAILED` if the store fails.
 */
pub fn session_verdicts<P: Ports>(
    os: &GymOs<P>,
    session: &str,
) -> Result<SessionVerdictsDto, IpcError> {
    const COMMAND: &str = "session_verdicts";
    let session = dto::session_id(session, "session").map_err(|e| invalid(COMMAND, &e))?;
    let verdicts = os
        .session_verdicts(session)
        .map_err(|e| error::report(COMMAND, &e))?;
    Ok(SessionVerdictsDto::from(&verdicts))
}

/**
 * What an entry is compared with, sets included, or `None` the first time.
 * It is the same baseline its verdict will use.
 *
 * # Errors
 *
 * `INVALID_INPUT` for a malformed ID; `SESSION_NOT_FOUND` or
 * `ENTRY_NOT_FOUND`; `DATA_CORRUPT` or `STORAGE_FAILED` if the store fails.
 */
pub fn last_time<P: Ports>(
    os: &GymOs<P>,
    session: &str,
    entry: &str,
) -> Result<Option<BaselineDto>, IpcError> {
    const COMMAND: &str = "last_time";
    let parse = || {
        Ok::<_, dto::Invalid>((
            dto::session_id(session, "session")?,
            dto::entry_id(entry, "entry")?,
        ))
    };
    let (session, entry) = parse().map_err(|e| invalid(COMMAND, &e))?;
    let baseline = os
        .last_time(session, entry)
        .map_err(|e| error::report(COMMAND, &e))?;
    Ok(baseline.as_ref().map(BaselineDto::from))
}
