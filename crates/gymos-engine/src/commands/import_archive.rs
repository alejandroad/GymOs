/*! `ImportArchive`: adds everything in a snapshot that isn't stored yet. */

use crate::command::{CommandId, CommandOutcome};
use crate::error::EngineError;
use crate::gymos::GymOs;
use crate::import::{ImportError, ImportPreview, Plan, Snapshot};
use crate::ports::{Ports, WriteTx};

/**
 * Adds what is new in `snapshot`, all of it or nothing (DD-16). Everything
 * the preview checked is checked again inside the transaction.
 */
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportArchive {
    /** What to import. */
    pub snapshot: Snapshot,
    /**
     * What [`GymOs::preview_import`] said would happen. The import is
     * refused if something else would happen by now, so nothing is added
     * that the user didn't agree to.
     */
    pub expected: ImportPreview,
}

pub(super) fn run<P: Ports>(
    os: &GymOs<P>,
    id: CommandId,
    command: &ImportArchive,
) -> Result<CommandOutcome, EngineError> {
    super::write(os, id, |tx| {
        let plan = Plan::new(tx, &command.snapshot)?;
        if let Some(item) = plan.preview.conflict {
            return Err(ImportError::Conflict(item).into());
        }
        if plan.preview != command.expected {
            return Err(ImportError::PreviewChanged.into());
        }
        /* In this order, because each kind may name the one before it. */
        for exercise in plan.exercises {
            tx.save_exercise(exercise)?;
        }
        for session in plan.sessions {
            tx.save_session(session)?;
        }
        for activity in &plan.activities {
            tx.save_activity(activity)?;
        }
        Ok(CommandOutcome::ArchiveImported)
    })
}
