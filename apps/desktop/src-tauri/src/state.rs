/*!
 * The shell's state: the concrete ports, the engine, and what startup
 * found (T-4, T-8).
 *
 * Startup opens the database once. If that fails, the app still starts,
 * in an "unavailable" state: every command returns the stored error, and
 * `startup_status` gives the UI what it needs for a readable screen
 * (DD-04: a newer or unknown schema is refused with a readable error and
 * left untouched).
 */

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use gymos_domain::Timestamp;
use gymos_engine::{Clock, GymOs, Ports};
use gymos_store::{OpenError, SqliteStore, StoreConfig};
use serde::Serialize;
use specta::Type;

use crate::adapters::{SystemClock, UuidV7};
use crate::error::{ErrorCode, IpcError};

/** The desktop's ports: SQLite, the system clock and UUID v7 (DD-03). */
#[derive(Debug)]
pub struct Desktop;

impl Ports for Desktop {
    type Store = SqliteStore;
    type Clock = SystemClock;
    type Ids = UuidV7;
}

/** The engine as the desktop runs it. */
pub type App = GymOs<Desktop>;

/** The database's file name inside the app-data directory (T-4). */
pub const DATABASE_FILE: &str = "gymos.db";

/** Whether the engine is available, decided once at startup (T-8). */
#[derive(Debug, Clone)]
pub enum Backend {
    /**
     * The database is open. Commands clone the `Arc` into their blocking
     * task; locking lives inside the store, never around the engine.
     */
    Ready(Arc<App>),
    /** The database couldn't be opened; every command returns this error. */
    Unavailable(IpcError),
}

/** Startup's outcome, as the UI reads it from `startup_status`. */
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum StartupStatusDto {
    /** The database is open and every command works. */
    Ready {
        /** The database file. */
        database: String,
    },
    /** The database couldn't be opened; nothing was changed. */
    Unavailable {
        /** Why, as for any command. */
        error: IpcError,
        /** The database file, if its location could be resolved. */
        database: Option<String>,
        /** The folder that holds the database and its backups. */
        backups: Option<String>,
        /** For `SCHEMA_TOO_NEW`: the file's schema and the newest this build knows. */
        schema: Option<SchemaVersionsDto>,
    },
}

/** A schema this build is too old for. */
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SchemaVersionsDto {
    /** The schema version stored in the database. */
    pub found: i32,
    /** The newest schema version this build supports. */
    pub supported: i32,
}

/** The managed state: the backend and the status shown for it. */
#[derive(Debug)]
pub struct Startup {
    /** Locked only to clone or replace it, never while a command runs. */
    backend: Mutex<Backend>,
    status: StartupStatusDto,
}

impl Startup {
    /**
     * The engine, for one command.
     *
     * # Errors
     *
     * The startup error, if the database couldn't be opened.
     */
    pub fn app(&self) -> Result<Arc<App>, IpcError> {
        match &*self.lock() {
            Backend::Ready(app) => Ok(Arc::clone(app)),
            Backend::Unavailable(error) => Err(error.clone()),
        }
    }

    /** The backend startup produced. */
    pub fn backend(&self) -> Backend {
        self.lock().clone()
    }

    /**
     * Closes the database when the app exits: the process ends without
     * dropping managed state, and only a closed connection makes SQLite
     * fold its `-wal` file back into `gymos.db`. Without this, a copy of
     * `gymos.db` alone would miss the latest workouts.
     *
     * A command still running keeps the database open until it finishes;
     * its data is safe in the `-wal` file either way.
     */
    pub fn close(&self) {
        *self.lock() = Backend::Unavailable(IpcError::new(ErrorCode::StoreUnavailable));
    }

    /** The backend is replaced whole, so a poisoned lock still holds a valid one. */
    fn lock(&self) -> MutexGuard<'_, Backend> {
        self.backend.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /** What the UI shows about startup. */
    pub fn status(&self) -> StartupStatusDto {
        self.status.clone()
    }

    /**
     * The state when the app-data directory itself couldn't be resolved,
     * so there is no database path to show.
     */
    pub fn without_data_directory() -> Self {
        let error = IpcError::new(ErrorCode::StoreUnavailable);
        Self {
            backend: Mutex::new(Backend::Unavailable(error.clone())),
            status: StartupStatusDto::Unavailable {
                error,
                database: None,
                backups: None,
                schema: None,
            },
        }
    }
}

/**
 * The label for a backup taken before a migration: the UTC time as
 * `YYYY-MM-DDTHH-MM-SSZ` (T-4), which `StoreConfig` accepts as part of a
 * file name.
 */
pub fn backup_label(now: Timestamp) -> String {
    jiff::Timestamp::from_millisecond(now.unix_millis()).map_or_else(
        |_| "unknown-time".to_owned(),
        |t| t.strftime("%Y-%m-%dT%H-%M-%SZ").to_string(),
    )
}

/**
 * Opens (creating if needed) `<data_dir>/gymos.db` and builds the engine
 * over it. Never fails: a failure becomes the unavailable state, logged in
 * full.
 */
pub fn open(data_dir: &Path) -> Startup {
    let database = database_path(data_dir);
    let shown = |path: &Path| Some(path.display().to_string());
    let unavailable = |error: IpcError, schema| Startup {
        backend: Mutex::new(Backend::Unavailable(error.clone())),
        status: StartupStatusDto::Unavailable {
            error,
            database: shown(&database),
            backups: shown(data_dir),
            schema,
        },
    };

    if let Err(error) = std::fs::create_dir_all(data_dir) {
        log::error!(
            "startup: can't create the data directory {}: {error}",
            data_dir.display()
        );
        return unavailable(IpcError::new(ErrorCode::StoreUnavailable), None);
    }
    let clock = SystemClock::new();
    let config = StoreConfig::new(&database, backup_label(clock.now()));
    match SqliteStore::open(&config) {
        Ok(store) => {
            log::info!("startup: database ready at {}", database.display());
            Startup {
                backend: Mutex::new(Backend::Ready(Arc::new(App::new(store, clock, UuidV7)))),
                status: StartupStatusDto::Ready {
                    database: database.display().to_string(),
                },
            }
        }
        Err(error) => {
            log::error!(
                "startup: can't open the database at {}: {error}",
                database.display()
            );
            unavailable(IpcError::from(&error), schema_versions(&error))
        }
    }
}

/** The versions to show for a database from a newer GymOs. */
fn schema_versions(error: &OpenError) -> Option<SchemaVersionsDto> {
    let to_i32 = |v: i64| i32::try_from(v).unwrap_or(if v < 0 { i32::MIN } else { i32::MAX });
    match *error {
        OpenError::NewerSchema { found, supported } => Some(SchemaVersionsDto {
            found: to_i32(found),
            supported: to_i32(supported),
        }),
        OpenError::UnknownSchema(_)
        | OpenError::InvalidBackupLabel
        | OpenError::NonUtf8Path(_)
        | OpenError::BackupExists(_)
        | OpenError::Backup(_)
        | OpenError::Migration(_)
        | OpenError::ForeignKeysOff
        | OpenError::WalOff(_)
        | OpenError::Database(_) => None,
    }
}

/** Where the database lives for an app-data directory. */
pub fn database_path(data_dir: &Path) -> PathBuf {
    data_dir.join(DATABASE_FILE)
}
