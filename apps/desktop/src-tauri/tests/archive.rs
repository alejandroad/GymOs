/*!
 * Export and import through the handlers (DD-16), over real SQLite and real
 * files. The dialogs are the only fake: they answer with a path at once.
 */

#![expect(
    clippy::unwrap_used,
    reason = "test helpers: an unexpected success or error is a failed test"
)]

#[path = "support/gym.rs"]
mod support;

use std::cell::RefCell;
use std::fs;
use std::path::PathBuf;

use gymos_desktop::dto::{
    ImportCountsDto, ImportItemDto, ImportPreviewDto, RunValuesDto, TimestampDto,
};
use gymos_desktop::error::{ErrorCode, IpcError};
use gymos_desktop::files::ArchiveDialogs;
use gymos_desktop::handlers;
use gymos_desktop::pending::PendingImport;
use gymos_domain::{
    ActivityDetails, ActivityKind, ElapsedTime, Source, Timestamp, UtcOffset, Uuid,
};
use gymos_engine::{Command, CommandId, LogActivity};
use support::{Os, bench, cid, kg, log_session, os, working};
use tempfile::TempDir;

/* ---- helpers ------------------------------------------------------------ */

/** The user's answer to any dialog, and the names they were offered. */
#[derive(Default)]
struct Picks {
    path: Option<PathBuf>,
    offered: RefCell<Vec<String>>,
}

impl ArchiveDialogs for Picks {
    fn save(&self, suggested_name: &str) -> Option<PathBuf> {
        self.offered.borrow_mut().push(suggested_name.to_owned());
        self.path.clone()
    }

    fn open(&self) -> Option<PathBuf> {
        self.path.clone()
    }
}

fn picks(path: PathBuf) -> Picks {
    Picks {
        path: Some(path),
        ..Picks::default()
    }
}

/** 2026-12-13 23:30 in Chicago, already the 14th in UTC. */
fn late_on_the_13th() -> Timestamp {
    Timestamp::new(1_797_226_200_000, UtcOffset::from_minutes(-360).unwrap())
}

/** A folder for the test's files. Deleted when dropped. */
struct Folder(TempDir);

impl Folder {
    fn new() -> Self {
        Self(tempfile::tempdir().unwrap())
    }

    fn file(&self, name: &str) -> PathBuf {
        self.0.path().join(name)
    }

    /** `os` exported to a file called `name`. */
    fn export(&self, os: &Os, name: &str) -> PathBuf {
        let path = self.file(name);
        let exported =
            handlers::export_archive(os, &picks(path.clone()), late_on_the_13th()).unwrap();
        assert_eq!(exported.unwrap().file, name);
        path
    }

    /** A file with this text. */
    fn write(&self, text: &str) -> PathBuf {
        let path = self.file("edited.json");
        fs::write(&path, text).unwrap();
        path
    }
}

/** A bench press, two sessions of it and a run. */
fn history() -> Os {
    let os = os();
    let exercise = bench(&os, 1);
    for first_command in [10, 20] {
        log_session(&os, first_command, &exercise, &[working(kg(100), 8)]);
    }
    log_run(&os, 30);
    os
}

fn log_run(os: &Os, command: u128) -> String {
    let run = RunValuesDto {
        seconds: 1_500,
        distance: None,
        environment: None,
        effort: None,
        title: None,
        moving_seconds: None,
        elevation_metres: None,
        average_heart_rate: None,
        max_heart_rate: None,
        energy_kcal: None,
        note: None,
    };
    handlers::log_run(os, &cid(command), None, run).unwrap()
}

fn preview(os: &Os, pending: &PendingImport, path: PathBuf) -> Result<ImportPreviewDto, IpcError> {
    handlers::preview_import(os, &picks(path), pending).map(Option::unwrap)
}

const fn counts(new: u32, identical: u32, deleted: u32) -> ImportCountsDto {
    ImportCountsDto {
        new,
        identical,
        deleted,
    }
}

