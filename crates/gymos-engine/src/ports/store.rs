/*!
 * The store port: a closure-scoped unit of work (kernel-architecture §5.3).
 *
 * The engine decides *what* belongs in one transaction by doing all of it
 * inside one [`Store::write`] closure. The store decides *how* to make that
 * atomic: a SQLite transaction in `gymos-store`, a cloned state in the
 * testkit fake.
 *
 * Writes work on whole aggregates. There are no per-field setters, so
 * business sequencing never leaks into an adapter, and each domain type
 * checks its own rules before it is saved.
 */

use gymos_domain::{
    Activity, ActivityId, ActivityKind, Exercise, ExerciseId, LiftSet, Name, Session,
    SessionExercise, SessionExerciseId, SessionId, SetId, TemplateId, Timestamp,
};

use crate::command::{CommandId, CommandOutcome};
use crate::error::{EngineError, RepoError};

/**
 * Persistent storage for exercises, sessions, activities and applied
 * commands.
 *
 * Every command makes exactly one [`write`](Store::write) call. Queries use
 * [`read`](Store::read).
 */
pub trait Store: Send + Sync {
    /** A read-only view, valid for one [`read`](Store::read) call. */
    type Read<'t>: ReadTx;
    /** A read-write transaction, valid for one [`write`](Store::write) call. */
    type Write<'t>: WriteTx;

