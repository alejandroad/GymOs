/*!
 * # gymos-engine
 *
 * The GymOs engine: the `GymOs` struct, the commands that change state, the
 * queries that read it, and the ports (traits) it needs from the outside
 * world (store, clock, ID generator).
 *
 * ## Rules for this crate
 *
 * - **Owns the ports.** The engine defines the traits; adapters such as
 *   `gymos-store` implement them (dependency inversion, DD-03).
 * - **Orchestrates, doesn't decide.** Business rules live in `gymos-domain`.
 *   The engine sequences load, decide and persist inside one transaction.
 * - **Synchronous.** No async runtime here; the shell decides how to keep
 *   the UI responsive.
 * - **Dependencies:** `gymos-domain` and `thiserror` only. Never SQLite,
 *   never Tauri.
 *
 * ## Shape
 *
 * ```text
 * GymOs<P: Ports>
 *   execute(Command)                -> CommandOutcome      one store.write each
 *   last_time(session, entry)       -> Option<Baseline>    one store.read
 *   entry_guide(session, entry)     -> EntryGuide          one store.read
 *   session_verdicts(session)       -> SessionVerdicts     one store.read
 *   exercises()                     -> Vec<Exercise>       one store.read
 *   session(session)                -> Session             one store.read
 *   sessions_before(cursor, limit)  -> Vec<SessionSummary> one store.read
 *   unfinished_sessions()           -> Vec<SessionSummary> one store.read
 *   activities_before(kind, …)      -> Vec<Activity>       one store.read
 *   export_snapshot()               -> Snapshot            one store.read
 *   preview_import(snapshot)        -> ImportPreview       one store.read
 * ```
 */

mod command;
mod commands;
mod error;
mod gymos;
mod import;
mod load;
mod ports;
mod queries;

pub use command::{Command, CommandId, CommandKind, CommandOutcome};
pub use commands::{
    AddExercise, CreateExercise, DeleteActivity, DeleteSession, DeleteSet, EditActivity,
    EditSession, EditSet, FinishSession, ImportArchive, LogActivity, LogSet, RemoveExercise,
    SetDeload, StartSession, UpdateExercise,
};
pub use error::{DomainError, EngineError, Missing, RepoError};
pub use gymos::GymOs;
pub use import::{
    ImportCounts, ImportError, ImportItem, ImportPreview, Snapshot, SnapshotPlace, SnapshotProblem,
};
pub use ports::{
    Clock, IdGen, Ports, ReadTx, SessionHeader, SessionSummary, Store, TrainingHistory, WriteTx,
};
pub use queries::{
    Achievement, Baseline, BaselineRule, EntryGuide, EntryOutcome, EntryVerdict, Feat, MedalCounts,
    Medalled, NextTargets, RankedRow, RecordPage, RecordSummary, RecordsBoard, SessionVerdicts,
};