fn sessions(os: &Os) -> usize {
    handlers::list_sessions(os, None, 100)
        .unwrap()
        .sessions
        .len()
}

fn code<T: std::fmt::Debug>(result: Result<T, IpcError>) -> ErrorCode {
    result.unwrap_err().code
}

/* ---- export ------------------------------------------------------------- */

#[test]
fn an_export_says_what_it_saved_but_not_where() {
    let folder = Folder::new();
    let os = history();
    let dialogs = picks(folder.file("my copy.json"));
    let exported = handlers::export_archive(&os, &dialogs, late_on_the_13th())
        .unwrap()
        .unwrap();
    assert_eq!(
        serde_json::to_value(&exported).unwrap(),
        serde_json::json!({ "file": "my copy.json", "exercises": 1, "sessions": 2, "activities": 1 })
    );
    assert_eq!(
        dialogs.offered.take(),
        ["GymOs 2026-12-13.json"],
        "the date on the user's clock"
    );
    let text = fs::read_to_string(folder.file("my copy.json")).unwrap();
    assert!(text.contains(r#""exportedAt": "2026-12-13T23:30:00.000-06:00""#));
}

#[test]
fn a_cancelled_dialog_is_not_an_error() {
    let os = history();
    let nothing = Picks::default();
    assert_eq!(
        handlers::export_archive(&os, &nothing, late_on_the_13th()),
        Ok(None)
    );
    let pending = PendingImport::default();
    assert_eq!(handlers::preview_import(&os, &nothing, &pending), Ok(None));
}

#[test]
fn a_file_that_cannot_be_used_is_file_failed() {
    let folder = Folder::new();
    let os = history();
    let missing = folder.file("no such folder/copy.json");
    assert_eq!(
        code(handlers::export_archive(
            &os,
            &picks(missing.clone()),
            late_on_the_13th()
        )),
        ErrorCode::FileFailed
    );
    let pending = PendingImport::default();
    assert_eq!(code(preview(&os, &pending, missing)), ErrorCode::FileFailed);
}

/* ---- import ------------------------------------------------------------- */

#[test]
fn a_copy_opens_on_another_computer_and_only_once() {
    let folder = Folder::new();
    let path = folder.export(&history(), "copy.json");
    let (here, pending) = (os(), PendingImport::default());

    let shown = preview(&here, &pending, path.clone()).unwrap();
    assert_eq!(
        shown,
        ImportPreviewDto {
            preview: shown.preview,
            file: "copy.json".to_owned(),
            exported_at: late_on_the_13th().into(),
            exercises: counts(1, 0, 0),
            sessions: counts(2, 0, 0),
            activities: counts(1, 0, 0),
            conflict: None,
        }
    );
    assert_eq!(sessions(&here), 0, "a preview writes nothing");

    let import = || handlers::import_archive(&here, &pending, &cid(99), shown.preview);
    assert_eq!(import(), Ok(()));
    assert_eq!(import(), Ok(()), "a retry with the same command ID replays");
    assert_eq!(sessions(&here), 2);
    assert_eq!(
        fs::read(folder.export(&here, "again.json")).unwrap(),
        fs::read(&path).unwrap()
    );

    let again = preview(&here, &pending, path).unwrap();
    assert_eq!(
        (again.exercises, again.sessions, again.activities),
        (counts(0, 1, 0), counts(0, 2, 0), counts(0, 1, 0))
    );
}

/** What is imported is what was shown, whatever happens to the file. */
#[test]
fn the_file_is_not_read_again() {
    let folder = Folder::new();
    let path = folder.export(&history(), "copy.json");
    let (here, pending) = (os(), PendingImport::default());
    let shown = preview(&here, &pending, path.clone()).unwrap();
    fs::remove_file(path).unwrap();
    handlers::import_archive(&here, &pending, &cid(99), shown.preview).unwrap();
    assert_eq!(sessions(&here), 2);
}

#[test]
fn only_the_latest_preview_can_be_imported() {
    let folder = Folder::new();
    let path = folder.export(&history(), "copy.json");
    let (here, pending) = (os(), PendingImport::default());
    let import = |number| code(handlers::import_archive(&here, &pending, &cid(99), number));
    assert_eq!(import(0), ErrorCode::PreviewOutdated, "nothing previewed");
    let first = preview(&here, &pending, path.clone()).unwrap().preview;
    let second = preview(&here, &pending, path).unwrap().preview;
    assert_ne!(first, second);
    assert_eq!(import(first), ErrorCode::PreviewOutdated);
    assert_eq!(sessions(&here), 0);
    assert_eq!(
        handlers::import_archive(&here, &pending, &cid(99), second),
        Ok(())
    );
}

#[test]
fn a_preview_older_than_the_data_cannot_be_imported() {
    let folder = Folder::new();
    let here = history();
    let path = folder.export(&here, "copy.json");
    let session = handlers::list_sessions(&here, None, 1).unwrap().sessions;
    let pending = PendingImport::default();
    let shown = preview(&here, &pending, path.clone()).unwrap();
    handlers::delete_session(&here, &cid(50), &session.first().unwrap().id).unwrap();
    assert_eq!(
        code(handlers::import_archive(
            &here,
            &pending,
            &cid(51),
            shown.preview
        )),
        ErrorCode::PreviewOutdated
    );
    let shown = preview(&here, &pending, path).unwrap();
    assert_eq!(shown.sessions, counts(0, 1, 1));
    handlers::import_archive(&here, &pending, &cid(52), shown.preview).unwrap();
    assert_eq!(sessions(&here), 1, "what was deleted stays deleted");
}

#[test]
fn a_conflict_names_the_item_and_imports_nothing() {
    let folder = Folder::new();
    let path = folder.export(&history(), "copy.json");
    let text = fs::read_to_string(&path).unwrap();
    let here = os();
    let pending = PendingImport::default();
    let shown = preview(&here, &pending, path).unwrap();
    handlers::import_archive(&here, &pending, &cid(98), shown.preview).unwrap();

    for (from, to, kind) in [
        ("Bench Press", "Other name", "exercise"),
        (r#""reps": 8"#, r#""reps": 9"#, "session"),
        (
            r#""elapsedSeconds": 1500"#,
            r#""elapsedSeconds": 1501"#,
            "run",
        ),
    ] {
        let edited = text.replacen(from, to, 1);
        assert_ne!(edited, text);
        let shown = preview(&here, &pending, folder.write(&edited)).unwrap();
        let found = match shown.conflict.unwrap() {
            ImportItemDto::Exercise { name } => {
                assert_eq!(name, "Other name");
                "exercise"
            }
            ImportItemDto::Session { .. } => "session",
            ImportItemDto::Run { .. } => "run",
            ImportItemDto::Activity { .. } => "activity",
        };
        assert_eq!(found, kind);
        assert_eq!(
            code(handlers::import_archive(
                &here,
                &pending,
                &cid(99),
                shown.preview
            )),
            ErrorCode::ArchiveConflict
        );
    }
}

/* ---- files that aren't what they should be ------------------------------ */

#[test]
fn a_bad_file_is_refused_with_its_own_code() {
    let folder = Folder::new();
    let path = folder.export(&history(), "copy.json");
    let text = fs::read_to_string(path).unwrap();
    let half = text.get(..text.len() / 2).unwrap();
    let edit = |from: &str, to: &str| {
        assert!(text.contains(from), "{from}");
        text.replacen(from, to, 1)
    };
    let exercise = text
        .lines()
        .find(|line| line.trim_start().starts_with(r#""id""#))
        .unwrap();
    let other = exercise.replace("0000", "1111");
    let (here, pending) = (os(), PendingImport::default());
    for (name, file, expected, field) in [
        (
            "truncated",
            half.to_owned(),
            ErrorCode::ArchiveInvalid,
            None,
        ),
        (
            "not an archive",
            "hello".to_owned(),
            ErrorCode::ArchiveInvalid,
            None,
        ),
        (
            "another format",
            edit("gymos-archive", "other"),
            ErrorCode::ArchiveInvalid,
            Some("format"),
        ),
        (
            "version 2",
            edit(r#""version": 1"#, r#""version": 2, "more": []"#),
            ErrorCode::ArchiveTooNew,
            None,
        ),
        (
            "an unknown field",
            edit(r#""deload""#, r#""mood": "SECRET", "deload""#),
            ErrorCode::ArchiveInvalid,
            None,
        ),
        (
            "too many reps",
            edit(r#""reps": 8"#, r#""reps": 8000"#),
            ErrorCode::ArchiveInvalid,
            Some("sessions[0].entries[0].sets[0].reps"),
        ),
        (
            "a missing exercise",
            edit(exercise, &other),
            ErrorCode::ArchiveInvalid,
            Some("sessions[0].entries[0].exercise"),
        ),
    ] {
        let error = preview(&here, &pending, folder.write(&file)).unwrap_err();
        assert_eq!(error.code, expected, "{name}");
        assert_eq!(error.field.as_deref(), field, "{name}");
        assert!(!format!("{error:?}").contains("SECRET"), "{name}");
    }
    assert_eq!(sessions(&here), 0);
}

#[test]
fn a_file_over_the_limit_is_refused() {
    let folder = Folder::new();
    let path = folder.file("huge.json");
    let file = fs::File::create(&path).unwrap();
    file.set_len(u64::try_from(gymos_archive::MAX_BYTES).unwrap() + 1)
        .unwrap();
    let pending = PendingImport::default();
    assert_eq!(
        code(preview(&os(), &pending, path)),
        ErrorCode::ArchiveTooLarge
    );
}

/** The wire names the UI reads. */
#[test]
fn a_preview_reads_the_same_in_typescript() {
    let preview = ImportPreviewDto {
        preview: 3,
        file: "copy.json".to_owned(),
        exported_at: TimestampDto {
            utc_ms: 1,
            offset_min: 0,
        },
        exercises: counts(1, 2, 3),
        sessions: counts(0, 0, 0),
        activities: counts(0, 0, 0),
        conflict: Some(ImportItemDto::Run {
            started_at: TimestampDto {
                utc_ms: 2,
                offset_min: 60,
            },
            title: None,
        }),
    };
    let none = serde_json::json!({ "new": 0, "identical": 0, "deleted": 0 });
    assert_eq!(
        serde_json::to_value(preview).unwrap(),
        serde_json::json!({
            "preview": 3,
            "file": "copy.json",
            "exportedAt": { "utcMs": 1, "offsetMin": 0 },
            "exercises": { "new": 1, "identical": 2, "deleted": 3 },
            "sessions": none,
            "activities": none,
            "conflict": {
                "kind": "run",
                "startedAt": { "utcMs": 2, "offsetMin": 60 },
                "title": null
            },
        })
    );
}

/**
 * A date stored before the shell refused such years (DD-16). Nothing is
 * written, and the user is told that it is the data's fault.
 */
#[test]
fn a_stored_date_the_format_cannot_hold_stops_the_export() {
    let os = os();
    let id = CommandId::from_uuid(Uuid::from_u128(1));
    let log = LogActivity {
        started_at: Some(Timestamp::new(576_131_097_600_000, UtcOffset::UTC)),
        kind: ActivityKind::Run,
        elapsed: ElapsedTime::new(1_500).unwrap(),
        details: ActivityDetails::default(),
        source: Source::Manual,
    };
    os.execute(Command::new(id, log)).unwrap();
    let folder = Folder::new();
    let path = folder.file("copy.json");
    let error =
        handlers::export_archive(&os, &picks(path.clone()), late_on_the_13th()).unwrap_err();
    assert_eq!(error.code, ErrorCode::DataInconsistent);
    assert!(!path.exists());
}
