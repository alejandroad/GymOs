/*!
 * Reading sessions for history screens: one whole session, or a page of
 * headers, newest first.
 */

use gymos_domain::{Session, SessionId, Timestamp};

use crate::error::EngineError;
use crate::load;
use crate::ports::{ReadTx, SessionHeader};

/** The `session` query: one whole session, which must exist. */
pub(crate) fn session(tx: &impl ReadTx, id: SessionId) -> Result<Session, EngineError> {
    load::session(tx, id)
}

/**
 * The `sessions_before` query: up to `limit` session headers, newest first,
 * strictly after `cursor` in that order (keyset pagination). The store
 * does the paging, so it can use its index on the start time.
 */
pub(crate) fn sessions_before(
    tx: &impl ReadTx,
    cursor: Option<(Timestamp, SessionId)>,
    limit: u16,
) -> Result<Vec<SessionHeader>, EngineError> {
    Ok(tx.sessions_page(cursor, limit)?)
}
