/*! The `GymOs` struct: the engine's single entry point. */

use core::fmt;

use gymos_domain::{
    Activity, ActivityId, ActivityKind, Exercise, Session, SessionExerciseId, SessionId, Timestamp,
};

use crate::command::{Command, CommandOutcome};
use crate::commands;
use crate::error::EngineError;
use crate::ports::{Ports, SessionHeader, Store};
use crate::queries::{self, Baseline, SessionVerdicts};

/**
 * The GymOs engine: commands that change state and queries that read it,
 * over one set of [`Ports`].
 *
 * Methods take `&self` and are synchronous, so the shell can share one
 * `GymOs` across threads; locking, if any, lives inside the store.
 */
pub struct GymOs<P: Ports> {
    pub(crate) store: P::Store,
    pub(crate) clock: P::Clock,
    pub(crate) ids: P::Ids,
}

impl<P: Ports> GymOs<P> {
    /** Builds the engine over concrete ports. */
    pub const fn new(store: P::Store, clock: P::Clock, ids: P::Ids) -> Self {
        Self { store, clock, ids }
    }

    /**
     * Applies one command in one transaction. Applying the same
     * [`CommandId`](crate::CommandId) again changes nothing and returns the
     * outcome of the first application.
     *
     * # Errors
     *
     * - [`EngineError::NotFound`] if the command names a missing session,
     *   entry, set or exercise. A deleted one is missing.
     * - [`EngineError::Domain`] if a domain rule rejects the change, such as
     *   a set in the wrong tracking mode or an end time before the start.
     * - [`EngineError::Repo`] if the store fails.
     *
     * On any error nothing is written, not even the command's ID.
     */
    pub fn execute(&self, command: Command) -> Result<CommandOutcome, EngineError> {
        commands::execute(self, command)
    }

    /**
     * The baseline that `entry` in `session` is compared against, or `None`
     * if no earlier session qualifies (D-1). Never a deload and never an
     * unfinished session.
     *
     * # Errors
     *
     * - [`EngineError::NotFound`] if the session or the entry is missing.
     * - [`EngineError::Repo`] if the store fails or its data is
     *   inconsistent.
     */
    pub fn last_time(
        &self,
        session: SessionId,
        entry: SessionExerciseId,
    ) -> Result<Option<Baseline>, EngineError> {
        self.store.read(|tx| queries::last_time(tx, session, entry))
    }

    /**
     * One verdict per entry of `session`, in order, plus the session's
     * counts. Computed on read with each exercise's current scheme (D-6).
     *
     * # Errors
     *
     * - [`EngineError::NotFound`] if the session, or an exercise one of its
     *   entries names, is missing.
     * - [`EngineError::Domain`] if stored data is inconsistent, such as a
     *   baseline tracked in another mode (D-4). A mode without overload
     *   rules is not an error: its entry is
     *   [`EntryOutcome::Unsupported`](crate::EntryOutcome::Unsupported).
     * - [`EngineError::Repo`] if the store fails.
     */
    pub fn session_verdicts(&self, session: SessionId) -> Result<SessionVerdicts, EngineError> {
        self.store.read(|tx| queries::session_verdicts(tx, session))
    }

    /**
     * Every exercise, ordered by name ignoring case, then by the exact
     * name, then by ID, so equal names still have a fixed order.
     *
     * # Errors
     *
     * [`EngineError::Repo`] if the store fails or a stored exercise is
     * invalid.
     */
    pub fn exercises(&self) -> Result<Vec<Exercise>, EngineError> {
        self.store.read(|tx| queries::exercises(tx))
    }

    /**
     * One whole session, with its entries and sets, for showing or
     * reviewing it. It is a copy: changes go through [`GymOs::execute`].
     *
     * # Errors
     *
     * - [`EngineError::NotFound`] if the session is missing.
     * - [`EngineError::Repo`] if the store fails or its data is invalid.
     */
    pub fn session(&self, session: SessionId) -> Result<Session, EngineError> {
        self.store.read(|tx| queries::session(tx, session))
    }

    /**
     * A page of session headers for a history list, newest first: by
     * `started_at` (UTC), then by ID, both descending (the order "last
     * time" uses, DD-15). Unfinished and deload sessions are included.
     *
     * `cursor` is the start time and ID of the last header of the previous
     * page; `None` starts from the newest session. Pages are keyed by
     * position, not by count, so logging a new session never shifts or
     * repeats a later page. At most `limit` headers are returned; a page
     * shorter than `limit` is the last one.
     *
     * # Errors
     *
     * [`EngineError::Repo`] if the store fails or a stored row is invalid.
     */
    pub fn sessions_before(
        &self,
        cursor: Option<(Timestamp, SessionId)>,
        limit: u16,
    ) -> Result<Vec<SessionHeader>, EngineError> {
        self.store
            .read(|tx| queries::sessions_before(tx, cursor, limit))
    }

    /**
     * A page of recorded activities of one kind, newest first: by start
     * (UTC), then by ID, both descending. `cursor` and `limit` work as in
     * [`GymOs::sessions_before`].
     *
     * # Errors
     *
     * [`EngineError::Repo`] if the store fails or a stored row is invalid.
     */
    pub fn activities_before(
        &self,
        kind: ActivityKind,
        cursor: Option<(Timestamp, ActivityId)>,
        limit: u16,
    ) -> Result<Vec<Activity>, EngineError> {
        self.store
            .read(|tx| queries::activities_before(tx, kind, cursor, limit))
    }
}

impl<P: Ports> fmt::Debug for GymOs<P> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GymOs").finish_non_exhaustive()
    }
}
