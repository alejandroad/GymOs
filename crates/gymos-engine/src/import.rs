/*!
 * Importing a [`Snapshot`]: what it holds, what would happen, and why it
 * may be refused (DD-16).
 *
 * The preview query and the `ImportArchive` command share [`Plan`], so the
 * command checks everything the preview checked, again and inside its own
 * transaction. An import only ever adds: it never changes or revives
 * anything that is already stored.
 */

use std::collections::{BTreeMap, BTreeSet};

use gymos_domain::{
    Activity, ActivityId, ActivityKind, Exercise, ExerciseId, Name, Session, SessionId, Timestamp,
    TrackingMode,
};
use thiserror::Error;

use crate::error::EngineError;
use crate::ports::ReadTx;

/**
 * Everything the user logged, as domain values: what an export reads and
 * an import adds. Derived data (verdicts, paces, records) is never part of
 * it, because it is computed again from this (product §3.5).
 */
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Snapshot {
    /** Every exercise. */
    pub exercises: Vec<Exercise>,
    /** Every session, with its entries and sets. */
    pub sessions: Vec<Session>,
    /** Every activity. */
    pub activities: Vec<Activity>,
}

/** How one kind of item in a snapshot compares with what is stored. */
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ImportCounts {
    /** Not stored yet: the import adds it. */
    pub new: usize,
    /** Already stored, exactly the same. */
    pub identical: usize,
    /** Deleted here: the import skips it and it stays deleted. */
    pub deleted: usize,
}

/**
 * What importing a snapshot would do. Nothing that is stored can turn back
 * into something new, so two equal previews of the same snapshot mean that
 * the same items would be added. One of them may by then lose its link to a
 * session that was deleted in between.
 */
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImportPreview {
    /** Exercises. */
    pub exercises: ImportCounts,
    /** Sessions. */
    pub sessions: ImportCounts,
    /** Activities. */
    pub activities: ImportCounts,
    /**
     * The first item that is stored with other values. If there is one,
     * the snapshot can't be imported at all. It isn't in the counts.
     */
    pub conflict: Option<ImportItem>,
}

/** One item of a snapshot, with what a person would recognise it by. */
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportItem {
    /** An exercise. */
    Exercise {
        /** Its ID. */
        id: ExerciseId,
        /** Its name in the snapshot. */
        name: Name,
    },
    /** A session. */
    Session {
        /** Its ID. */
        id: SessionId,
        /** Its start in the snapshot. */
        started_at: Timestamp,
        /** Its title in the snapshot. */
        title: Option<Name>,
    },
    /** An activity. */
    Activity {
        /** Its ID. */
        id: ActivityId,
        /** Its kind in the snapshot. */
        kind: ActivityKind,
        /** Its start in the snapshot. */
        started_at: Timestamp,
        /** Its title in the snapshot. */
        title: Option<Name>,
    },
}

impl ImportItem {
    fn exercise(exercise: &Exercise) -> Self {
        Self::Exercise {
            id: exercise.id,
            name: exercise.name.clone(),
        }
    }

    fn session(session: &Session) -> Self {
        Self::Session {
            id: session.id(),
            started_at: session.started_at(),
            title: session.title().cloned(),
        }
    }

    fn activity(activity: &Activity) -> Self {
        Self::Activity {
            id: activity.id(),
            kind: activity.kind(),
            started_at: activity.started_at(),
            title: activity.details().title.clone(),
        }
    }
}

/** Names the kind and ID only: a title is the user's text, so it stays out of logs. */
impl core::fmt::Display for ImportItem {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Exercise { id, .. } => write!(f, "exercise {id}"),
            Self::Session { id, .. } => write!(f, "session {id}"),
            Self::Activity { id, .. } => write!(f, "activity {id}"),
        }
    }
}

/** Where in a snapshot something is, by zero-based position. */
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapshotPlace {
    /** An exercise. */
    Exercise(usize),
    /** A session. */
    Session(usize),
    /** An entry of a session. */
    Entry {
        /** The session's position. */
        session: usize,
        /** The entry's position in the session. */
        entry: usize,
    },
    /** A set of an entry. */
    Set {
        /** The session's position. */
        session: usize,
        /** The entry's position in the session. */
        entry: usize,
        /** The set's position in the entry. */
        set: usize,
    },
    /** An activity. */
    Activity(usize),
}

