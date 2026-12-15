/*!
 * Command handlers, one file per command.
 *
 * Each handler makes exactly one `store.write` call and does, in order:
 * check whether the command was applied before, load, construct domain
 * values, decide (pure domain rules), persist and record the command with
 * its outcome. Any error rolls the whole write back, including the record
 * of the command, so a failed command can be retried with the same
 * [`CommandId`].
 */

mod add_exercise;
mod create_exercise;
mod delete_activity;
mod delete_session;
mod delete_set;
mod edit_activity;
mod edit_session;
mod edit_set;
mod finish_session;
mod import_archive;
mod log_activity;
mod log_set;
mod remove_exercise;
mod set_deload;
mod start_session;
mod update_exercise;

pub use add_exercise::AddExercise;
pub use create_exercise::CreateExercise;
pub use delete_activity::DeleteActivity;
pub use delete_session::DeleteSession;
pub use delete_set::DeleteSet;
pub use edit_activity::EditActivity;
pub use edit_session::EditSession;
pub use edit_set::EditSet;
pub use finish_session::FinishSession;
pub use import_archive::ImportArchive;
pub use log_activity::LogActivity;
pub use log_set::LogSet;
pub use remove_exercise::RemoveExercise;
pub use set_deload::SetDeload;
pub use start_session::StartSession;
pub use update_exercise::UpdateExercise;

use crate::command::{Command, CommandId, CommandKind, CommandOutcome};
use crate::error::EngineError;
use crate::gymos::GymOs;
use crate::ports::{Ports, Store, WriteTx};

/** Applies one command. */
pub(crate) fn execute<P: Ports>(
    os: &GymOs<P>,
    command: Command,
) -> Result<CommandOutcome, EngineError> {
    match command.kind {
        CommandKind::CreateExercise(c) => create_exercise::run(os, command.id, c),
        CommandKind::StartSession(c) => start_session::run(os, command.id, c),
        CommandKind::AddExercise(c) => add_exercise::run(os, command.id, c),
        CommandKind::LogSet(c) => log_set::run(os, command.id, c),
        CommandKind::FinishSession(c) => finish_session::run(os, command.id, c),
        CommandKind::SetDeload(c) => set_deload::run(os, command.id, c),
        CommandKind::EditSet(c) => edit_set::run(os, command.id, c),
        CommandKind::DeleteSet(c) => delete_set::run(os, command.id, c),
        CommandKind::RemoveExercise(c) => remove_exercise::run(os, command.id, c),
        CommandKind::DeleteSession(c) => delete_session::run(os, command.id, c),
        CommandKind::EditSession(c) => edit_session::run(os, command.id, c),
        CommandKind::UpdateExercise(c) => update_exercise::run(os, command.id, c),
        CommandKind::LogActivity(c) => log_activity::run(os, command.id, c),
        CommandKind::EditActivity(c) => edit_activity::run(os, command.id, c),
        CommandKind::DeleteActivity(c) => delete_activity::run(os, command.id, c),
        CommandKind::ImportArchive(c) => import_archive::run(os, command.id, &c),
    }
}

/**
 * The one write every command makes: runs `apply` and records `id` with
 * its outcome, in the same transaction. If `id` was applied before,
 * `apply` never runs and the stored outcome is returned (S-7).
 */
fn write<P: Ports>(
    os: &GymOs<P>,
    id: CommandId,
    apply: impl FnOnce(&mut <P::Store as Store>::Write<'_>) -> Result<CommandOutcome, EngineError>,
) -> Result<CommandOutcome, EngineError> {
    os.store.write(|tx| {
        if let Some(outcome) = tx.begin_command(id)? {
            return Ok(outcome);
        }
        let outcome = apply(tx)?;
        tx.finish_command(id, outcome)?;
        Ok(outcome)
    })
}
