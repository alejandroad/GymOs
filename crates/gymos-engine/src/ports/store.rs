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
    Activity, ActivityId, ActivityKind, Exercise, ExerciseId, Session, SessionId, TemplateId,
    Timestamp,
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
