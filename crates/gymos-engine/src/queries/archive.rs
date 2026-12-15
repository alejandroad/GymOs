/*! Reading everything for an export, and comparing an archive with it. */

use gymos_domain::{Session, SessionId, Timestamp};

use crate::error::EngineError;
use crate::import::{ImportPreview, Plan, Snapshot, without_deleted_link};
use crate::load;
use crate::ports::ReadTx;

/** The `export_snapshot` query: every live exercise, session and activity. */
pub(crate) fn export_snapshot(tx: &impl ReadTx) -> Result<Snapshot, EngineError> {
    Ok(Snapshot {
        exercises: tx.exercises()?,
        sessions: sessions(tx)?,
        activities: tx
            .activities()?
            .into_iter()
            .map(|activity| without_deleted_link(tx, activity))
            .collect::<Result<_, _>>()?,
    })
}

/** Every live session, walking the history page by page. */
fn sessions(tx: &impl ReadTx) -> Result<Vec<Session>, EngineError> {
    const PAGE: u16 = 500;
    let mut sessions = Vec::new();
    let mut cursor: Option<(Timestamp, SessionId)> = None;
    loop {
        let page = tx.sessions_page(cursor, PAGE)?;
        for header in &page {
            sessions.push(load::session(tx, header.id)?);
        }
        let Some(last) = page.last() else {
            return Ok(sessions);
        };
        cursor = Some((last.started_at, last.id));
    }
}

/** The `preview_import` query: what importing `snapshot` would do. */
pub(crate) fn preview_import(
    tx: &impl ReadTx,
    snapshot: &Snapshot,
) -> Result<ImportPreview, EngineError> {
    Ok(Plan::new(tx, snapshot)?.preview)
}
