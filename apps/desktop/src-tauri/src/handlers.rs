/*!
 * Command handlers: what each IPC command does, as plain functions generic
 * over the engine's [`Ports`], so tests run them over any store without a
 * Tauri runtime (§6.2).
 *
 * Each one contains no logic (DD-03, DD-06): parse the arguments through
 * the DTO conversions (the validation boundary, DD-08), make exactly one
 * engine call, and map the result. Errors are logged here, where their
 * detail is still known, and only the stable code crosses to the UI.
 */

mod archive;
mod corrections;
mod exercises;
mod records;
mod runs;
mod sessions;
mod verdicts;

pub use archive::{export_archive, import_archive, preview_import};
pub use corrections::{delete_session, delete_set, edit_set, remove_exercise};
pub use exercises::{create_exercise, list_exercises, update_exercise};
pub use records::{medals_of_runs, medals_of_sessions, recent_medals, record_page, records_board};
pub use runs::{delete_run, edit_run, list_runs, log_run};
pub use sessions::{
    add_exercise, edit_session, finish_session, get_session, list_sessions, log_set, set_deload,
    start_session, unfinished_sessions,
};
pub use verdicts::{entry_guide, session_verdicts};

use gymos_engine::{Command, CommandId, CommandKind, CommandOutcome, GymOs, Ports};

use crate::dto::Invalid;
use crate::error::{self, ErrorCode, IpcError};

/**
 * Maps a rejected input. The field is logged at `info`; the domain's
 * detail may quote the value, so it is logged at `debug` only (T-10).
 */
fn invalid(command: &str, error: &Invalid) -> IpcError {
    log::info!("{command}: INVALID_INPUT at {}", error.field());
    log::debug!("{command}: {} rejected: {}", error.field(), error.detail());
    IpcError::invalid_input(error.field())
}

/**
 * Applies one command. The engine makes it idempotent: the same
 * [`CommandId`] returns its first outcome again (DD-15, S-7).
 */
fn execute<P: Ports>(
    os: &GymOs<P>,
    command: &str,
    id: CommandId,
    kind: impl Into<CommandKind>,
) -> Result<CommandOutcome, IpcError> {
    os.execute(Command::new(id, kind))
        .map_err(|e| error::report(command, &e))
}

/**
 * A command returned another command's outcome. The engine replays the
 * outcome stored for a [`CommandId`], so this means the caller reused an
 * ID from a different action: a bug in the caller, reported as `INTERNAL`.
 */
fn unexpected(command: &str, outcome: CommandOutcome) -> IpcError {
    log::error!(
        "{command}: got {outcome:?}, the outcome of another command; was its command ID reused?"
    );
    IpcError::new(ErrorCode::Internal)
}

/** Checks the outcome of a command that returns no ID. */
fn expect_done(
    command: &str,
    outcome: CommandOutcome,
    expected: CommandOutcome,
) -> Result<(), IpcError> {
    if outcome == expected {
        Ok(())
    } else {
        Err(unexpected(command, outcome))
    }
}
