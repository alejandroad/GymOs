/*! `UpdateExercise`: renames an exercise or changes its scheme. */

use gymos_domain::progression::ProgressionScheme;
use gymos_domain::{ExerciseId, Name};

use crate::command::{CommandId, CommandOutcome};
use crate::error::EngineError;
use crate::gymos::GymOs;
use crate::load;
use crate::ports::{Ports, WriteTx};

/**
 * Replaces an exercise's name and progression scheme.
 *
 * Verdicts always use the current scheme (DD-15), so a new scheme changes
 * past verdicts too. The tracking mode can't be changed: logged sets depend
 * on it.
 */
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateExercise {
    /** The exercise to change. */
    pub exercise: ExerciseId,
    /** Its display name. */
    pub name: Name,
    /** How it progresses, or `None` for no scheme. */
    pub scheme: Option<ProgressionScheme>,
}

pub(super) fn run<P: Ports>(
    os: &GymOs<P>,
    id: CommandId,
    command: UpdateExercise,
) -> Result<CommandOutcome, EngineError> {
    super::write(os, id, |tx| {
        let mut exercise = load::exercise(tx, command.exercise)?;
        exercise.name = command.name;
        exercise.scheme = command.scheme;
        tx.save_exercise(&exercise)?;
        Ok(CommandOutcome::ExerciseUpdated)
    })
}