/** How the parts of a snapshot don't fit together. */
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum SnapshotProblem {
    /** Something of the same kind earlier in the snapshot has this ID. */
    #[error("the ID is used twice")]
    DuplicateId,
    /** An entry names an exercise that is neither in the snapshot nor stored. */
    #[error("the exercise doesn't exist")]
    MissingExercise,
    /** An entry is tracked in another mode than its exercise (DD-15). */
    #[error("the tracking mode differs from the exercise's")]
    ModeMismatch,
    /** An activity links to a session that nobody knows. */
    #[error("the linked session doesn't exist")]
    MissingSession,
}

/** Why a snapshot can't be imported. Nothing was written. */
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ImportError {
    /** The snapshot contradicts itself, or names something that doesn't exist. */
    #[error("{problem} at {place:?}")]
    Invalid {
        /** Where. */
        place: SnapshotPlace,
        /** What is wrong there. */
        problem: SnapshotProblem,
    },
    /**
     * This item is stored with other values, or holds an entry or set whose
     * ID belongs to another session.
     */
    #[error("{0} differs from the stored one")]
    Conflict(ImportItem),
    /** What is stored changed since the preview the user agreed to. */
    #[error("the preview no longer describes what the import would do")]
    PreviewChanged,
}

/** What an import would add, and the preview that describes it. */
pub(crate) struct Plan<'s> {
    pub(crate) preview: ImportPreview,
    pub(crate) exercises: Vec<&'s Exercise>,
    pub(crate) sessions: Vec<&'s Session>,
    pub(crate) activities: Vec<Activity>,
}

/** What to do with one item. */
enum Fate {
    New,
    Identical,
    Deleted,
    Conflict,
}

impl Fate {
    /** The fate of an item, from the stored value it would replace. */
    fn of<T: PartialEq>(incoming: &T, stored: Option<&T>) -> Self {
        match stored {
            None => Self::New,
            Some(stored) if stored == incoming => Self::Identical,
            Some(_) => Self::Conflict,
        }
    }

    /** Counts the item, or notes it as the first conflict. True if it is new. */
    fn record(
        &self,
        counts: &mut ImportCounts,
        conflict: &mut Option<ImportItem>,
        item: impl FnOnce() -> ImportItem,
    ) -> bool {
        match self {
            Self::New => counts.new += 1,
            Self::Identical => counts.identical += 1,
            Self::Deleted => counts.deleted += 1,
            Self::Conflict => {
                conflict.get_or_insert_with(item);
            }
        }
        matches!(self, Self::New)
    }
}

impl<'s> Plan<'s> {
    /**
     * Checks the whole snapshot, then compares every item with what is
     * stored. A conflict is part of the plan, not an error: the preview
     * shows it.
     */
    pub(crate) fn new(tx: &impl ReadTx, snapshot: &'s Snapshot) -> Result<Self, EngineError> {
        check_ids(snapshot)?;
        check_references(tx, snapshot)?;

        let mut plan = Self {
            preview: ImportPreview::default(),
            exercises: Vec::new(),
            sessions: Vec::new(),
            activities: Vec::new(),
        };
        let ImportPreview {
            exercises,
            sessions,
            activities,
            conflict,
        } = &mut plan.preview;
        for exercise in &snapshot.exercises {
            let fate = Fate::of(exercise, tx.exercise(exercise.id)?.as_ref());
            if fate.record(exercises, conflict, || ImportItem::exercise(exercise)) {
                plan.exercises.push(exercise);
            }
        }
        for session in &snapshot.sessions {
            let fate = session_fate(tx, session)?;
            if fate.record(sessions, conflict, || ImportItem::session(session)) {
                plan.sessions.push(session);
            }
        }
        for activity in &snapshot.activities {
            let activity = without_deleted_link(tx, activity.clone())?;
            let fate = activity_fate(tx, &activity)?;
            if fate.record(activities, conflict, || ImportItem::activity(&activity)) {
                plan.activities.push(activity);
            }
        }
        Ok(plan)
    }
}

fn session_fate(tx: &impl ReadTx, session: &Session) -> Result<Fate, EngineError> {
    if tx.session_was_deleted(session.id())? {
        return Ok(Fate::Deleted);
    }
    let fate = Fate::of(session, tx.session(session.id())?.as_ref());
    /* Every entry and set ID of a new session must be new too: the store
     * never moves one out of the session it belongs to (S-3). */
    if matches!(fate, Fate::New) {
        for entry in session.exercises() {
            if tx.entry_owner(entry.id())?.is_some() {
                return Ok(Fate::Conflict);
            }
            for set in entry.sets() {
                if tx.set_owner(set.id)?.is_some() {
                    return Ok(Fate::Conflict);
                }
            }
        }
    }
    Ok(fate)
}

