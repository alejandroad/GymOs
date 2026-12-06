/*!
 * Loading what a command or query requires to exist, turning a missing
 * aggregate or entry into [`EngineError::NotFound`].
 */

use gymos_domain::{
    Activity, ActivityId, Exercise, ExerciseId, Session, SessionExercise, SessionExerciseId,
    SessionId,
};

use crate::error::{EngineError, Missing};
use crate::ports::ReadTx;

/** Loads a session that must exist. */
pub(crate) fn session(tx: &impl ReadTx, id: SessionId) -> Result<Session, EngineError> {
    tx.session(id)?
        .ok_or(EngineError::NotFound(Missing::Session(id)))
}

/** Loads an exercise that must exist. */
pub(crate) fn exercise(tx: &impl ReadTx, id: ExerciseId) -> Result<Exercise, EngineError> {
    tx.exercise(id)?
        .ok_or(EngineError::NotFound(Missing::Exercise(id)))
}

/** An entry that must be in an already loaded session, for changing it. */
pub(crate) fn entry_mut(
    session: &mut Session,
    entry: SessionExerciseId,
) -> Result<&mut SessionExercise, EngineError> {
    let missing = Missing::Entry {
        session: session.id(),
        entry,
    };
    session
        .entry_mut(entry)
        .ok_or(EngineError::NotFound(missing))
}

/** Loads an activity that must exist. */
pub(crate) fn activity(tx: &impl ReadTx, id: ActivityId) -> Result<Activity, EngineError> {
    tx.activity(id)?
        .ok_or(EngineError::NotFound(Missing::Activity(id)))
}
