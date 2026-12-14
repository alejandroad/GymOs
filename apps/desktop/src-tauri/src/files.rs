/*!
 * The files the user picks (DD-16): the dialogs that choose them, and
 * reading and writing them whole.
 *
 * Only Rust opens a dialog or touches a file. The web view never sends or
 * receives a path, so a compromised one can't name a file (A-6). Errors
 * here are logged without the path, which is the user's.
 */

use std::fs::{self, File, OpenOptions, Permissions};
use std::io::{self, Read as _, Write as _};
use std::path::{Path, PathBuf};

use gymos_engine::IdGen as _;
use tauri::WebviewWindow;
use tauri_plugin_dialog::{DialogExt as _, FileDialogBuilder, FilePath};

use crate::adapters::UuidV7;

/** The extension of an archive. */
const EXTENSION: &str = "json";

/** Asks the user for an archive file. `None` means they cancelled. */
pub trait ArchiveDialogs {
    /** Asks where to save, suggesting a file name. */
    fn save(&self, suggested_name: &str) -> Option<PathBuf>;
    /** Asks for a file to open. */
    fn open(&self) -> Option<PathBuf>;
}

/**
 * The operating system's own dialogs, attached to the window. Each call
 * blocks until the user answers, so it must not run on the main thread.
 */
#[derive(Debug)]
pub(crate) struct NativeDialogs(pub(crate) WebviewWindow);

impl NativeDialogs {
    fn dialog(&self, title: &str) -> FileDialogBuilder<tauri::Wry> {
        self.0
            .dialog()
            .file()
            .set_parent(&self.0)
            .set_title(title)
            .add_filter("GymOs archive", &[EXTENSION])
    }
}

impl ArchiveDialogs for NativeDialogs {
    fn save(&self, suggested_name: &str) -> Option<PathBuf> {
        local(
            self.dialog("Save a copy of everything")
                .set_file_name(suggested_name)
                .blocking_save_file(),
        )
    }

    fn open(&self) -> Option<PathBuf> {
        local(self.dialog("Open a GymOs archive").blocking_pick_file())
    }
}

/** The path picked. On desktop it is always a local one, never a URL. */
fn local(picked: Option<FilePath>) -> Option<PathBuf> {
    picked.and_then(|path| {
        path.into_path()
            .inspect_err(|_| log::error!("the dialog returned something that isn't a local file"))
            .ok()
    })
}

/**
 * Writes `bytes` to `path`, replacing what is there only once all of it is
 * on disk: they go to a new file in the same folder, which is then renamed.
 * If anything fails, an existing file at `path` is left as it was.
 *
 * As if the file were written in place, a link is followed to the file it
 * names, that file's permissions are kept, and a read-only one is refused.
 *
 * # Errors
 *
 * Whatever the file system returns.
 */
