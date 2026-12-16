/*!
 * An in-memory [`Store`] with real rollback.
 *
 * [`FakeStore::write`](Store::write) runs the closure against a **clone**
 * of the state and swaps the clone in only if the closure returns `Ok`, so
 * a failed command leaves the store exactly as it was, the same guarantee a
 * SQLite transaction gives. The contract scenarios in
 * [`scenarios`](crate::scenarios) hold it to the same behaviour as the real
 * store.
 */

use core::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use gymos_domain::{
    Activity, ActivityId, ActivityKind, Exercise, ExerciseId, LiftSet, Session, SessionExerciseId,
    SessionId, SetId, SetMetrics, Timestamp,
};
use gymos_engine::{
    CommandId, CommandOutcome, EngineError, ReadTx, RepoError, SessionHeader, SessionSummary,
    Store, TrainingHistory, WriteTx,
};

/** Everything a [`FakeStore`] holds. Compare two snapshots to prove nothing changed. */
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FakeState {
    exercises: BTreeMap<ExerciseId, Exercise>,
    sessions: BTreeMap<SessionId, Session>,
    activities: BTreeMap<ActivityId, Activity>,
    applied: BTreeMap<CommandId, CommandOutcome>,
    /* What the real store remembers as tombstones. */
    deleted_sessions: BTreeSet<SessionId>,
    deleted_activities: BTreeSet<ActivityId>,
    entry_owners: BTreeMap<SessionExerciseId, SessionId>,
    set_owners: BTreeMap<SetId, SessionId>,
}

impl FakeState {
    /** Every stored exercise, by ID. */
    pub const fn exercises(&self) -> &BTreeMap<ExerciseId, Exercise> {
        &self.exercises
    }

    /** Every stored session, by ID. */
    pub const fn sessions(&self) -> &BTreeMap<SessionId, Session> {
        &self.sessions
    }

    /** Every stored activity, by ID. */
    pub const fn activities(&self) -> &BTreeMap<ActivityId, Activity> {
        &self.activities
    }

    /** Every command recorded as applied, with its outcome. */
    pub const fn applied(&self) -> &BTreeMap<CommandId, CommandOutcome> {
        &self.applied
    }

    fn exercise(&self, id: ExerciseId) -> Option<Exercise> {
        self.exercises.get(&id).cloned()
    }

    fn session(&self, id: SessionId) -> Option<Session> {
        self.sessions.get(&id).cloned()
    }

    fn sessions_containing(&self, exercise: ExerciseId) -> Vec<SessionHeader> {
        self.sessions
            .values()
            .filter(|s| s.exercises().iter().any(|e| e.exercise() == exercise))
            .map(SessionHeader::of)
            .collect()
    }

    /** The port's training history, from the live sessions in ID order. */
    fn training_history(&self, exercise: Option<ExerciseId>) -> TrainingHistory {
        let wanted = |id: ExerciseId| exercise.is_none_or(|only| only == id);
        let mut history = TrainingHistory::default();
        for session in self.sessions.values() {
            let mut contains = false;
            for entry in session.exercises().iter().filter(|e| wanted(e.exercise())) {
                contains = true;
                for set in entry.sets() {
                    if let SetMetrics::WeightReps { load, reps } = set.metrics {
                        let lift = LiftSet {
                            exercise: entry.exercise(),
                            set: set.id,
                            set_type: set.set_type,
                            load,
                            reps,
                        };
                        history.sets.push((session.id(), lift));
                    }
                }
            }
            if exercise.is_none() || contains {
                history.sessions.push(SessionHeader::of(session));
            }
        }
        history
    }

    fn exercise_list(&self) -> Vec<Exercise> {
        self.exercises.values().cloned().collect()
    }

    /** Newest first by start time (UTC), then by ID, as the port defines. */
    fn sessions_page(
        &self,
        before: Option<(Timestamp, SessionId)>,
        limit: u16,
    ) -> Vec<SessionHeader> {
        let key = |at: Timestamp, id: SessionId| (at.unix_millis(), id);
        let before = before.map(|(at, id)| key(at, id));
        let mut headers: Vec<SessionHeader> = self
            .sessions
            .values()
            .map(SessionHeader::of)
            .filter(|h| before.is_none_or(|before| key(h.started_at, h.id) < before))
            .collect();
        headers.sort_by_key(|h| Reverse(key(h.started_at, h.id)));
        headers.truncate(usize::from(limit));
        headers
    }

    fn session_summaries(
        &self,
        before: Option<(Timestamp, SessionId)>,
        limit: u16,
    ) -> Vec<SessionSummary> {
        self.sessions_page(before, limit)
            .iter()
            .filter_map(|header| self.sessions.get(&header.id))
            .map(SessionSummary::of)
            .collect()
    }

