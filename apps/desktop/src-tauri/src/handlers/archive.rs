/*!
 * Saving everything to a file and adding a file's contents (DD-16).
 *
 * The dialog comes first in both, so nothing is read for a user who
 * cancels. A cancelled dialog is `None`, not an error.
 */

use std::path::Path;

use gymos_archive::{Archive, ArchiveError};
use gymos_domain::Timestamp;
use gymos_engine::{CommandOutcome, GymOs, ImportArchive, ImportPreview, Ports, Snapshot};

use super::{execute, expect_done, invalid};
use crate::dto::{self, ExportedDto, ImportPreviewDto, archive_count};
use crate::error::{self, ErrorCode, IpcError};
use crate::files::{self, ArchiveDialogs};
use crate::pending::PendingImport;

/**
 * Asks where to save, and writes everything logged to that file. `now` is
 * when the file says it was written, and the date in its suggested name.
 *
 * # Errors
 *
 * `FILE_FAILED` if the file can't be written; `ARCHIVE_TOO_LARGE` or
 * `DATA_INCONSISTENT` if the data doesn't fit the format; `DATA_CORRUPT` or
 * `STORAGE_FAILED` if the store fails.
 */
pub fn export_archive<P: Ports>(
    os: &GymOs<P>,
    dialogs: &impl ArchiveDialogs,
    now: Timestamp,
) -> Result<Option<ExportedDto>, IpcError> {
    const COMMAND: &str = "export_archive";
    let Some(path) = dialogs.save(&suggested_name(now)) else {
        return Ok(None);
    };
    let Snapshot {
        exercises,
        sessions,
        activities,
    } = os
        .export_snapshot()
        .map_err(|e| error::report(COMMAND, &e))?;
    let exported = ExportedDto {
        file: file_name(&path),
        exercises: archive_count(exercises.len()),
        sessions: archive_count(sessions.len()),
        activities: archive_count(activities.len()),
    };
    let bytes = gymos_archive::encode(&Archive {
        exported_at: now,
        exercises,
        sessions,
        activities,
    })
    .map_err(|e| {
        log::error!("{COMMAND}: {e}");
        IpcError::new(match e {
            ArchiveError::TooLarge => ErrorCode::ArchiveTooLarge,
            /* Encoding refuses only a stored value that the format can't hold. */
            ArchiveError::Invalid { .. }
            | ArchiveError::Malformed { .. }
            | ArchiveError::TooNew { .. } => ErrorCode::DataInconsistent,
        })
    })?;
    files::write_whole(&path, &bytes).map_err(|e| file_failed(COMMAND, &e))?;
    log::info!("{COMMAND}: wrote {} bytes", bytes.len());
    Ok(Some(exported))
}

/**
 * Asks for a file and says what importing it would do, without doing it.
 * The import is kept in `pending` for [`import_archive`].
 *
 * # Errors
 *
 * `FILE_FAILED` if the file can't be read; `ARCHIVE_INVALID`,
 * `ARCHIVE_TOO_NEW` or `ARCHIVE_TOO_LARGE` if it isn't an archive this
 * build can import; `DATA_CORRUPT` or `STORAGE_FAILED` if the store fails.
 */
pub fn preview_import<P: Ports>(
    os: &GymOs<P>,
    dialogs: &impl ArchiveDialogs,
    pending: &PendingImport,
) -> Result<Option<ImportPreviewDto>, IpcError> {
    const COMMAND: &str = "preview_import";
    let Some(path) = dialogs.open() else {
        return Ok(None);
    };
    let bytes =
        files::read_up_to(&path, gymos_archive::MAX_BYTES).map_err(|e| file_failed(COMMAND, &e))?;
    let Archive {
        exported_at,
        exercises,
        sessions,
        activities,
    } = gymos_archive::decode(&bytes).map_err(|e| {
        log::info!("{COMMAND}: {e}");
        IpcError::from(&e)
    })?;
    let snapshot = Snapshot {
        exercises,
        sessions,
        activities,
    };
    let expected = os
        .preview_import(&snapshot)
        .map_err(|e| error::report(COMMAND, &e))?;
    let ImportPreview {
        exercises,
        sessions,
        activities,
        conflict,
    } = expected.clone();
    Ok(Some(ImportPreviewDto {
        preview: pending.keep(ImportArchive { snapshot, expected }),
        file: file_name(&path),
        exported_at: exported_at.into(),
        exercises: exercises.into(),
        sessions: sessions.into(),
        activities: activities.into(),
        conflict: conflict.map(Into::into),
    }))
}

/**
 * Imports what [`preview_import`] called `preview`.
 *
 * # Errors
 *
 * `INVALID_INPUT` for a malformed command ID; `PREVIEW_OUTDATED` if another
 * file was previewed since, or if the import would now do something else;
 * `ARCHIVE_CONFLICT` if something in it differs from what is stored;
 * `STORAGE_FAILED` if the store fails. Nothing is written in any of them.
 */
pub fn import_archive<P: Ports>(
    os: &GymOs<P>,
    pending: &PendingImport,
    command_id: &str,
    preview: u32,
) -> Result<(), IpcError> {
    const COMMAND: &str = "import_archive";
    let id = dto::command_id(command_id).map_err(|e| invalid(COMMAND, &e))?;
    let Some(import) = pending.get(preview) else {
        log::info!("{COMMAND}: not the latest preview");
        return Err(IpcError::new(ErrorCode::PreviewOutdated));
    };
    expect_done(
        COMMAND,
        execute(os, COMMAND, id, import)?,
        CommandOutcome::ArchiveImported,
    )
}

/** `GymOs 2026-12-13.json`, by the date on the user's clock. */
fn suggested_name(now: Timestamp) -> String {
    let local = now
        .unix_millis()
        .saturating_add(i64::from(now.offset().minutes()) * 60_000);
    jiff::Timestamp::from_millisecond(local).map_or_else(
        |_| "GymOs.json".to_owned(),
        |date| date.strftime("GymOs %Y-%m-%d.json").to_string(),
    )
}

/** The last part of a path, for the UI: it never sees the folder. */
fn file_name(path: &Path) -> String {
    path.file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned())
}

fn file_failed(command: &str, error: &std::io::Error) -> IpcError {
    log::error!("{command}: the file failed: {error}");
    IpcError::new(ErrorCode::FileFailed)
}
