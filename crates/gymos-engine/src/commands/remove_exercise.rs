/*! `RemoveExercise`: removes an exercise entry from a session. */

use gymos_domain::{SessionExerciseId, SessionId};

use crate::command::{CommandId, CommandOutcome};
use crate::error::{EngineError, Missing};
use crate::gymos::GymOs;
use crate::load;
use crate::ports::{Ports, WriteTx};

/**
 * Removes one entry, with its sets, from a session. The exercise itself
 * stays in the catalog, and so does any other entry for it.
 */
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RemoveExercise {
    /** The session to remove from. Finished sessions stay editable. */
    pub session: SessionId,
    /** The entry to remove. */
    pub entry: SessionExerciseId,
}

pub(super) fn run<P: Ports>(
    os: &GymOs<P>,
    id: CommandId,
    command: RemoveExercise,
) -> Result<CommandOutcome, EngineError> {
    super::write(os, id, |tx| {
        let mut session = load::session(tx, command.session)?;
        session
            .remove_exercise(command.entry)
            .ok_or(EngineError::NotFound(Missing::Entry {
                session: command.session,
                entry: command.entry,
            }))?;
        tx.save_session(&session)?;
        Ok(CommandOutcome::ExerciseRemoved)
    })
}
