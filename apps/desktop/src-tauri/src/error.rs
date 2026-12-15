/*!
 * The one error type that crosses IPC (DD-07, T-7).
 *
 * Every engine, domain, store and startup error is mapped here, once, to a
 * stable [`ErrorCode`]. The UI switches on the code and never parses the
 * message. The message is a generic English sentence chosen by the code,
 * never an internal detail: the full error goes to the local log instead
 * (T-10).
 *
 * Each mapping is an exhaustive `match` with no `_` arm, so a new variant
 * in the engine, the domain or the store fails to compile here until it is
 * given a code.
 */

use gymos_archive::ArchiveError;
use gymos_domain::progression::VerdictError;
use gymos_domain::{ActivityError, SessionError};
use gymos_engine::{
    DomainError, EngineError, ImportError, Missing, RepoError, SnapshotPlace, SnapshotProblem,
};
use gymos_store::OpenError;
use serde::Serialize;
use specta::Type;

/** What went wrong, as a stable code the UI switches on. */
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Type)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ErrorCode {
    /** A value the domain rejected; `field` names it. */
    InvalidInput,
    /** The command named an exercise that doesn't exist. */
    ExerciseNotFound,
    /** The command named a session that doesn't exist. */
    SessionNotFound,
    /** The session exists but has no such entry. */
    EntryNotFound,
    /** The entry exists but has no such set. */
    SetNotFound,
    /** A session's end would be before its start. */
    EndsBeforeStart,
    /** An end time was given for a session in progress. */
    SessionNotFinished,
    /** A set's measurements don't fit the exercise's tracking mode. */
    ModeMismatch,
    /** An entry with this ID is already in the session. */
    DuplicateEntry,
    /** The command named an activity that doesn't exist. */
    ActivityNotFound,
    /** An activity's moving time is longer than its total time. */
    MovingExceedsElapsed,
    /** An activity's maximum heart rate is below its average. */
    MaxHeartRateBelowAverage,
    /** A detail that this kind of activity doesn't record. */
    DetailNotAllowed,
    /** An archive breaks a rule of the format; `field` says where, if it is known. */
    ArchiveInvalid,
    /** An archive from a newer version of GymOs. */
    ArchiveTooNew,
    /** An archive over the size limit. */
    ArchiveTooLarge,
    /** Something in an archive is stored with other values. */
    ArchiveConflict,
    /** An import would no longer do what its preview said. */
    PreviewOutdated,
    /** The file the user picked couldn't be read or written. */
    FileFailed,
    /** Stored data doesn't fit together, so a verdict can't be computed. */
    DataInconsistent,
    /** Stored data can't be read back; the UI can offer a backup. */
    DataCorrupt,
    /** The database failed to read or write. */
    StorageFailed,
    /** The database was written by a newer GymOs. */
    SchemaTooNew,
    /** The database couldn't be opened for any other reason. */
    StoreUnavailable,
    /** A bug: a command panicked or returned something unexpected. */
    Internal,
}

impl ErrorCode {
    /** Every code, in declaration order. */
    pub const ALL: [Self; 25] = [
        Self::InvalidInput,
        Self::ExerciseNotFound,
        Self::SessionNotFound,
        Self::EntryNotFound,
        Self::SetNotFound,
        Self::EndsBeforeStart,
        Self::SessionNotFinished,
        Self::ModeMismatch,
        Self::DuplicateEntry,
        Self::ActivityNotFound,
        Self::MovingExceedsElapsed,
        Self::MaxHeartRateBelowAverage,
        Self::DetailNotAllowed,
        Self::ArchiveInvalid,
        Self::ArchiveTooNew,
        Self::ArchiveTooLarge,
        Self::ArchiveConflict,
        Self::PreviewOutdated,
        Self::FileFailed,
        Self::DataInconsistent,
        Self::DataCorrupt,
        Self::StorageFailed,
        Self::SchemaTooNew,
        Self::StoreUnavailable,
        Self::Internal,
    ];

