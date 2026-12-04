/*! The exercise catalog: list, create and update. */

use gymos_engine::{CommandOutcome, CreateExercise, GymOs, Ports, UpdateExercise};

use super::{execute, expect_done, invalid, unexpected};
use crate::dto::{self, ExerciseChanges, ExerciseChangesDto, ExerciseDto, NewExerciseDto};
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
    let outcome = execute(os, COMMAND, id, create)?;
    let CommandOutcome::ExerciseCreated(exercise) = outcome else {
        return Err(unexpected(COMMAND, outcome));
    };
    Ok(exercise.to_string())
}

/**
 * Replaces an exercise's name and scheme. Its tracking mode can't change.
 *
 * # Errors
 *
 * `INVALID_INPUT` for a malformed ID or a rejected name or scheme;
 * `EXERCISE_NOT_FOUND`; `STORAGE_FAILED` if the store fails.
 */
pub fn update_exercise<P: Ports>(
    os: &GymOs<P>,
    command_id: &str,
    exercise: &str,
    changes: ExerciseChangesDto,
) -> Result<(), IpcError> {
    const COMMAND: &str = "update_exercise";
    let parse = || {
        let id = dto::command_id(command_id)?;
        let exercise = dto::exercise_id(exercise, "exercise")?;
        let changes = ExerciseChanges::try_from(changes).map_err(|e| e.within("changes"))?;
        Ok::<_, dto::Invalid>((
            id,
            UpdateExercise {
                exercise,
                name: changes.name,
                scheme: changes.scheme,
            },
        ))
    };
    let (id, update) = parse().map_err(|e| invalid(COMMAND, &e))?;
    expect_done(
        COMMAND,
        execute(os, COMMAND, id, update)?,
        CommandOutcome::ExerciseUpdated,
    )
}
