/*!
 * Workout sessions: the aggregate the user logs.
 *
 * A [`Session`] owns its exercises, and each [`SessionExercise`] owns its
 * sets. Fields are private because these types have rules that span
 * fields (a session can't end before it starts, and every set must match its
 * exercise's tracking mode), so the only way to change them is through
 * methods that check those rules.
 */

use std::collections::BTreeSet;

use thiserror::Error;

use crate::exercise::{Exercise, TrackingMode};
use crate::ids::{ExerciseId, SessionExerciseId, SessionId, SetId, TemplateId};
use crate::provenance::Source;
use crate::set::LoggedSet;
use crate::text::{Name, Note};
use crate::time::Timestamp;

/** Why a change to a session was rejected. */
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum SessionError {
    /** The end time is before the start time. */
    #[error("a session cannot end before it starts")]
    EndsBeforeStart,
    /** An end time was given for a session that isn't finished. */
    #[error("a session in progress has no end time to correct")]
    NotFinished,
    /** An entry with this ID is already in the session. */
    #[error("entry {0} is already in this session")]
    DuplicateEntry(SessionExerciseId),
    /** A set's measurements don't fit the exercise's tracking mode. */
    #[error("set is tracked as {found:?} but the exercise is tracked as {expected:?}")]
    ModeMismatch {
        /** The exercise's tracking mode. */
        expected: TrackingMode,
        /** The tracking mode of the rejected set. */
        found: TrackingMode,
    },
}

/**
 * One exercise as performed within a session, with its sets in order.
 *
 * Each entry has its own [`SessionExerciseId`], because the same exercise
 * may appear more than once in a session (DD-15).
 */
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionExercise {
    id: SessionExerciseId,
    exercise: ExerciseId,
    mode: TrackingMode,
    sets: Vec<LoggedSet>,
    note: Option<Note>,
}

impl SessionExercise {
    /**
     * Starts an empty entry for `exercise`, capturing its tracking mode.
     * The ID comes from the caller; the domain never generates one.
     */
    pub fn new(id: SessionExerciseId, exercise: &Exercise) -> Self {
        Self {
            id,
            exercise: exercise.id,
            mode: exercise.mode,
            sets: Vec::new(),
            note: None,
        }
    }

    /**
     * Appends a set.
     *
     * # Errors
     *
     * [`SessionError::ModeMismatch`] if the set's measurements belong to a
     * different tracking mode than the exercise.
     */
    pub fn push_set(&mut self, set: LoggedSet) -> Result<(), SessionError> {
        self.check_mode(&set)?;
        self.sets.push(set);
        Ok(())
    }

    /**
     * Replaces the set that has the same ID as `set`, keeping its position,
     * and returns the old one. `None` if this entry has no such set; nothing
     * is added then.
     *
     * # Errors
     *
     * [`SessionError::ModeMismatch`] if the new measurements belong to a
     * different tracking mode than the exercise. The set is left unchanged.
     */
    pub fn replace_set(&mut self, set: LoggedSet) -> Result<Option<LoggedSet>, SessionError> {
        let Some(index) = self.sets.iter().position(|s| s.id == set.id) else {
            return Ok(None);
        };
        self.check_mode(&set)?;
        Ok(self
            .sets
            .get_mut(index)
            .map(|stored| core::mem::replace(stored, set)))
    }

    /**
     * Removes a set and returns it, or `None` if this entry has no such
     * set. The sets after it move up one place.
     */
    pub fn remove_set(&mut self, id: SetId) -> Option<LoggedSet> {
        let index = self.sets.iter().position(|s| s.id == id)?;
        Some(self.sets.remove(index))
    }

    /** Every set here is measured in the exercise's tracking mode. */
    fn check_mode(&self, set: &LoggedSet) -> Result<(), SessionError> {
        let found = set.metrics.mode();
        if found == self.mode {
            return Ok(());
        }
        Err(SessionError::ModeMismatch {
            expected: self.mode,
            found,
        })
    }

