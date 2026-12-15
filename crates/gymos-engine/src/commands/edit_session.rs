/*! `EditSession`: corrects what a session is called and when it happened. */

use gymos_domain::{Name, Note, SessionId, Timestamp};

use crate::command::{CommandId, CommandOutcome};
use crate::error::EngineError;
use crate::gymos::GymOs;
use crate::load;
use crate::ports::{Ports, WriteTx};

/**
 * Replaces a session's title, note and times. The values are complete, as
 * in [`EditSet`](crate::EditSet): a title or note left out is cleared. The
 * exception is the end time.
 *
 * Moving the start can change which session is "last time" for others.
 * Verdicts are computed on read (DD-15), so they follow at once.
 */
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditSession {
    /** The session to correct. */
    pub session: SessionId,
    /** Its title. `None` clears it. */
    pub title: Option<Name>,
    /** Its note. `None` clears it. */
    pub note: Option<Note>,
    /** When it started. */
    pub started_at: Timestamp,
    /**
     * When it ended. `None` keeps the end as it is, which is the only
     * choice for a session in progress: this command never finishes or
     * reopens one.
     */
    pub ended_at: Option<Timestamp>,
}

pub(super) fn run<P: Ports>(
    os: &GymOs<P>,
    id: CommandId,
    command: EditSession,
) -> Result<CommandOutcome, EngineError> {
    super::write(os, id, |tx| {
        let mut session = load::session(tx, command.session)?;
        session.reschedule(command.started_at, command.ended_at)?;
        session.set_title(command.title);
        session.set_note(command.note);
        tx.save_session(&session)?;
        Ok(CommandOutcome::SessionEdited)
    })
}
