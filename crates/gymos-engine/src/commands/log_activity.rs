/*! `LogActivity`: records a run, ride or any other activity. */

use gymos_domain::{
    Activity, ActivityDetails, ActivityId, ActivityKind, ElapsedTime, Source, Timestamp,
};

use crate::command::{CommandId, CommandOutcome};
use crate::error::EngineError;
use crate::gymos::GymOs;
use crate::ports::{Clock, IdGen, Ports, WriteTx};

/**
 * Records one activity. Its ID is returned in
 * [`CommandOutcome::ActivityLogged`].
 */
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogActivity {
    /** What kind of activity it was. */
    pub kind: ActivityKind,
    /**
     * When it started. `None` means it just ended, so it started its
     * elapsed time ago.
     */
    pub started_at: Option<Timestamp>,
    /** Total time from start to finish, including stops. */
    pub elapsed: ElapsedTime,
    /** The optional details. Must make sense for the kind. */
    pub details: ActivityDetails,
    /** Typed in, or imported. */
    pub source: Source,
}

pub(super) fn run<P: Ports>(
    os: &GymOs<P>,
    id: CommandId,
    command: LogActivity,
) -> Result<CommandOutcome, EngineError> {
    super::write(os, id, |tx| {
        let started_at = command.started_at.unwrap_or_else(|| {
            let now = os.clock.now();
            let elapsed_ms = i64::from(command.elapsed.seconds()) * 1_000;
            Timestamp::new(now.unix_millis().saturating_sub(elapsed_ms), now.offset())
        });
        let activity = Activity::new(
            ActivityId::from_uuid(os.ids.next_id()),
            command.kind,
            started_at,
            command.elapsed,
            command.details,
            command.source,
        )?;
        tx.save_activity(&activity)?;
        Ok(CommandOutcome::ActivityLogged(activity.id()))
    })
}