    /** Stable identity of this entry. */
    pub const fn id(&self) -> SessionExerciseId {
        self.id
    }

    /** The exercise performed. */
    pub const fn exercise(&self) -> ExerciseId {
        self.exercise
    }

    /** The tracking mode every set here uses. */
    pub const fn mode(&self) -> TrackingMode {
        self.mode
    }

    /** The sets, in the order they were performed. */
    pub fn sets(&self) -> &[LoggedSet] {
        &self.sets
    }

    /** A note on this exercise for this session. */
    pub const fn note(&self) -> Option<&Note> {
        self.note.as_ref()
    }

    /** Replaces the note. */
    pub fn set_note(&mut self, note: Option<Note>) {
        self.note = note;
    }
}

/**
 * A workout: what was done, when, and in what order.
 *
 * Finished sessions stay editable by design: past sessions can be corrected
 * or deleted (product §3.5), and derived data such as records is recomputed.
 */
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    id: SessionId,
    started_at: Timestamp,
    ended_at: Option<Timestamp>,
    title: Option<Name>,
    template: Option<TemplateId>,
    deload: bool,
    note: Option<Note>,
    exercises: Vec<SessionExercise>,
    source: Source,
}

impl Session {
    /** Starts an empty, in-progress session, recording where it came from. */
    pub const fn start(id: SessionId, started_at: Timestamp, source: Source) -> Self {
        Self {
            id,
            started_at,
            ended_at: None,
            title: None,
            template: None,
            deload: false,
            note: None,
            exercises: Vec::new(),
            source,
        }
    }

    /**
     * Marks the session finished. On an already finished session, this
     * corrects its end time.
     *
     * # Errors
     *
     * [`SessionError::EndsBeforeStart`] if `ended_at` is before the start.
     */
    pub fn finish(&mut self, ended_at: Timestamp) -> Result<(), SessionError> {
        if ended_at.is_before(self.started_at) {
            return Err(SessionError::EndsBeforeStart);
        }
        self.ended_at = Some(ended_at);
        Ok(())
    }

    /**
     * Corrects when the session happened, in one step: moving the start and
     * the end one at a time would refuse valid moves, such as moving a whole
     * session to the next day. `ended_at: None` keeps the end as it is.
     *
     * This never finishes or reopens a session;
     * [`finish`](Session::finish) does the former.
     *
     * # Errors
     *
     * - [`SessionError::NotFinished`] if `ended_at` is given for a session
     *   in progress.
     * - [`SessionError::EndsBeforeStart`] if the session would end before it
     *   starts. It is then unchanged.
     */
    pub fn reschedule(
        &mut self,
        started_at: Timestamp,
        ended_at: Option<Timestamp>,
    ) -> Result<(), SessionError> {
        if ended_at.is_some() && self.ended_at.is_none() {
            return Err(SessionError::NotFinished);
        }
        let ended_at = ended_at.or(self.ended_at);
        if ended_at.is_some_and(|end| end.is_before(started_at)) {
            return Err(SessionError::EndsBeforeStart);
        }
        self.started_at = started_at;
        self.ended_at = ended_at;
        Ok(())
    }

    /**
     * Removes every entry nothing was recorded in: no sets and no note. An
     * exercise that was planned and then skipped is one.
     */
    pub fn remove_empty_exercises(&mut self) {
        self.exercises
            .retain(|entry| !entry.sets().is_empty() || entry.note().is_some());
    }

    /**
     * Appends an exercise. The same exercise may appear more than once;
     * each entry is told apart by its [`SessionExerciseId`].
     *
     * # Errors
     *
     * [`SessionError::DuplicateEntry`] if an entry with the same ID is
     * already in this session.
     */
    pub fn add_exercise(&mut self, exercise: SessionExercise) -> Result<(), SessionError> {
        if self.entry(exercise.id()).is_some() {
            return Err(SessionError::DuplicateEntry(exercise.id()));
        }
        self.exercises.push(exercise);
        Ok(())
    }

