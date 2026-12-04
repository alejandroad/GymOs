/*! Reading recorded activities. */

use gymos_domain::{Activity, ActivityId, ActivityKind, Timestamp};

use crate::error::EngineError;
use crate::ports::ReadTx;

/** One page of activities of one kind, newest first. */
pub(crate) fn activities_before(
    tx: &impl ReadTx,
    kind: ActivityKind,
    cursor: Option<(Timestamp, ActivityId)>,
    limit: u16,
) -> Result<Vec<Activity>, EngineError> {
    Ok(tx.activities_page(kind, cursor, limit)?)
}
