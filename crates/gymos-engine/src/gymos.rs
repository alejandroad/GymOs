/*! The `GymOs` struct: the engine's single entry point. */

use core::fmt;

use gymos_domain::{
    Activity, ActivityId, ActivityKind, Exercise, RecordKind, Session, SessionExerciseId,
    SessionId, Subject, Timestamp,
};

use crate::command::{Command, CommandOutcome};
use crate::commands;
use crate::error::EngineError;
use crate::import::{ImportPreview, Snapshot};
use crate::ports::{Clock, Ports, SessionSummary, Store};
use crate::queries::{
    self, Baseline, EntryGuide, Medalled, RecordPage, RecordsBoard, SessionVerdicts,
};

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
     * - [`EngineError::Import`] if an archive can't be imported.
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
     * What guides the logging of one entry: last time, the target for each
     * set with the exercise's current scheme, the next set's target, and how
     * each logged set compares. All from one snapshot.
     *
     * # Errors
     *
     * - [`EngineError::NotFound`] if the session, the entry or its exercise
     *   is missing.
     * - [`EngineError::Repo`] if the store fails or its data is
     *   inconsistent.
     */
    pub fn entry_guide(
        &self,
        session: SessionId,
        entry: SessionExerciseId,
    ) -> Result<EntryGuide, EngineError> {
        self.store
            .read(|tx| queries::entry_guide(tx, session, entry))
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
     * Every record you own: the current best of every category with how it
     * climbed, the medal counts and the newest gold (PROMPT-8 §5.4). Built
     * from finished sessions and every run, on read.
     *
     * # Errors
     *
     * [`EngineError::Repo`] if the store fails or a stored row is invalid.
     */
    pub fn records_board(&self) -> Result<RecordsBoard, EngineError> {
        let now = self.clock.now();
        self.store.read(|tx| queries::records_board(tx, now))
    }

    /**
     * One category's attempts in today's order, from `offset`, at most
     * `limit` of them, with the medal each earned on its day.
     *
     * # Errors
     *
     * [`EngineError::Repo`] if the store fails or a stored row is invalid.
     */
    pub fn record_page(
        &self,
        subject: Subject,
        kind: RecordKind,
        offset: usize,
        limit: usize,
    ) -> Result<RecordPage, EngineError> {
        let now = self.clock.now();
        self.store
            .read(|tx| queries::record_page(tx, subject, kind, offset, limit, now))
    }

    /**
     * The medals and mentions of each of `sessions`, best first, in the
     * order given. A session in progress shows what it would earn now; an
     * unknown or deleted one has none.
     *
     * # Errors
     *
     * [`EngineError::Repo`] if the store fails or a stored row is invalid.
     */
    pub fn medals_of_sessions(
        &self,
        sessions: &[SessionId],
    ) -> Result<Vec<(SessionId, Vec<Medalled>)>, EngineError> {
        let now = self.clock.now();
        self.store
            .read(|tx| queries::medals_of_sessions(tx, sessions, now))
    }

    /**
     * The medals of each of `runs`, best first, in the order given.
     *
     * # Errors
     *
     * [`EngineError::Repo`] if the store fails or a stored row is invalid.
     */
    pub fn medals_of_runs(
        &self,
        runs: &[ActivityId],
    ) -> Result<Vec<(ActivityId, Vec<Medalled>)>, EngineError> {
        let now = self.clock.now();
        self.store.read(|tx| queries::medals_of_runs(tx, runs, now))
    }

    /**
     * The newest `limit` settled medals across everything, newest first.
     *
     * # Errors
     *
     * [`EngineError::Repo`] if the store fails or a stored row is invalid.
     */
    pub fn recent_medals(&self, limit: usize) -> Result<Vec<Medalled>, EngineError> {
        let now = self.clock.now();
        self.store.read(|tx| queries::recent_medals(tx, limit, now))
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
     * A page of session summaries for a history list, newest first: by
     * `started_at` (UTC), then by ID, both descending (the order "last
     * time" uses, DD-15). Unfinished and deload sessions are included.
     *
     * `cursor` is the start time and ID of the last session of the previous
     * page; `None` starts from the newest session. Pages are keyed by
     * position, not by count, so logging a new session never shifts or
     * repeats a later page. At most `limit` are returned; a page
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
    ) -> Result<Vec<SessionSummary>, EngineError> {
        self.store
            .read(|tx| queries::sessions_before(tx, cursor, limit))
    }

    /**
     * Every session in progress, in the order of
     * [`GymOs::sessions_before`]. There can be several, and one can be older
     * than a finished session.
     *
     * # Errors
     *
     * [`EngineError::Repo`] if the store fails or a stored row is invalid.
     */
    pub fn unfinished_sessions(&self) -> Result<Vec<SessionSummary>, EngineError> {
        self.store.read(|tx| queries::unfinished_sessions(tx))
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

    /**
     * Everything logged, as one consistent view: every live exercise,
     * session and activity, in no particular order. A link to a deleted
     * session is left out, because the session is too.
     *
     * # Errors
     *
     * [`EngineError::Repo`] if the store fails or a stored row is invalid.
     */
    pub fn export_snapshot(&self) -> Result<Snapshot, EngineError> {
        self.store.read(|tx| queries::export_snapshot(tx))
    }

    /**
     * What importing `snapshot` would do, without doing it. Pass the result
     * to [`ImportArchive`](crate::ImportArchive) to import it.
     *
     * # Errors
     *
     * - [`EngineError::Import`] if the snapshot contradicts itself or names
     *   something that doesn't exist. An item that differs from the stored
     *   one is not an error here: it is
     *   [`ImportPreview::conflict`](crate::ImportPreview::conflict).
     * - [`EngineError::Repo`] if the store fails or a stored row is invalid.
     */
    pub fn preview_import(&self, snapshot: &Snapshot) -> Result<ImportPreview, EngineError> {
        self.store.read(|tx| queries::preview_import(tx, snapshot))
    }
}

impl<P: Ports> fmt::Debug for GymOs<P> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GymOs").finish_non_exhaustive()
    }
}