    /**
     * Replaces every entry at once. To rebuild a session that is already
     * complete, this takes one pass however many entries it has, where
     * repeated [`add_exercise`](Session::add_exercise) calls compare each
     * entry with all the earlier ones.
     *
     * # Errors
     *
     * [`SessionError::DuplicateEntry`] if two entries have the same ID. The
     * session is then unchanged.
     */
    pub fn set_exercises(&mut self, exercises: Vec<SessionExercise>) -> Result<(), SessionError> {
        let mut seen = BTreeSet::new();
        for entry in &exercises {
            if !seen.insert(entry.id()) {
                return Err(SessionError::DuplicateEntry(entry.id()));
            }
        }
        self.exercises = exercises;
        Ok(())
    }

    /**
     * Removes an entry with its sets and returns it, or `None` if this
     * session has no such entry.
     */
    pub fn remove_exercise(&mut self, id: SessionExerciseId) -> Option<SessionExercise> {
        let index = self.exercises.iter().position(|entry| entry.id() == id)?;
        Some(self.exercises.remove(index))
    }

    /** The entry with this ID, if it is in this session. */
    pub fn entry(&self, id: SessionExerciseId) -> Option<&SessionExercise> {
        self.exercises.iter().find(|entry| entry.id() == id)
    }

    /**
     * Mutable access to one entry, for logging sets. The entry still
     * enforces its own rules.
     */
    pub fn entry_mut(&mut self, id: SessionExerciseId) -> Option<&mut SessionExercise> {
        self.exercises.iter_mut().find(|entry| entry.id() == id)
    }

    /** Stable identity. */
    pub const fn id(&self) -> SessionId {
        self.id
    }

    /** Typed in, or imported. */
    pub const fn source(&self) -> Source {
        self.source
    }

    /** When the session started. */
    pub const fn started_at(&self) -> Timestamp {
        self.started_at
    }

    /** When the session ended, or `None` while in progress. */
    pub const fn ended_at(&self) -> Option<Timestamp> {
        self.ended_at
    }

    /** The exercises, in the order they were performed. */
    pub fn exercises(&self) -> &[SessionExercise] {
        &self.exercises
    }

    /**
     * Mutable access for logging sets. Each [`SessionExercise`] still
     * enforces its own rules.
     */
    pub fn exercises_mut(&mut self) -> &mut [SessionExercise] {
        &mut self.exercises
    }

    /** An optional title, such as "Heavy legs". */
    pub const fn title(&self) -> Option<&Name> {
        self.title.as_ref()
    }

    /** Replaces the title. */
    pub fn set_title(&mut self, title: Option<Name>) {
        self.title = title;
    }

    /**
     * The template this session was started from, which decides what
     * "last time" compares against (§3.2).
     */
    pub const fn template(&self) -> Option<TemplateId> {
        self.template
    }

    /** Records which template this session came from. */
    pub fn set_template(&mut self, template: Option<TemplateId>) {
        self.template = template;
    }

    /**
     * Whether the user marked this session as a deload. A deload is never
     * counted as a regression (§3.3).
     */
    pub const fn is_deload(&self) -> bool {
        self.deload
    }

    /**
     * Marks or unmarks the session as a deload. Only the user does this;
     * the engine may only suggest it.
     */
    pub fn set_deload(&mut self, deload: bool) {
        self.deload = deload;
    }

    /** A note on the whole session. */
    pub const fn note(&self) -> Option<&Note> {
        self.note.as_ref()
    }

    /** Replaces the note. */
    pub fn set_note(&mut self, note: Option<Note>) {
        self.note = note;
    }
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;
    use crate::set::{SetMetrics, SetType};
    use crate::time::UtcOffset;
    use crate::units::{DurationSecs, Load, Reps, WeightUnit};

