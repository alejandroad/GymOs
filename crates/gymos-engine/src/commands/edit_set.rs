/*! `EditSet`: corrects a logged set. */

use gymos_domain::{
    Effort, LoggedSet, Note, SessionExerciseId, SessionId, SetId, SetMetrics, SetType,
};

use crate::command::{CommandId, CommandOutcome};
use crate::error::{EngineError, Missing};
use crate::gymos::GymOs;
use crate::load;
use crate::ports::{Ports, WriteTx};

/**
 * Replaces everything that was recorded for one set. The set keeps its ID
 * and its place in the entry.
 *
 * The command carries the set's **complete** new values, not only the
 * changed ones, so leaving out the effort or the note clears it.
 */
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditSet {
    /** The session the entry belongs to. Finished sessions stay editable. */
    pub session: SessionId,
    /** The entry the set belongs to. */
    pub entry: SessionExerciseId,
    /** The set to correct. */
    pub set: SetId,
    /** The role the set played. */
    pub set_type: SetType,
    /** What was measured. Must match the entry's tracking mode. */
    pub metrics: SetMetrics,
    /** RPE or RIR, if recorded. */
    pub effort: Option<Effort>,
    /** A note on the set. */
    pub note: Option<Note>,
}

pub(super) fn run<P: Ports>(
    os: &GymOs<P>,
    id: CommandId,
    command: EditSet,
) -> Result<CommandOutcome, EngineError> {
    super::write(os, id, |tx| {
        let mut session = load::session(tx, command.session)?;
        let corrected = LoggedSet {
            id: command.set,
            set_type: command.set_type,
            metrics: command.metrics,
            effort: command.effort,
            note: command.note,
        };
        load::entry_mut(&mut session, command.entry)?
            .replace_set(corrected)?
            .ok_or(EngineError::NotFound(Missing::Set {
                entry: command.entry,
                set: command.set,
            }))?;
        tx.save_session(&session)?;
        Ok(CommandOutcome::SetEdited)
    })
}
