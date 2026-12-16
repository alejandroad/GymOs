/*!
 * The entry guide: everything an exercise's card shows while it is logged,
 * in one read (DD-17): last time, what to beat, the target of the next set,
 * how each logged set compares, and the medals the entry has earned so far
 * (PROMPT-8 §5.4).
 *
 * It is one query so that a card can't show a target from one moment next
 * to a "last time" from another. Nothing here is stored: pairing depends on
 * every set logged so far, so labels can move as sets are added.
 */

use gymos_domain::progression::{
    SetFeedback, Target, TargetSet, VerdictInput, set_feedback, target,
};
use gymos_domain::{SessionExerciseId, SessionId, SetId, SetType};

use super::last_time::{Baseline, resolve};
use super::records::{Medalled, medals_of_entry};
use crate::error::{EngineError, Missing};
use crate::load;
use crate::ports::ReadTx;

/** What guides the logging of one entry. */
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryGuide {
    /** The entry. */
    pub entry: SessionExerciseId,
    /** What it is compared with, or `None` the first time. */
    pub baseline: Option<Baseline>,
    /** Whether the exercise has a progression scheme; targets need one. */
    pub has_scheme: bool,
    /** What to beat on each set, if there is a target. */
    pub target: Option<Target>,
    /** The target of the next set, for each type it can be logged as. */
    pub next: NextTargets,
    /**
     * How each logged set compares, in the entry's order. A set with
     * nothing to compare with is left out, and so is every set of a deload:
     * a deload is never a step back (DD-13 gap 2), so it gets no "below".
     */
    pub feedback: Vec<(SetId, SetFeedback)>,
    /**
     * The medals and mentions of this exercise in this session, best first,
     * as they would stand now: a better set later takes a badge over,
     * because a session is one attempt. `None` if the records couldn't be
     * read: a failed records read never blocks logging (PROMPT-8 §5.4).
     */
    pub medals: Option<Vec<Medalled>>,
}

/**
 * The next set's target by set type, because a top set pairs with last
 * time's top set first. Other types are never compared, so they have none.
 */
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NextTargets {
    /** If the next set is a top set. */
    pub top_set: Option<TargetSet>,
    /** If it is a working set. */
    pub working: Option<TargetSet>,
    /** If it is taken to failure. */
    pub failure: Option<TargetSet>,
}

/** The `entry_guide` query. */
pub(crate) fn entry_guide(
    tx: &impl ReadTx,
    session: SessionId,
    entry: SessionExerciseId,
) -> Result<EntryGuide, EngineError> {
    let session = load::session(tx, session)?;
    let baseline = resolve(tx, &session, entry)?;
    let current =
        session
            .exercises()
            .iter()
            .find(|e| e.id() == entry)
            .ok_or(EngineError::NotFound(Missing::Entry {
                session: session.id(),
                entry,
            }))?;
    let exercise = load::exercise(tx, current.exercise())?;
    let input = VerdictInput {
        baseline: baseline.as_ref().map(|b| &b.entry),
        current,
        current_is_deload: session.is_deload(),
        scheme: exercise.scheme.as_ref(),
    };

    let target = target(&input);
    let logged: Vec<SetType> = current.sets().iter().map(|set| set.set_type).collect();
    let next = |set_type| target.as_ref()?.next(&logged, set_type).copied();
    let next = NextTargets {
        top_set: next(SetType::TopSet),
        working: next(SetType::Working),
        failure: next(SetType::Failure),
    };
    let feedback = if session.is_deload() {
        Vec::new()
    } else {
        current
            .sets()
            .iter()
            .zip(set_feedback(&input))
            .filter_map(|(set, feedback)| Some((set.id, feedback?)))
            .collect()
    };
    let medals = medals_of_entry(tx, session.id(), current.exercise()).ok();
    Ok(EntryGuide {
        entry,
        medals,
        has_scheme: exercise.scheme.is_some(),
        next,
        target,
        feedback,
        baseline,
    })
}