    /**
     * The generic sentence sent with this code. The UI keeps its own
     * wording per code; this one is for logs and any client without it.
     */
    pub const fn message(self) -> &'static str {
        match self {
            Self::InvalidInput => "A value was not accepted.",
            Self::ExerciseNotFound => "That exercise doesn't exist.",
            Self::SessionNotFound => "That session doesn't exist.",
            Self::EntryNotFound => "That exercise isn't part of this session.",
            Self::SetNotFound => "That set isn't part of this exercise.",
            Self::EndsBeforeStart => "A session can't end before it starts.",
            Self::SessionNotFinished => "A session in progress has no end time to correct.",
            Self::ModeMismatch => "That set doesn't match how the exercise is tracked.",
            Self::DuplicateEntry => "That entry is already in this session.",
            Self::ActivityNotFound => "That activity doesn't exist.",
            Self::MovingExceedsElapsed => "Moving time can't exceed the total time.",
            Self::MaxHeartRateBelowAverage => "The maximum heart rate can't be below the average.",
            Self::DetailNotAllowed => "That detail doesn't fit this kind of activity.",
            Self::ArchiveInvalid => "That file isn't a valid GymOs archive.",
            Self::ArchiveTooNew => "That file was created by a newer version of GymOs.",
            Self::ArchiveTooLarge => "That file is larger than an archive can be.",
            Self::ArchiveConflict => "Something in that archive differs from the stored data.",
            Self::PreviewOutdated => "The data changed after the import was previewed.",
            Self::FileFailed => "Reading or writing the file failed.",
            Self::DataInconsistent => "Stored data doesn't fit together.",
            Self::DataCorrupt => "Some stored data is damaged and can't be read.",
            Self::StorageFailed => "Reading or saving data failed.",
            Self::SchemaTooNew => "The database was created by a newer version of GymOs.",
            Self::StoreUnavailable => "The database couldn't be opened.",
            Self::Internal => "Something went wrong inside GymOs.",
        }
    }
}

/** An error as the UI receives it. */
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct IpcError {
    /** What went wrong. */
    pub code: ErrorCode,
    /** A generic sentence for [`IpcError::code`]; never an internal detail. */
    pub message: String,
    /**
     * For `INVALID_INPUT`, the path of the rejected value in camelCase,
     * such as `set.metrics.reps`. For `ARCHIVE_INVALID`, its path in the
     * file, such as `sessions[3].entries[0].exercise`, if it has one.
     * `None` for every other code.
     */
    pub field: Option<String>,
}

impl IpcError {
    /** An error with the code's generic message and no field. */
    pub fn new(code: ErrorCode) -> Self {
        Self {
            code,
            message: code.message().to_owned(),
            field: None,
        }
    }

    /** `INVALID_INPUT` for the value at `field`. */
    pub fn invalid_input(field: impl Into<String>) -> Self {
        Self {
            field: Some(field.into()),
            ..Self::new(ErrorCode::InvalidInput)
        }
    }

    /** `ARCHIVE_INVALID` for the value at `path` in the file. */
    pub fn archive_invalid(path: impl Into<String>) -> Self {
        Self {
            field: Some(path.into()),
            ..Self::new(ErrorCode::ArchiveInvalid)
        }
    }
}

impl From<ErrorCode> for IpcError {
    fn from(code: ErrorCode) -> Self {
        Self::new(code)
    }
}

/** The code for an engine error (T-7). */
pub const fn engine_code(error: &EngineError) -> ErrorCode {
    match error {
        EngineError::Domain(DomainError::Session(session)) => match session {
            SessionError::EndsBeforeStart => ErrorCode::EndsBeforeStart,
            SessionError::NotFinished => ErrorCode::SessionNotFinished,
            SessionError::ModeMismatch { .. } => ErrorCode::ModeMismatch,
            SessionError::DuplicateEntry(_) => ErrorCode::DuplicateEntry,
        },
        EngineError::Domain(DomainError::Activity(activity)) => match activity {
            ActivityError::MovingExceedsElapsed => ErrorCode::MovingExceedsElapsed,
            ActivityError::MaxHeartRateBelowAverage => ErrorCode::MaxHeartRateBelowAverage,
            ActivityError::DistanceNotTracked(_) | ActivityError::SessionLinkNotAllowed(_) => {
                ErrorCode::DetailNotAllowed
            }
        },
        /* The engine never pairs different exercises, and a mode can't
         * change once sets exist (D-4), so these mean stored data is
         * inconsistent. An unsupported mode never reaches here: its entry
         * is reported as `Unsupported`, not as an error. */
        EngineError::Domain(DomainError::Verdict(
            VerdictError::UnsupportedMode(_)
            | VerdictError::ExerciseMismatch { .. }
            | VerdictError::ModeMismatch { .. },
        )) => ErrorCode::DataInconsistent,
        EngineError::Repo(RepoError::Corrupt(_)) => ErrorCode::DataCorrupt,
        EngineError::Repo(RepoError::Backend(_)) => ErrorCode::StorageFailed,
        EngineError::NotFound(Missing::Exercise(_)) => ErrorCode::ExerciseNotFound,
        EngineError::NotFound(Missing::Session(_)) => ErrorCode::SessionNotFound,
        EngineError::NotFound(Missing::Entry { .. }) => ErrorCode::EntryNotFound,
        EngineError::NotFound(Missing::Set { .. }) => ErrorCode::SetNotFound,
        EngineError::NotFound(Missing::Activity(_)) => ErrorCode::ActivityNotFound,
        EngineError::Import(ImportError::Invalid { .. }) => ErrorCode::ArchiveInvalid,
        EngineError::Import(ImportError::Conflict(_)) => ErrorCode::ArchiveConflict,
        EngineError::Import(ImportError::PreviewChanged) => ErrorCode::PreviewOutdated,
    }
}

