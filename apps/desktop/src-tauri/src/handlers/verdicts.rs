/*! Session verdicts, computed on read (DD-15). */

use gymos_engine::{GymOs, Ports};

use super::invalid;
use crate::dto::{self, SessionVerdictsDto};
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
