/*!
 * Reading sessions for the start and history screens: one whole session, a
 * page of summaries, or the sessions still in progress, newest first.
 */

use gymos_domain::{Session, SessionId, Timestamp};

use crate::error::EngineError;
use crate::load;
use crate::ports::{ReadTx, SessionSummary};

/** The `session` query: one whole session, which must exist. */
pub(crate) fn session(tx: &impl ReadTx, id: SessionId) -> Result<Session, EngineError> {
    load::session(tx, id)
}

/**
 * The `sessions_before` query: up to `limit` summaries, newest first,
 * strictly after `cursor` in that order (keyset pagination). The store
 * does the paging, so it can use its index on the start time.
 */
pub(crate) fn sessions_before(
    tx: &impl ReadTx,
    cursor: Option<(Timestamp, SessionId)>,
    limit: u16,
) -> Result<Vec<SessionSummary>, EngineError> {
    Ok(tx.session_summaries(cursor, limit)?)
}

/**
 * The `unfinished_sessions` query: every session in progress, newest first.
 * One may be older than a finished one, since a workout can be logged after
 * it happened.
 */
pub(crate) fn unfinished_sessions(tx: &impl ReadTx) -> Result<Vec<SessionSummary>, EngineError> {
    Ok(tx.unfinished_sessions()?)
}
