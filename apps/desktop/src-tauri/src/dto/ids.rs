/*!
 * IDs cross IPC as UUID strings. Outgoing IDs are the canonical lowercase
 * hyphenated form; incoming ones are parsed here and wrapped in the
 * domain's typed ID, so a malformed one is `INVALID_INPUT` naming the
 * argument.
 */

use gymos_domain::{ActivityId, ExerciseId, SessionExerciseId, SessionId, SetId, Uuid};
use gymos_engine::CommandId;

use super::Invalid;

/** A UUID in any form `uuid` accepts; anything else is rejected at `field`. */
fn uuid(raw: &str, field: &str) -> Result<Uuid, Invalid> {
    Uuid::try_parse(raw).map_err(|error| Invalid::new(field, error))
}

/**
 * The caller's command ID (DD-15): generated once per user action and
 * reused on retry.
 *
 * # Errors
 *
 * [`Invalid`] at `commandId` if it isn't a UUID.
 */
pub fn command_id(raw: &str) -> Result<CommandId, Invalid> {
    uuid(raw, "commandId").map(CommandId::from_uuid)
}

/**
 * An exercise ID from the argument named `field`.
 *
 * # Errors
 *
 * [`Invalid`] at `field` if it isn't a UUID.
 */
pub fn exercise_id(raw: &str, field: &str) -> Result<ExerciseId, Invalid> {
    uuid(raw, field).map(ExerciseId::from_uuid)
}

/**
 * A session ID from the argument named `field`.
 *
 * # Errors
 *
 * [`Invalid`] at `field` if it isn't a UUID.
 */
pub fn session_id(raw: &str, field: &str) -> Result<SessionId, Invalid> {
    uuid(raw, field).map(SessionId::from_uuid)
}

/**
 * A session-entry ID from the argument named `field`.
 *
 * # Errors
 *
 * [`Invalid`] at `field` if it isn't a UUID.
 */
pub fn entry_id(raw: &str, field: &str) -> Result<SessionExerciseId, Invalid> {
    uuid(raw, field).map(SessionExerciseId::from_uuid)
}

/**
 * A set ID from the argument named `field`.
 *
 * # Errors
 *
 * [`Invalid`] at `field` if it isn't a UUID.
 */
pub fn set_id(raw: &str, field: &str) -> Result<SetId, Invalid> {
    uuid(raw, field).map(SetId::from_uuid)
}

/**
 * An activity ID from the argument named `field`.
 *
 * # Errors
 *
 * [`Invalid`] at `field` if it isn't a UUID.
 */
pub fn activity_id(raw: &str, field: &str) -> Result<ActivityId, Invalid> {
    uuid(raw, field).map(ActivityId::from_uuid)
}