    fn bench() -> Exercise {
        Exercise {
            id: ExerciseId::from_uuid(Uuid::from_u128(1)),
            name: Name::new("Bench Press").unwrap(),
            mode: TrackingMode::WeightReps,
            scheme: None,
        }
    }

    fn entry_id(n: u128) -> SessionExerciseId {
        SessionExerciseId::from_uuid(Uuid::from_u128(n))
    }

    fn set(metrics: SetMetrics) -> LoggedSet {
        LoggedSet {
            id: SetId::from_uuid(Uuid::from_u128(2)),
            set_type: SetType::Working,
            metrics,
            effort: None,
            note: None,
        }
    }

    fn at(unix_millis: i64) -> Timestamp {
        Timestamp::new(unix_millis, UtcOffset::UTC)
    }

    #[test]
    fn accepts_sets_matching_the_exercise_mode() {
        let mut entry = SessionExercise::new(entry_id(10), &bench());
        let metrics = SetMetrics::WeightReps {
            load: Load::new(10_000, WeightUnit::Kilograms).unwrap(),
            reps: Reps::new(5).unwrap(),
        };
        entry.push_set(set(metrics)).unwrap();
        assert_eq!(entry.sets().len(), 1);
    }

    #[test]
    fn rejects_sets_from_another_mode() {
        let mut entry = SessionExercise::new(entry_id(10), &bench());
        let plank = SetMetrics::Duration {
            duration: DurationSecs::new(60).unwrap(),
            load: None,
        };
        assert_eq!(
            entry.push_set(set(plank)),
            Err(SessionError::ModeMismatch {
                expected: TrackingMode::WeightReps,
                found: TrackingMode::Duration,
            })
        );
        assert_eq!(entry.sets(), []);
    }

    #[test]
    fn starts_in_progress_and_finishes() {
        let mut session = Session::start(
            SessionId::from_uuid(Uuid::from_u128(3)),
            at(1_000),
            Source::Manual,
        );
        assert_eq!(session.ended_at(), None);
        session.finish(at(5_000)).unwrap();
        assert_eq!(session.ended_at(), Some(at(5_000)));
    }

    #[test]
    fn cannot_end_before_it_starts() {
        let mut session = Session::start(
            SessionId::from_uuid(Uuid::from_u128(3)),
            at(5_000),
            Source::Manual,
        );
        assert_eq!(
            session.finish(at(1_000)),
            Err(SessionError::EndsBeforeStart)
        );
        assert_eq!(session.ended_at(), None);
    }

    fn finished(started_at: i64, ended_at: i64) -> Session {
        let mut session = Session::start(
            SessionId::from_uuid(Uuid::from_u128(3)),
            at(started_at),
            Source::Manual,
        );
        session.finish(at(ended_at)).unwrap();
        session
    }

    #[test]
    fn both_times_move_in_one_step() {
        /* One at a time, either order would end before it starts. */
        let mut later = finished(1_000, 2_000);
        later.reschedule(at(5_000), Some(at(6_000))).unwrap();
        assert_eq!(later, finished(5_000, 6_000));
        later.reschedule(at(1_000), Some(at(2_000))).unwrap();
        assert_eq!(later, finished(1_000, 2_000));
    }

    #[test]
    fn rescheduling_keeps_an_end_it_is_not_given() {
        let mut session = finished(1_000, 2_000);
        session.reschedule(at(1_500), None).unwrap();
        assert_eq!(session, finished(1_500, 2_000));
        for (start, end) in [(2_001, None), (1_000, Some(at(999)))] {
            assert_eq!(
                session.reschedule(at(start), end),
                Err(SessionError::EndsBeforeStart)
            );
            assert_eq!(session, finished(1_500, 2_000), "unchanged");
        }
    }

