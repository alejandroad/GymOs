/*!
 * The exercise list: every exercise, in the order a picker shows them.
 */

use gymos_domain::Exercise;

use crate::error::EngineError;
use crate::ports::ReadTx;

/**
 * The `exercises` query: every exercise, ordered by name ignoring case,
 * then by the exact name, then by ID.
 *
 * Ignoring case first keeps "bench press" next to "Bench Press" instead of
 * after every capitalized name. The exact name and then the ID break ties,
 * so the order is total and the same on every store.
 */
pub(crate) fn exercises(tx: &impl ReadTx) -> Result<Vec<Exercise>, EngineError> {
    let mut exercises = tx.exercises()?;
    exercises.sort_by_cached_key(|e| (e.name.as_str().to_lowercase(), e.name.clone(), e.id));
    Ok(exercises)
}
