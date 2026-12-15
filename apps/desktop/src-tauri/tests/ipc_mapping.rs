/*!
 * Every engine, domain, store and startup error maps to its T-7 code, and
 * no message carries internal detail.
 *
 * `expected` below is the oracle, written from the T-7 table. Like the
 * mapping itself, it matches exhaustively with no `_` arm, so a new error
 * variant fails to compile here until it has a code, and the variant list
 * must then grow too (the count assertion catches a missing one).
 */

#![expect(
    clippy::unwrap_used,
    reason = "test helpers: an unexpected error is a failed test"
)]

use std::path::PathBuf;

use gymos_desktop::error::{ErrorCode, IpcError, engine_code, open_code};
use gymos_domain::progression::VerdictError;
use gymos_domain::{
    ActivityError, ActivityId, ActivityKind, ExerciseId, Name, SessionError, SessionExerciseId,
    SessionId, SetId, TrackingMode, Uuid,
};
use gymos_engine::{
    DomainError, EngineError, ImportError, ImportItem, Missing, RepoError, SnapshotPlace,
    SnapshotProblem,
};
use gymos_store::OpenError;

/** Detail that must never reach the UI: SQL, paths, IDs. */
const SECRET: &str = "SECRET-DETAIL near \"SELECT\" in /Users/someone/gymos.db";

fn id() -> Uuid {
    Uuid::from_u128(0x0123_4567_89ab_cdef_0123_4567_89ab_cdef)
}

/** One of every engine error variant. */
fn every_engine_error() -> Vec<EngineError> {
    let session = SessionId::from_uuid(id());
    let entry = SessionExerciseId::from_uuid(id());
    let exercise = ExerciseId::from_uuid(id());
    let set = SetId::from_uuid(id());
    vec![
        SessionError::EndsBeforeStart.into(),
        SessionError::NotFinished.into(),
        SessionError::DuplicateEntry(entry).into(),
        SessionError::ModeMismatch {
            expected: TrackingMode::WeightReps,
            found: TrackingMode::Duration,
        }
        .into(),
        VerdictError::UnsupportedMode(TrackingMode::Duration).into(),
        VerdictError::ExerciseMismatch {
            baseline: exercise,
            current: exercise,
        }
        .into(),
        VerdictError::ModeMismatch {
            baseline: TrackingMode::WeightReps,
            current: TrackingMode::RepsOnly,
        }
        .into(),
        RepoError::Backend(SECRET.to_owned()).into(),
        RepoError::Corrupt(SECRET.to_owned()).into(),
        EngineError::NotFound(Missing::Exercise(exercise)),
        EngineError::NotFound(Missing::Session(session)),
        EngineError::NotFound(Missing::Entry { session, entry }),
        EngineError::NotFound(Missing::Set { entry, set }),
        EngineError::NotFound(Missing::Activity(ActivityId::from_uuid(id()))),
        ActivityError::MovingExceedsElapsed.into(),
        ActivityError::MaxHeartRateBelowAverage.into(),
        ActivityError::DistanceNotTracked(ActivityKind::Yoga).into(),
        ActivityError::SessionLinkNotAllowed(ActivityKind::Run).into(),
        ImportError::Conflict(ImportItem::Exercise {
            id: exercise,
            name: Name::new("SECRET").unwrap(),
        })
        .into(),
        ImportError::PreviewChanged.into(),
    ]
}

/** The T-7 table, written independently of the mapping under test. */
const fn expected(error: &EngineError) -> ErrorCode {
    match error {
        EngineError::Domain(DomainError::Session(SessionError::EndsBeforeStart)) => {
            ErrorCode::EndsBeforeStart
        }
        EngineError::Domain(DomainError::Session(SessionError::NotFinished)) => {
            ErrorCode::SessionNotFinished
        }
        EngineError::Domain(DomainError::Session(SessionError::ModeMismatch { .. })) => {
            ErrorCode::ModeMismatch
        }
        EngineError::Domain(DomainError::Session(SessionError::DuplicateEntry(_))) => {
            ErrorCode::DuplicateEntry
        }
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
        EngineError::Domain(DomainError::Activity(ActivityError::MovingExceedsElapsed)) => {
            ErrorCode::MovingExceedsElapsed
        }
        EngineError::Domain(DomainError::Activity(ActivityError::MaxHeartRateBelowAverage)) => {
            ErrorCode::MaxHeartRateBelowAverage
        }
        EngineError::Domain(DomainError::Activity(
            ActivityError::DistanceNotTracked(_) | ActivityError::SessionLinkNotAllowed(_),
        )) => ErrorCode::DetailNotAllowed,
        EngineError::Import(ImportError::Invalid { .. }) => ErrorCode::ArchiveInvalid,
        EngineError::Import(ImportError::Conflict(_)) => ErrorCode::ArchiveConflict,
        EngineError::Import(ImportError::PreviewChanged) => ErrorCode::PreviewOutdated,
    }
}

/** One of every open error variant. */
fn every_open_error() -> Vec<OpenError> {
    vec![
        OpenError::NewerSchema {
            found: 99,
            supported: 1,
        },
        OpenError::UnknownSchema(-1),
        OpenError::InvalidBackupLabel,
        OpenError::NonUtf8Path(PathBuf::from(SECRET)),
        OpenError::BackupExists(PathBuf::from(SECRET)),
        OpenError::Backup(SECRET.to_owned()),
        OpenError::Migration(SECRET.to_owned()),
        OpenError::ForeignKeysOff,
        OpenError::WalOff(SECRET.to_owned()),
        OpenError::Database(SECRET.to_owned()),
    ]
}