    fn unfinished_sessions(&self) -> Vec<SessionSummary> {
        let mut unfinished = self.session_summaries(None, u16::MAX);
        unfinished.retain(|s| s.header.ended_at.is_none());
        unfinished
    }

    /** The same order as [`Self::sessions_page`], for one kind. */
    fn activities_page(
        &self,
        kind: ActivityKind,
        before: Option<(Timestamp, ActivityId)>,
        limit: u16,
    ) -> Vec<Activity> {
        let key = |a: &Activity| (a.started_at().unix_millis(), a.id());
        let before = before.map(|(at, id)| (at.unix_millis(), id));
        let mut page: Vec<Activity> = self
            .activities
            .values()
            .filter(|a| a.kind() == kind && before.is_none_or(|before| key(a) < before))
            .cloned()
            .collect();
        page.sort_by_key(|a| Reverse(key(a)));
        page.truncate(usize::from(limit));
        page
    }
}

/**
 * The in-memory store. Cloning it gives a second handle on the **same**
 * state, so a test can hand one handle to `GymOs` and keep one to inspect.
 */
#[derive(Debug, Clone, Default)]
pub struct FakeStore {
    state: Arc<Mutex<FakeState>>,
}

impl FakeStore {
    /** An empty store. */
    pub fn new() -> Self {
        Self::default()
    }

    /** A copy of everything stored right now. */
    pub fn snapshot(&self) -> FakeState {
        self.lock().clone()
    }

    /**
     * Locks the state. A panic inside a closure can poison the lock, but
     * the state is only ever replaced after a closure succeeds, so the data
     * behind a poisoned lock is still consistent and safe to keep using.
     */
    fn lock(&self) -> MutexGuard<'_, FakeState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/** A read-only view of a [`FakeStore`]. */
#[derive(Debug)]
pub struct FakeRead<'t> {
    state: &'t FakeState,
}

/** A transaction on a [`FakeStore`]: a private copy of the state. */
#[derive(Debug)]
pub struct FakeWrite {
    state: FakeState,
}

impl Store for FakeStore {
    type Read<'t> = FakeRead<'t>;
    type Write<'t> = FakeWrite;

    fn read<R>(
        &self,
        f: impl FnOnce(&Self::Read<'_>) -> Result<R, EngineError>,
    ) -> Result<R, EngineError> {
        let guard = self.lock();
        f(&FakeRead { state: &guard })
    }

    fn write<R>(
        &self,
        f: impl FnOnce(&mut Self::Write<'_>) -> Result<R, EngineError>,
    ) -> Result<R, EngineError> {
        let mut guard = self.lock();
        let mut tx = FakeWrite {
            state: guard.clone(),
        };
        let result = f(&mut tx)?;
        *guard = tx.state;
        Ok(result)
    }
}

impl ReadTx for FakeRead<'_> {
    fn exercise(&self, id: ExerciseId) -> Result<Option<Exercise>, RepoError> {
        Ok(self.state.exercise(id))
    }

    fn session(&self, id: SessionId) -> Result<Option<Session>, RepoError> {
        Ok(self.state.session(id))
    }

    fn sessions_containing(&self, exercise: ExerciseId) -> Result<Vec<SessionHeader>, RepoError> {
        Ok(self.state.sessions_containing(exercise))
    }

    fn exercises(&self) -> Result<Vec<Exercise>, RepoError> {
        Ok(self.state.exercise_list())
    }

    fn sessions_page(
        &self,
        before: Option<(Timestamp, SessionId)>,
        limit: u16,
    ) -> Result<Vec<SessionHeader>, RepoError> {
        Ok(self.state.sessions_page(before, limit))
    }

    fn session_summaries(
        &self,
        before: Option<(Timestamp, SessionId)>,
        limit: u16,
    ) -> Result<Vec<SessionSummary>, RepoError> {
        Ok(self.state.session_summaries(before, limit))
    }

    fn unfinished_sessions(&self) -> Result<Vec<SessionSummary>, RepoError> {
        Ok(self.state.unfinished_sessions())
    }

    fn activity(&self, id: ActivityId) -> Result<Option<Activity>, RepoError> {
        Ok(self.state.activities.get(&id).cloned())
    }

    fn activities_page(
        &self,
        kind: ActivityKind,
        before: Option<(Timestamp, ActivityId)>,
        limit: u16,
    ) -> Result<Vec<Activity>, RepoError> {
        Ok(self.state.activities_page(kind, before, limit))
    }

    fn activities(&self) -> Result<Vec<Activity>, RepoError> {
        Ok(self.state.activities.values().cloned().collect())
    }

    fn session_was_deleted(&self, id: SessionId) -> Result<bool, RepoError> {
        Ok(self.state.deleted_sessions.contains(&id))
    }

    fn activity_was_deleted(&self, id: ActivityId) -> Result<bool, RepoError> {
        Ok(self.state.deleted_activities.contains(&id))
    }

    fn entry_owner(&self, id: SessionExerciseId) -> Result<Option<SessionId>, RepoError> {
        Ok(self.state.entry_owners.get(&id).copied())
    }

    fn set_owner(&self, id: SetId) -> Result<Option<SessionId>, RepoError> {
        Ok(self.state.set_owners.get(&id).copied())
    }

    fn training_history(&self, exercise: Option<ExerciseId>) -> Result<TrainingHistory, RepoError> {
        Ok(self.state.training_history(exercise))
    }
}

impl ReadTx for FakeWrite {
    fn exercise(&self, id: ExerciseId) -> Result<Option<Exercise>, RepoError> {
        Ok(self.state.exercise(id))
    }