    #[test]
    fn rescheduling_never_finishes_a_session() {
        let mut session = Session::start(
            SessionId::from_uuid(Uuid::from_u128(3)),
            at(1_000),
            Source::Manual,
        );
        assert_eq!(
            session.reschedule(at(500), Some(at(2_000))),
            Err(SessionError::NotFinished)
        );
        assert_eq!(session.started_at(), at(1_000), "unchanged");
        session.reschedule(at(500), None).unwrap();
        assert_eq!((session.started_at(), session.ended_at()), (at(500), None));
    }

    #[test]
    fn only_entries_with_nothing_recorded_are_empty() {
        let mut session = finished(0, 1);
        let mut noted = SessionExercise::new(entry_id(12), &bench());
        noted.set_note(Some(Note::new("elbow pain, skipped").unwrap()));
        let mut logged = three_sets();
        logged.set_note(None);
        let empty = |id| SessionExercise::new(entry_id(id), &bench());
        session
            .set_exercises(vec![empty(1), logged.clone(), noted.clone(), empty(2)])
            .unwrap();
        session.remove_empty_exercises();
        assert_eq!(session.exercises(), [logged, noted]);
    }

    #[test]
    fn logs_sets_through_the_session() {
        let mut session = Session::start(
            SessionId::from_uuid(Uuid::from_u128(3)),
            at(0),
            Source::Manual,
        );
        session
            .add_exercise(SessionExercise::new(entry_id(10), &bench()))
            .unwrap();
        let metrics = SetMetrics::WeightReps {
            load: Load::new(6_000, WeightUnit::Kilograms).unwrap(),
            reps: Reps::new(8).unwrap(),
        };
        session.exercises_mut()[0].push_set(set(metrics)).unwrap();
        assert_eq!(session.exercises()[0].sets().len(), 1);
    }

    #[test]
    fn finished_sessions_stay_editable() {
        let mut session = Session::start(
            SessionId::from_uuid(Uuid::from_u128(3)),
            at(0),
            Source::Manual,
        );
        session
            .add_exercise(SessionExercise::new(entry_id(10), &bench()))
            .unwrap();
        session.finish(at(5_000)).unwrap();
        session.finish(at(7_000)).unwrap();
        assert_eq!(session.ended_at(), Some(at(7_000)));
        let metrics = SetMetrics::WeightReps {
            load: Load::new(6_000, WeightUnit::Kilograms).unwrap(),
            reps: Reps::new(8).unwrap(),
        };
        session.exercises_mut()[0].push_set(set(metrics)).unwrap();
        assert_eq!(session.exercises()[0].sets().len(), 1);
    }

    #[test]
    fn finds_entries_by_id_even_for_repeated_exercises() {
        let mut session = Session::start(
            SessionId::from_uuid(Uuid::from_u128(3)),
            at(0),
            Source::Manual,
        );
        session
            .add_exercise(SessionExercise::new(entry_id(10), &bench()))
            .unwrap();
        session
            .add_exercise(SessionExercise::new(entry_id(11), &bench()))
            .unwrap();
        assert_eq!(session.entry(entry_id(11)).unwrap().id(), entry_id(11));
        assert!(session.entry(entry_id(12)).is_none());
        let metrics = SetMetrics::WeightReps {
            load: Load::new(6_000, WeightUnit::Kilograms).unwrap(),
            reps: Reps::new(8).unwrap(),
        };
        session
            .entry_mut(entry_id(11))
            .unwrap()
            .push_set(set(metrics))
            .unwrap();
        assert_eq!(session.exercises()[0].sets().len(), 0);
        assert_eq!(session.exercises()[1].sets().len(), 1);
    }

    #[test]
    fn rejects_a_second_entry_with_the_same_id() {
        let mut session = Session::start(
            SessionId::from_uuid(Uuid::from_u128(3)),
            at(0),
            Source::Manual,
        );
        session
            .add_exercise(SessionExercise::new(entry_id(10), &bench()))
            .unwrap();
        assert_eq!(
            session.add_exercise(SessionExercise::new(entry_id(10), &bench())),
            Err(SessionError::DuplicateEntry(entry_id(10)))
        );
        assert_eq!(session.exercises().len(), 1);
    }