pub fn write_whole(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let (path, permissions) = match fs::canonicalize(path) {
        Ok(real) => {
            let permissions = fs::metadata(&real)?.permissions();
            if permissions.readonly() {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            (real, Some(permissions))
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => (path.to_owned(), None),
        Err(e) => return Err(e),
    };
    let temporary = path.with_file_name(format!(".gymos-{}.tmp", UuidV7.next_id()));
    let written =
        write_new(&temporary, permissions, bytes).and_then(|()| fs::rename(&temporary, &path));
    if written.is_err() {
        /* The first error is the one to report. */
        let _best_effort = fs::remove_file(&temporary);
    }
    written
}

fn write_new(path: &Path, permissions: Option<Permissions>, bytes: &[u8]) -> io::Result<()> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    /* Before the first byte, so a private file's contents are never public.
     * Skipped if equal, for drives that have no permissions to change. */
    if let Some(permissions) = permissions
        && file.metadata()?.permissions() != permissions
    {
        file.set_permissions(permissions)?;
    }
    file.write_all(bytes)?;
    match file.sync_all() {
        Err(e) if sync_is_unsupported(&e) => {
            log::warn!("the drive can't confirm that the file is on disk: {e}");
            Ok(())
        }
        synced => synced,
    }
}

/**
 * Whether the drive has no way to sync, rather than having failed to. On
 * macOS `sync_all` is `F_FULLFSYNC` alone, which some network drives don't
 * have: every export to them would fail, though the file was written.
 */
fn sync_is_unsupported(error: &io::Error) -> bool {
    /* "Inappropriate ioctl for device", which has no `ErrorKind`. It is 25
     * on both macOS and Linux, and something else on Windows. */
    const ENOTTY: i32 = 25;
    matches!(
        error.kind(),
        io::ErrorKind::Unsupported | io::ErrorKind::InvalidInput
    ) || (cfg!(unix) && error.raw_os_error() == Some(ENOTTY))
}

/**
 * Reads the file at `path`, but never more than one byte over `limit`, so
 * a huge file costs no more memory than the largest valid one. The extra
 * byte is how the caller can tell that it is too large.
 *
 * # Errors
 *
 * Whatever the file system returns.
 */
pub fn read_up_to(path: &Path, limit: usize) -> io::Result<Vec<u8>> {
    let limit = u64::try_from(limit).unwrap_or(u64::MAX).saturating_add(1);
    let mut bytes = Vec::new();
    File::open(path)?.take(limit).read_to_end(&mut bytes)?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(dir: &Path) -> Vec<String> {
        fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect()
    }

    #[test]
    fn a_file_is_replaced_whole_and_nothing_else_is_left() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("copy.json");
        write_whole(&path, b"a longer first version").unwrap();
        write_whole(&path, b"second").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"second");
        assert_eq!(names(dir.path()), ["copy.json"]);
    }

    /**
     * The old file is swapped for a complete new one, never written over:
     * its contents are intact under a second name.
     */
    #[test]
    fn the_old_file_is_never_written_to() {
        let dir = tempfile::tempdir().unwrap();
        let (path, old) = (dir.path().join("copy.json"), dir.path().join("old"));
        fs::write(&path, b"first").unwrap();
        fs::hard_link(&path, &old).unwrap();
        write_whole(&path, b"second").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"second");
        assert_eq!(fs::read(&old).unwrap(), b"first");
    }

    #[cfg(unix)]
    #[test]
    fn a_private_file_stays_private_and_a_link_is_followed() {
        use std::os::unix::fs::{PermissionsExt as _, symlink};

        let dir = tempfile::tempdir().unwrap();
        let (real, link) = (dir.path().join("real.json"), dir.path().join("link.json"));
        fs::write(&real, b"first").unwrap();
        fs::set_permissions(&real, Permissions::from_mode(0o600)).unwrap();
        symlink(&real, &link).unwrap();
        write_whole(&link, b"second").unwrap();
        assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
        assert_eq!(fs::read(&real).unwrap(), b"second");
        let mode = fs::metadata(&real).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[test]
    fn a_read_only_file_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("copy.json");
        fs::write(&path, b"first").unwrap();
        let writable = fs::metadata(&path).unwrap().permissions();
        let mut read_only = writable.clone();
        read_only.set_readonly(true);
        fs::set_permissions(&path, read_only).unwrap();
        let error = write_whole(&path, b"second").unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
        assert_eq!(fs::read(&path).unwrap(), b"first");
        assert_eq!(names(dir.path()), ["copy.json"]);
        /* Windows can't delete a read-only file with the folder. */
        fs::set_permissions(&path, writable).unwrap();
    }

    #[test]
    fn only_a_drive_that_cannot_sync_is_excused() {
        for kind in [io::ErrorKind::Unsupported, io::ErrorKind::InvalidInput] {
            assert!(sync_is_unsupported(&kind.into()));
        }
        for kind in [
            io::ErrorKind::StorageFull,
            io::ErrorKind::PermissionDenied,
            io::ErrorKind::Other,
        ] {
            assert!(!sync_is_unsupported(&kind.into()));
        }
        assert_eq!(
            sync_is_unsupported(&io::Error::from_raw_os_error(25)),
            cfg!(unix)
        );
        assert!(!sync_is_unsupported(&io::Error::from_raw_os_error(5)));
    }

    #[test]
    fn a_failed_write_leaves_no_temporary_file() {
        let dir = tempfile::tempdir().unwrap();
        /* A folder can't be replaced by a file, so the rename fails. */
        let path = dir.path().join("folder");
        fs::create_dir(&path).unwrap();
        fs::write(path.join("inside"), b"kept").unwrap();
        write_whole(&path, b"bytes").unwrap_err();
        assert_eq!(names(dir.path()), ["folder"]);
        assert_eq!(fs::read(path.join("inside")).unwrap(), b"kept");

        write_whole(&dir.path().join("missing/copy.json"), b"bytes").unwrap_err();
    }

    #[test]
    fn reading_stops_one_byte_over_the_limit() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("file");
        for (size, read) in [(3, 3), (4, 4), (5, 5), (500, 5)] {
            fs::write(&path, vec![b'x'; size]).unwrap();
            assert_eq!(read_up_to(&path, 4).unwrap().len(), read);
        }
    }
}
