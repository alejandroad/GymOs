/*! `DeleteSession`: removes a whole session. */

use gymos_domain::SessionId;

use crate::command::{CommandId, CommandOutcome};
use crate::error::EngineError;
use crate::gymos::GymOs;
use crate::load;
use crate::ports::{Ports, WriteTx};

/**
 * Removes a session with its entries and sets. Later sessions that were
 * compared with it are compared with an older one from then on, because
 * verdicts are computed on read (DD-15).
 */
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeleteSession {
    /** The session to remove. */
    pub session: SessionId,
}

pub(super) fn run<P: Ports>(
    os: &GymOs<P>,
    id: CommandId,
    command: DeleteSession,
) -> Result<CommandOutcome, EngineError> {
    super::write(os, id, |tx| {
        load::session(tx, command.session)?;
        tx.delete_session(command.session)?;
        Ok(CommandOutcome::SessionDeleted)
    })
}
