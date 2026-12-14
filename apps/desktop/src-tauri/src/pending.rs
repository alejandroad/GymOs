/*!
 * The import the user is looking at (DD-16).
 *
 * The file is read once, for the preview. Its contents then wait here, in
 * Rust, until the user confirms. So what is imported is exactly what was
 * previewed, even if the file changes in between, and neither the contents
 * nor the path crosses IPC: the UI only gets a number.
 */

use std::sync::{Mutex, MutexGuard, PoisonError};

use gymos_engine::ImportArchive;

/** The previewed import, if any. Previewing another one replaces it. */
#[derive(Debug, Default)]
pub struct PendingImport {
    /** Locked only to replace or clone it, never while a command runs. */
    latest: Mutex<Latest>,
}

#[derive(Debug, Default)]
struct Latest {
    number: u32,
    import: Option<ImportArchive>,
}

impl PendingImport {
    /** Keeps `import` and returns the number that names it. */
    pub(crate) fn keep(&self, import: ImportArchive) -> u32 {
        let mut latest = self.lock();
        latest.number = latest.number.wrapping_add(1);
        latest.import = Some(import);
        latest.number
    }

    /**
     * The import called `number`, if it is still the latest one. It stays
     * here after it is applied, so that a retry can send it again, and
     * after the user cancels it, until another preview or the app's end.
     */
    pub(crate) fn get(&self, number: u32) -> Option<ImportArchive> {
        let latest = self.lock();
        if latest.number == number {
            latest.import.clone()
        } else {
            None
        }
    }

    /** Both fields are set together, so a poisoned lock still holds a valid pair. */
    fn lock(&self) -> MutexGuard<'_, Latest> {
        self.latest.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