    /**
     * Runs `f` against a consistent, read-only view of the store.
     *
     * # Errors
     *
     * Whatever `f` returns, or [`EngineError::Repo`] if the view can't be
     * opened.
     */
    fn read<R>(
        &self,
        f: impl FnOnce(&Self::Read<'_>) -> Result<R, EngineError>,
    ) -> Result<R, EngineError>;

    /**
     * Runs `f` in one transaction. Everything `f` wrote is committed if it
     * returns `Ok`, and nothing is if it returns `Err`.
     *
     * # Errors
     *
     * Whatever `f` returns (after rolling back), or [`EngineError::Repo`] if
     * the transaction can't be opened or committed.
     */
    fn write<R>(
        &self,
        f: impl FnOnce(&mut Self::Write<'_>) -> Result<R, EngineError>,
    ) -> Result<R, EngineError>;
}

/**
 * What a "last time" search needs to know about a session, without loading
 * its sets. Adapters build it with [`SessionHeader::of`] or from an indexed
 * query.
 */
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SessionHeader {
    /** The session. */
    pub id: SessionId,
    /** When it started. */
    pub started_at: Timestamp,
    /** When it ended, or `None` while unfinished. */
    pub ended_at: Option<Timestamp>,
    /** The template it was started from. */
    pub template: Option<TemplateId>,
    /** Whether the user marked it as a deload. */
    pub deload: bool,
}

impl SessionHeader {
    /** The header of a loaded session. */
    pub const fn of(session: &Session) -> Self {
        Self {
            id: session.id(),
            started_at: session.started_at(),
            ended_at: session.ended_at(),
            template: session.template(),
            deload: session.is_deload(),
        }
    }
}

/**
 * What a list shows about a session, so a row says what the workout was
 * without loading its sets. Adapters build it with [`SessionSummary::of`]
 * or from one query per list, never one per session.
 */
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionSummary {
    /** When it happened, and how it counts. */
    pub header: SessionHeader,
    /** Its title. */
    pub title: Option<Name>,
    /** The exercise of each entry, in order. One done twice is listed twice. */
    pub exercises: Vec<ExerciseId>,
    /** How many sets were logged, of any type. */
    pub sets: usize,
}

impl SessionSummary {
    /** The summary of a loaded session. */
    pub fn of(session: &Session) -> Self {
        let entries = session.exercises();
        Self {
            header: SessionHeader::of(session),
            title: session.title().cloned(),
            exercises: entries.iter().map(SessionExercise::exercise).collect(),
            sets: entries.iter().map(|entry| entry.sets().len()).sum(),
        }
    }
}

/**
 * What the records are computed from (PROMPT-8 §5.4): the sessions, and
 * every live weight × reps set with the session it belongs to. Nothing
 * else about a set: the records use the reps that were done, never a
 * rating (R-7).
 */
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrainingHistory {
    /** The live sessions, finished or not, in no particular order. */
    pub sessions: Vec<SessionHeader>,
    /**
     * Their weight × reps sets of every type, warm-ups included, grouped
     * by session, then in entry order, then in set order.
     */
    pub sets: Vec<(SessionId, LiftSet)>,
}

/** Reads, inside either kind of transaction. */
pub trait ReadTx {
    /**
     * Loads one exercise.
     *
     * # Errors
     *
     * [`RepoError`] if the store fails or the stored row is invalid.
     */
    fn exercise(&self, id: ExerciseId) -> Result<Option<Exercise>, RepoError>;

    /**
     * Loads one session with all its entries and sets.
     *
     * # Errors
     *
     * [`RepoError`] if the store fails or the stored rows are invalid.
     */
    fn session(&self, id: SessionId) -> Result<Option<Session>, RepoError>;

    /**
     * Lists every session with at least one entry for `exercise`, in no
     * particular order. Finished or not, deload or not: choosing among them
     * is a business rule, so the engine does it.
     *
     * # Errors
     *
     * [`RepoError`] if the store fails or a stored row is invalid.
     */
    fn sessions_containing(&self, exercise: ExerciseId) -> Result<Vec<SessionHeader>, RepoError>;

    /**
     * Lists every exercise, in no particular order. Ordering them for a
     * screen is the engine's job.
     *
     * # Errors
     *
     * [`RepoError`] if the store fails or a stored row is invalid.
     */
    fn exercises(&self) -> Result<Vec<Exercise>, RepoError>;

    /**
     * One page of sessions, newest first: ordered by `started_at` (UTC
     * milliseconds), then by ID, both descending, the same order "last
     * time" uses (DD-15 rule 3). Finished or not, deload or not.
     *
     * With `before`, the page starts strictly after that position in this
     * order; the offset of its timestamp is ignored. Paging by position
     * rather than by count (keyset pagination) keeps pages stable while new
     * sessions are logged. At most `limit` headers are returned, so a
     * `limit` of zero returns none.
     *
     * # Errors
     *
     * [`RepoError`] if the store fails or a stored row is invalid.
     */
    fn sessions_page(
        &self,
        before: Option<(Timestamp, SessionId)>,
        limit: u16,
    ) -> Result<Vec<SessionHeader>, RepoError>;

    /**
     * The same page as [`sessions_page`](ReadTx::sessions_page), with what a
     * history list shows about each session.
     *
     * # Errors
     *
     * [`RepoError`] if the store fails or a stored row is invalid.
     */
    fn session_summaries(
        &self,
        before: Option<(Timestamp, SessionId)>,
        limit: u16,
    ) -> Result<Vec<SessionSummary>, RepoError>;

    /**
     * Every session without an end time, in the order of
     * [`sessions_page`](ReadTx::sessions_page), wherever it falls among the
     * finished ones.
     *
     * # Errors
     *
     * [`RepoError`] if the store fails or a stored row is invalid.
     */
    fn unfinished_sessions(&self) -> Result<Vec<SessionSummary>, RepoError>;

    /**
     * Loads one activity.
     *
     * # Errors
     *
     * [`RepoError`] if the store fails or the stored row is invalid.
     */
    fn activity(&self, id: ActivityId) -> Result<Option<Activity>, RepoError>;

    /**
     * One page of activities of one kind, newest first, with the same order
     * and the same `before` and `limit` rules as
     * [`sessions_page`](ReadTx::sessions_page).
     *
     * # Errors
     *
     * [`RepoError`] if the store fails or a stored row is invalid.
     */
    fn activities_page(
        &self,
        kind: ActivityKind,
        before: Option<(Timestamp, ActivityId)>,
        limit: u16,
    ) -> Result<Vec<Activity>, RepoError>;

    /**
     * Lists every activity of every kind, in no particular order. An export
     * must not miss any, so it doesn't go through a list of kinds that a new
     * one could be left out of.
     *
     * # Errors
     *
     * [`RepoError`] if the store fails or a stored row is invalid.
     */
    fn activities(&self) -> Result<Vec<Activity>, RepoError>;

    /**
     * Whether a session with this ID was stored and then deleted. False for
     * a live one and for one never stored, which
     * [`session`](ReadTx::session) alone can't tell apart from a deleted one.
     *
     * # Errors
     *
     * [`RepoError`] if the store fails.
     */
    fn session_was_deleted(&self, id: SessionId) -> Result<bool, RepoError>;

    /**
     * Whether an activity with this ID was stored and then deleted.
     *
     * # Errors
     *
     * [`RepoError`] if the store fails.
     */
    fn activity_was_deleted(&self, id: ActivityId) -> Result<bool, RepoError>;

    /**
     * The session an entry ID belongs to, even if the entry or the session
     * was deleted: an ID is never reused by another session.
     *
     * # Errors
     *
     * [`RepoError`] if the store fails or the stored row is invalid.
     */
    fn entry_owner(&self, id: SessionExerciseId) -> Result<Option<SessionId>, RepoError>;

    /**
     * The session a set ID belongs to, under the same rule as
     * [`entry_owner`](ReadTx::entry_owner).
     *
     * # Errors
     *
     * [`RepoError`] if the store fails or the stored row is invalid.
     */
    fn set_owner(&self, id: SetId) -> Result<Option<SessionId>, RepoError>;

    /**
     * The training history the records read (PROMPT-8 §5.4). With an
     * exercise, only the sessions containing it and only its sets; without
     * one, every session and every weight × reps set.
     *
     * Adapters read it with a fixed number of statements, however long the
     * history is: never one per session.
     *
     * # Errors
     *
     * [`RepoError`] if the store fails or a stored row is invalid.
     */
    fn training_history(&self, exercise: Option<ExerciseId>) -> Result<TrainingHistory, RepoError>;
}

/** Writes, inside a [`Store::write`] transaction. */
pub trait WriteTx: ReadTx {
    /**
     * Starts applying `command`: returns the outcome it had if it was
     * already applied in a committed write or earlier in this one, and
     * `None` if it is new. On `Some`, the engine changes nothing and
     * returns that outcome again (DD-15, S-7).
     *
     * # Errors
     *
     * [`RepoError`] if the store fails or the stored outcome is invalid.
     */
    fn begin_command(&mut self, command: CommandId) -> Result<Option<CommandOutcome>, RepoError>;

    /**
     * Records that `command` was applied with `outcome`. It is part of this
     * transaction, so it is rolled back with everything else if the write
     * fails.
     *
     * # Errors
     *
     * [`RepoError`] if the store fails.
     */
    fn finish_command(
        &mut self,
        command: CommandId,
        outcome: CommandOutcome,
    ) -> Result<(), RepoError>;

    /**
     * Inserts or replaces an exercise.
     *
     * # Errors
     *
     * [`RepoError`] if the store fails.
     */
    fn save_exercise(&mut self, exercise: &Exercise) -> Result<(), RepoError>;

    /**
     * Inserts or replaces a whole session: its fields, entries and sets.
     * Anything stored for the session but missing from `session` is
     * removed.
     *
     * # Errors
     *
     * [`RepoError`] if the store fails.
     */
    fn save_session(&mut self, session: &Session) -> Result<(), RepoError>;

    /**
     * Removes a session with its entries and sets, so no read returns any
     * of them again. Removing one that isn't stored changes nothing.
     *
     * [`save_session`](WriteTx::save_session) would store it again, so a
     * command that changes a session always loads it first.
     *
     * # Errors
     *
     * [`RepoError`] if the store fails.
     */
    fn delete_session(&mut self, session: SessionId) -> Result<(), RepoError>;

    /**
     * Inserts or replaces an activity.
     *
     * # Errors
     *
     * [`RepoError`] if the store fails.
     */
    fn save_activity(&mut self, activity: &Activity) -> Result<(), RepoError>;

    /**
     * Removes an activity, so no read returns it again. Removing one that
     * isn't stored changes nothing.
     *
     * # Errors
     *
     * [`RepoError`] if the store fails.
     */
    fn delete_activity(&mut self, activity: ActivityId) -> Result<(), RepoError>;
}