/**
 * Where a snapshot's problem is in the file it was read from, in the form
 * `gymos-archive` uses. Decoding keeps the file's order, so positions match.
 */
fn archive_path(place: SnapshotPlace, problem: SnapshotProblem) -> String {
    let item = match place {
        SnapshotPlace::Exercise(n) => format!("exercises[{n}]"),
        SnapshotPlace::Session(n) => format!("sessions[{n}]"),
        SnapshotPlace::Entry { session, entry } => format!("sessions[{session}].entries[{entry}]"),
        SnapshotPlace::Set {
            session,
            entry,
            set,
        } => format!("sessions[{session}].entries[{entry}].sets[{set}]"),
        SnapshotPlace::Activity(n) => format!("activities[{n}]"),
    };
    let field = match problem {
        SnapshotProblem::DuplicateId => "id",
        SnapshotProblem::MissingExercise => "exercise",
        SnapshotProblem::ModeMismatch => "mode",
        SnapshotProblem::MissingSession => "linkedSession",
    };
    format!("{item}.{field}")
}

/** The code for a failure to open the database at startup (T-8). */
pub const fn open_code(error: &OpenError) -> ErrorCode {
    match error {
        OpenError::NewerSchema { .. } => ErrorCode::SchemaTooNew,
        OpenError::UnknownSchema(_)
        | OpenError::InvalidBackupLabel
        | OpenError::NonUtf8Path(_)
        | OpenError::BackupExists(_)
        | OpenError::Backup(_)
        | OpenError::Migration(_)
        | OpenError::ForeignKeysOff
        | OpenError::WalOff(_)
        | OpenError::Database(_) => ErrorCode::StoreUnavailable,
    }
}

impl From<&EngineError> for IpcError {
    fn from(error: &EngineError) -> Self {
        if let EngineError::Import(ImportError::Invalid { place, problem }) = *error {
            return Self::archive_invalid(archive_path(place, problem));
        }
        Self::new(engine_code(error))
    }
}

impl From<&ArchiveError> for IpcError {
    fn from(error: &ArchiveError) -> Self {
        match error {
            ArchiveError::TooLarge => Self::new(ErrorCode::ArchiveTooLarge),
            ArchiveError::TooNew { .. } => Self::new(ErrorCode::ArchiveTooNew),
            ArchiveError::Malformed { .. } => Self::new(ErrorCode::ArchiveInvalid),
            ArchiveError::Invalid { path, .. } => Self::archive_invalid(path),
        }
    }
}

impl From<&OpenError> for IpcError {
    fn from(error: &OpenError) -> Self {
        Self::new(open_code(error))
    }
}

/**
 * Logs an engine error in full, then maps it for the UI. What the user did
 * wrong (a missing entity, a rule) is logged at `info`; a failing or
 * corrupt store at `error`. Domain errors carry IDs and modes but no set
 * values, and store errors name rows and fields, never values (S-5).
 */
pub(crate) fn report(command: &str, error: &EngineError) -> IpcError {
    let mapped = IpcError::from(error);
    match error {
        EngineError::Repo(_) | EngineError::Domain(DomainError::Verdict(_)) => {
            log::error!("{command}: {:?}: {error}", mapped.code);
        }
        EngineError::Domain(DomainError::Session(_) | DomainError::Activity(_))
        | EngineError::NotFound(_)
        | EngineError::Import(_) => {
            log::info!("{command}: {:?}: {error}", mapped.code);
        }
    }
    mapped
}