    #[test]
    fn replacing_every_entry_refuses_a_duplicate_and_changes_nothing() {
        let entry = |id| SessionExercise::new(entry_id(id), &bench());
        let mut session = Session::start(
            SessionId::from_uuid(Uuid::from_u128(1)),
            at(0),
            Source::Manual,
        );
        session.add_exercise(entry(10)).unwrap();
        assert_eq!(
            session.set_exercises(vec![entry(11), entry(12), entry(11)]),
            Err(SessionError::DuplicateEntry(entry_id(11)))
        );
        assert_eq!(session.exercises(), [entry(10)]);
        session.set_exercises(vec![entry(12), entry(11)]).unwrap();
        assert_eq!(session.exercises(), [entry(12), entry(11)]);
    }

    fn bench_set(id: u128, reps: u16) -> LoggedSet {
        LoggedSet {
            id: SetId::from_uuid(Uuid::from_u128(id)),
            ..set(SetMetrics::WeightReps {
                load: Load::new(10_000, WeightUnit::Kilograms).unwrap(),
                reps: Reps::new(reps).unwrap(),
            })
        }
    }

    /** An entry with sets 1, 2 and 3, of 8, 9 and 7 reps. */
    fn three_sets() -> SessionExercise {
        let mut entry = SessionExercise::new(entry_id(10), &bench());
        for (id, reps) in [(1, 8), (2, 9), (3, 7)] {
            entry.push_set(bench_set(id, reps)).unwrap();
        }
        entry
    }

    #[test]
    fn replacing_a_set_keeps_its_place_and_returns_the_old_one() {
        let mut entry = three_sets();
        let old = entry.replace_set(bench_set(2, 5)).unwrap();
        assert_eq!(old, Some(bench_set(2, 9)));
        assert_eq!(
            entry.sets(),
            [bench_set(1, 8), bench_set(2, 5), bench_set(3, 7)]
        );
    }

    #[test]
    fn replacing_a_set_that_is_not_here_adds_nothing() {
        let mut entry = three_sets();
        assert_eq!(entry.replace_set(bench_set(404, 5)), Ok(None));
        assert_eq!(entry, three_sets());
    }

    #[test]
    fn a_replacement_must_match_the_mode() {
        let mut entry = three_sets();
        let plank = LoggedSet {
            metrics: SetMetrics::Duration {
                duration: DurationSecs::new(60).unwrap(),
                load: None,
            },
            ..bench_set(2, 1)
        };
        assert_eq!(
            entry.replace_set(plank),
            Err(SessionError::ModeMismatch {
                expected: TrackingMode::WeightReps,
                found: TrackingMode::Duration,
            })
        );
        assert_eq!(entry, three_sets());
    }

    #[test]
    fn removing_a_set_keeps_the_order_of_the_rest() {
        let mut entry = three_sets();
        let id = SetId::from_uuid(Uuid::from_u128(2));
        assert_eq!(entry.remove_set(id), Some(bench_set(2, 9)));
        assert_eq!(entry.sets(), [bench_set(1, 8), bench_set(3, 7)]);
        assert_eq!(entry.remove_set(id), None, "already gone");
    }

    #[test]
    fn removing_an_entry_leaves_a_repeat_of_the_same_exercise() {
        let mut session = Session::start(
            SessionId::from_uuid(Uuid::from_u128(3)),
            at(0),
            Source::Manual,
        );
        session.add_exercise(three_sets()).unwrap();
        session
            .add_exercise(SessionExercise::new(entry_id(11), &bench()))
            .unwrap();
        assert_eq!(session.remove_exercise(entry_id(10)), Some(three_sets()));
        assert_eq!(session.exercises().len(), 1);
        assert_eq!(session.exercises()[0].id(), entry_id(11));
        assert_eq!(session.remove_exercise(entry_id(10)), None);
    }
}