    fn session(&self, id: SessionId) -> Result<Option<Session>, RepoError> {
        Ok(self.state.session(id))
    }

    fn sessions_containing(&self, exercise: ExerciseId) -> Result<Vec<SessionHeader>, RepoError> {
        Ok(self.state.sessions_containing(exercise))
    }

    fn exercises(&self) -> Result<Vec<Exercise>, RepoError> {
        Ok(self.state.exercise_list())
    }

    fn sessions_page(
        &self,
        before: Option<(Timestamp, SessionId)>,
        limit: u16,
    ) -> Result<Vec<SessionHeader>, RepoError> {
        Ok(self.state.sessions_page(before, limit))
    }

    fn session_summaries(
        &self,
        before: Option<(Timestamp, SessionId)>,
        limit: u16,
    ) -> Result<Vec<SessionSummary>, RepoError> {
        Ok(self.state.session_summaries(before, limit))
    }

    fn unfinished_sessions(&self) -> Result<Vec<SessionSummary>, RepoError> {
        Ok(self.state.unfinished_sessions())
    }

    fn activity(&self, id: ActivityId) -> Result<Option<Activity>, RepoError> {
        Ok(self.state.activities.get(&id).cloned())
    }

    fn activities_page(
        &self,
        kind: ActivityKind,
        before: Option<(Timestamp, ActivityId)>,
        limit: u16,
    ) -> Result<Vec<Activity>, RepoError> {
        Ok(self.state.activities_page(kind, before, limit))
    }

    fn activities(&self) -> Result<Vec<Activity>, RepoError> {
        Ok(self.state.activities.values().cloned().collect())
    }

    fn session_was_deleted(&self, id: SessionId) -> Result<bool, RepoError> {
        Ok(self.state.deleted_sessions.contains(&id))
    }

    fn activity_was_deleted(&self, id: ActivityId) -> Result<bool, RepoError> {
        Ok(self.state.deleted_activities.contains(&id))
    }

    fn entry_owner(&self, id: SessionExerciseId) -> Result<Option<SessionId>, RepoError> {
        Ok(self.state.entry_owners.get(&id).copied())
    }

    fn set_owner(&self, id: SetId) -> Result<Option<SessionId>, RepoError> {
        Ok(self.state.set_owners.get(&id).copied())
    }

    fn training_history(&self, exercise: Option<ExerciseId>) -> Result<TrainingHistory, RepoError> {
        Ok(self.state.training_history(exercise))
    }
}

impl WriteTx for FakeWrite {
    fn begin_command(&mut self, command: CommandId) -> Result<Option<CommandOutcome>, RepoError> {
        Ok(self.state.applied.get(&command).copied())
    }

    fn finish_command(
        &mut self,
        command: CommandId,
        outcome: CommandOutcome,
    ) -> Result<(), RepoError> {
        self.state.applied.insert(command, outcome);
        Ok(())
    }

    fn save_exercise(&mut self, exercise: &Exercise) -> Result<(), RepoError> {
        self.state.exercises.insert(exercise.id, exercise.clone());
        Ok(())
    }

    fn save_session(&mut self, session: &Session) -> Result<(), RepoError> {
        let id = session.id();
        for entry in session.exercises() {
            self.state.entry_owners.entry(entry.id()).or_insert(id);
            for set in entry.sets() {
                self.state.set_owners.entry(set.id).or_insert(id);
            }
        }
        self.state.deleted_sessions.remove(&id);
        self.state.sessions.insert(id, session.clone());
        Ok(())
    }

    fn delete_session(&mut self, session: SessionId) -> Result<(), RepoError> {
        if self.state.sessions.remove(&session).is_some() {
            self.state.deleted_sessions.insert(session);
        }
        Ok(())
    }

    fn save_activity(&mut self, activity: &Activity) -> Result<(), RepoError> {
        self.state.deleted_activities.remove(&activity.id());
        self.state
            .activities
            .insert(activity.id(), activity.clone());
        Ok(())
    }

    fn delete_activity(&mut self, activity: ActivityId) -> Result<(), RepoError> {
        if self.state.activities.remove(&activity).is_some() {
            self.state.deleted_activities.insert(activity);
        }
        Ok(())
    }
}
