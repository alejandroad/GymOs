/*! `DeleteSet`: removes a logged set. */

use gymos_domain::{SessionExerciseId, SessionId, SetId};

use crate::command::{CommandId, CommandOutcome};
use crate::error::{EngineError, Missing};
use crate::gymos::GymOs;
use crate::load;
use crate::ports::{Ports, WriteTx};

/** Removes one set from a session entry. The entry stays, even if empty. */
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeleteSet {
    /** The session the entry belongs to. Finished sessions stay editable. */
    pub session: SessionId,
    /** The entry the set belongs to. */
    pub entry: SessionExerciseId,
    /** The set to remove. */
    pub set: SetId,
}

pub(super) fn run<P: Ports>(
    os: &GymOs<P>,
    id: CommandId,
    command: DeleteSet,
) -> Result<CommandOutcome, EngineError> {
    super::write(os, id, |tx| {
        let mut session = load::session(tx, command.session)?;
        load::entry_mut(&mut session, command.entry)?
            .remove_set(command.set)
            .ok_or(EngineError::NotFound(Missing::Set {
                entry: command.entry,
                set: command.set,
            }))?;
        tx.save_session(&session)?;
        Ok(CommandOutcome::SetDeleted)
    })
}