const fn expected_open(error: &OpenError) -> ErrorCode {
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

/** The UI sees only the code, the generic message and no field. */
fn assert_leaks_nothing(error: &IpcError, source: &dyn std::fmt::Display) {
    let json = serde_json::to_string(error).unwrap();
    for detail in [SECRET, "SECRET", "SELECT", "/Users", &id().to_string()] {
        assert!(!json.contains(detail), "{source} leaked {detail:?}: {json}");
    }
    assert_eq!(error.message, error.code.message());
    assert_eq!(error.field, None);
}

#[test]
fn every_engine_error_maps_to_its_code() {
    let errors = every_engine_error();
    assert_eq!(
        errors.len(),
        20,
        "one per variant, nested variants included; an invalid archive has its own test"
    );
    for error in &errors {
        assert_eq!(engine_code(error), expected(error), "{error:?}");
        let ipc = IpcError::from(error);
        assert_eq!(ipc.code, expected(error));
        assert_leaks_nothing(&ipc, error);
    }
}

/** An invalid archive is the one engine error with a field: where in the file. */
#[test]
fn an_invalid_archive_says_where_in_the_file() {
    let entry = SnapshotPlace::Entry {
        session: 3,
        entry: 0,
    };
    let set = SnapshotPlace::Set {
        session: 3,
        entry: 0,
        set: 2,
    };
    for (place, problem, path) in [
        (
            SnapshotPlace::Exercise(1),
            SnapshotProblem::DuplicateId,
            "exercises[1].id",
        ),
        (
            SnapshotPlace::Session(4),
            SnapshotProblem::DuplicateId,
            "sessions[4].id",
        ),
        (
            entry,
            SnapshotProblem::MissingExercise,
            "sessions[3].entries[0].exercise",
        ),
        (
            entry,
            SnapshotProblem::ModeMismatch,
            "sessions[3].entries[0].mode",
        ),
        (
            set,
            SnapshotProblem::DuplicateId,
            "sessions[3].entries[0].sets[2].id",
        ),
        (
            SnapshotPlace::Activity(5),
            SnapshotProblem::MissingSession,
            "activities[5].linkedSession",
        ),
    ] {
        let error = EngineError::from(ImportError::Invalid { place, problem });
        let ipc = IpcError::from(&error);
        assert_eq!(ipc.code, expected(&error));
        assert_eq!(ipc.message, ipc.code.message());
        assert_eq!(ipc.field.as_deref(), Some(path));
    }
}

#[test]
fn every_open_error_maps_to_its_code() {
    let errors = every_open_error();
    assert_eq!(errors.len(), 10, "one per variant");
    for error in &errors {
        assert_eq!(open_code(error), expected_open(error), "{error:?}");
        let ipc = IpcError::from(error);
        assert_eq!(ipc.code, expected_open(error));
        assert_leaks_nothing(&ipc, error);
    }
}

#[test]
fn the_code_list_is_stable_on_the_wire() {
    let wire: Vec<String> = ErrorCode::ALL
        .iter()
        .map(|code| {
            serde_json::to_value(code)
                .unwrap()
                .as_str()
                .unwrap()
                .to_owned()
        })
        .collect();
    assert_eq!(
        wire,
        [
            "INVALID_INPUT",
            "EXERCISE_NOT_FOUND",
            "SESSION_NOT_FOUND",
            "ENTRY_NOT_FOUND",
            "SET_NOT_FOUND",
            "ENDS_BEFORE_START",
            "SESSION_NOT_FINISHED",
            "MODE_MISMATCH",
            "DUPLICATE_ENTRY",
            "ACTIVITY_NOT_FOUND",
            "MOVING_EXCEEDS_ELAPSED",
            "MAX_HEART_RATE_BELOW_AVERAGE",
            "DETAIL_NOT_ALLOWED",
            "ARCHIVE_INVALID",
            "ARCHIVE_TOO_NEW",
            "ARCHIVE_TOO_LARGE",
            "ARCHIVE_CONFLICT",
            "PREVIEW_OUTDATED",
            "FILE_FAILED",
            "DATA_INCONSISTENT",
            "DATA_CORRUPT",
            "STORAGE_FAILED",
            "SCHEMA_TOO_NEW",
            "STORE_UNAVAILABLE",
            "INTERNAL",
        ]
    );
    let mut messages: Vec<&str> = ErrorCode::ALL.iter().map(|c| c.message()).collect();
    assert!(messages.iter().all(|m| !m.is_empty() && m.ends_with('.')));
    messages.sort_unstable();
    messages.dedup();
    assert_eq!(
        messages.len(),
        ErrorCode::ALL.len(),
        "every message is distinct"
    );
}

#[test]
fn invalid_input_carries_only_the_field() {
    let error = IpcError::invalid_input("set.metrics.reps");
    assert_eq!(
        serde_json::to_value(&error).unwrap(),
        serde_json::json!({
            "code": "INVALID_INPUT",
            "message": ErrorCode::InvalidInput.message(),
            "field": "set.metrics.reps",
        })
    );
}
