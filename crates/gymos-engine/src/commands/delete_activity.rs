/*! `DeleteActivity`: removes a recorded activity. */

use gymos_domain::ActivityId;

use crate::command::{CommandId, CommandOutcome};
use crate::error::EngineError;
use crate::gymos::GymOs;
use crate::load;
use crate::ports::{Ports, WriteTx};

/** Removes one activity. A session it was linked to stays. */
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeleteActivity {
    /** The activity to remove. */
    pub activity: ActivityId,
}

pub(super) fn run<P: Ports>(
    os: &GymOs<P>,
    id: CommandId,
    command: DeleteActivity,
) -> Result<CommandOutcome, EngineError> {
    super::write(os, id, |tx| {
        load::activity(tx, command.activity)?;
        tx.delete_activity(command.activity)?;
        Ok(CommandOutcome::ActivityDeleted)
    })
}
