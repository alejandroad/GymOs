/*! The exercise catalog: list and create. */

use gymos_engine::{CommandOutcome, CreateExercise, GymOs, Ports};

use super::{execute, invalid, unexpected};
use crate::dto::{self, ExerciseDto, NewExerciseDto};
use crate::error::{self, IpcError};

/**
 * Every exercise, ordered by name (`GymOs::exercises`).
 *
 * # Errors
 *
 * `DATA_CORRUPT` or `STORAGE_FAILED` if the store fails.
 */
pub fn list_exercises<P: Ports>(os: &GymOs<P>) -> Result<Vec<ExerciseDto>, IpcError> {
    let exercises = os
        .exercises()
        .map_err(|e| error::report("list_exercises", &e))?;
    Ok(exercises.iter().map(ExerciseDto::from).collect())
}

/**
 * Creates an exercise and returns its ID.
 *
 * # Errors
 *
 * `INVALID_INPUT` for a malformed command ID or a rejected name or scheme;
 * `STORAGE_FAILED` if the store fails.
 */
pub fn create_exercise<P: Ports>(
    os: &GymOs<P>,
    command_id: &str,
    exercise: NewExerciseDto,
) -> Result<String, IpcError> {
    const COMMAND: &str = "create_exercise";
    let id = dto::command_id(command_id).map_err(|e| invalid(COMMAND, &e))?;
    let create =
        CreateExercise::try_from(exercise).map_err(|e| invalid(COMMAND, &e.within("exercise")))?;
    match execute(os, COMMAND, id, create)? {
        CommandOutcome::ExerciseCreated(exercise) => Ok(exercise.to_string()),
        outcome @ (CommandOutcome::SessionStarted(_)
        | CommandOutcome::ExerciseAdded(_)
        | CommandOutcome::SetLogged(_)
        | CommandOutcome::SessionFinished
        | CommandOutcome::DeloadSet) => Err(unexpected(COMMAND, outcome)),
    }
}