fn activity_fate(tx: &impl ReadTx, activity: &Activity) -> Result<Fate, EngineError> {
    if tx.activity_was_deleted(activity.id())? {
        return Ok(Fate::Deleted);
    }
    let stored = tx
        .activity(activity.id())?
        .map(|stored| without_deleted_link(tx, stored))
        .transpose()?;
    Ok(Fate::of(activity, stored.as_ref()))
}

/**
 * The activity, without its link if that session was deleted here.
 *
 * Deleting a session leaves the links to it in place. A snapshot holds no
 * deleted data, so such a link would name a session that isn't in it.
 * Exports drop it, and imports compare both sides without it, so importing
 * a file again still changes nothing.
 */
pub(crate) fn without_deleted_link(
    tx: &impl ReadTx,
    mut activity: Activity,
) -> Result<Activity, EngineError> {
    let Some(session) = activity.details().linked_session else {
        return Ok(activity);
    };
    if tx.session_was_deleted(session)? {
        let mut details = activity.details().clone();
        details.linked_session = None;
        activity.set_details(details)?;
    }
    Ok(activity)
}

const fn invalid(place: SnapshotPlace, problem: SnapshotProblem) -> EngineError {
    EngineError::Import(ImportError::Invalid { place, problem })
}

/** Every ID is used once per kind in the whole snapshot. */
fn check_ids(snapshot: &Snapshot) -> Result<(), EngineError> {
    fn unique<I: Ord>(
        seen: &mut BTreeSet<I>,
        id: I,
        place: SnapshotPlace,
    ) -> Result<(), EngineError> {
        if seen.insert(id) {
            Ok(())
        } else {
            Err(invalid(place, SnapshotProblem::DuplicateId))
        }
    }
    let mut exercises = BTreeSet::new();
    for (n, exercise) in snapshot.exercises.iter().enumerate() {
        unique(&mut exercises, exercise.id, SnapshotPlace::Exercise(n))?;
    }
    let (mut sessions, mut entries, mut sets) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
    for (session, value) in snapshot.sessions.iter().enumerate() {
        unique(&mut sessions, value.id(), SnapshotPlace::Session(session))?;
        for (entry, value) in value.exercises().iter().enumerate() {
            let place = SnapshotPlace::Entry { session, entry };
            unique(&mut entries, value.id(), place)?;
            for (set, value) in value.sets().iter().enumerate() {
                let place = SnapshotPlace::Set {
                    session,
                    entry,
                    set,
                };
                unique(&mut sets, value.id, place)?;
            }
        }
    }
    let mut activities = BTreeSet::new();
    for (n, activity) in snapshot.activities.iter().enumerate() {
        unique(&mut activities, activity.id(), SnapshotPlace::Activity(n))?;
    }
    Ok(())
}

/**
 * Every entry names an exercise in the snapshot or the store, tracked in
 * the same mode, and every link names a session somebody knows.
 */
fn check_references(tx: &impl ReadTx, snapshot: &Snapshot) -> Result<(), EngineError> {
    let mut modes: BTreeMap<ExerciseId, TrackingMode> = snapshot
        .exercises
        .iter()
        .map(|exercise| (exercise.id, exercise.mode))
        .collect();
    for (session, value) in snapshot.sessions.iter().enumerate() {
        for (entry, value) in value.exercises().iter().enumerate() {
            let place = SnapshotPlace::Entry { session, entry };
            let mode = if let Some(mode) = modes.get(&value.exercise()) {
                *mode
            } else {
                let stored = tx
                    .exercise(value.exercise())?
                    .ok_or(invalid(place, SnapshotProblem::MissingExercise))?;
                modes.insert(stored.id, stored.mode);
                stored.mode
            };
            if value.mode() != mode {
                return Err(invalid(place, SnapshotProblem::ModeMismatch));
            }
        }
    }
    let sessions: BTreeSet<SessionId> = snapshot.sessions.iter().map(Session::id).collect();
    for (n, activity) in snapshot.activities.iter().enumerate() {
        if let Some(linked) = activity.details().linked_session
            && !sessions.contains(&linked)
            && tx.session(linked)?.is_none()
            && !tx.session_was_deleted(linked)?
        {
            let place = SnapshotPlace::Activity(n);
            return Err(invalid(place, SnapshotProblem::MissingSession));
        }
    }
    Ok(())
}
