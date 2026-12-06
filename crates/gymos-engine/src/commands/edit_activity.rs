/*! `EditActivity`: corrects a recorded activity. */

use gymos_domain::{Activity, ActivityDetails, ActivityId, ElapsedTime, Timestamp};

use crate::command::{CommandId, CommandOutcome};
use crate::error::EngineError;
use crate::gymos::GymOs;
use crate::load;
use crate::ports::{Ports, WriteTx};

/**
 * Replaces everything recorded about an activity except its ID, its kind
 * and where it came from. The values are complete, as in
 * [`EditSet`](crate::EditSet): a detail left out is cleared.
 */
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditActivity {
    /** The activity to correct. */
    pub activity: ActivityId,
    /** When it started. */
    pub started_at: Timestamp,
    /** Total time from start to finish, including stops. */
    pub elapsed: ElapsedTime,
    /** The optional details. Must make sense for the kind. */
    pub details: ActivityDetails,
}

pub(super) fn run<P: Ports>(
    os: &GymOs<P>,
    id: CommandId,
    command: EditActivity,
) -> Result<CommandOutcome, EngineError> {
    super::write(os, id, |tx| {
        let stored = load::activity(tx, command.activity)?;
        let corrected = Activity::new(
            stored.id(),
            stored.kind(),
            command.started_at,
            command.elapsed,
            command.details,
            stored.source(),
        )?;
        tx.save_activity(&corrected)?;
        Ok(CommandOutcome::ActivityEdited)
    })
}
