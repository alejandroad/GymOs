/*!
 * Startup (T-4, T-8): a fresh directory opens; a database from a newer
 * GymOs, a corrupt file or an unusable directory starts the app in the
 * unavailable state with the file untouched; and the backup label passes
 * the store's check.
 */

#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "test helpers: an unexpected error or a short file is a failed test"
)]

use std::fs;
use std::path::Path;

use gymos_desktop::error::ErrorCode;
use gymos_desktop::state::{
    self, Backend, DATABASE_FILE, SchemaVersionsDto, StartupStatusDto, backup_label,
};
use gymos_domain::{Timestamp, UtcOffset};

/** A real database at `path`, then closed. */
fn create_database(dir: &Path) {
    let startup = state::open(dir);
    assert!(matches!(startup.backend(), Backend::Ready(_)));
}

/** Sets SQLite's `user_version`, the 4 big-endian bytes at offset 60. */
fn set_user_version(path: &Path, version: i32) {
    let mut bytes = fs::read(path).unwrap();
    bytes[60..64].copy_from_slice(&version.to_be_bytes());
    fs::write(path, bytes).unwrap();
}

#[test]
fn a_fresh_directory_opens_ready() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("io.github.alejandroad.gymos");
    let startup = state::open(&data);

    assert!(matches!(startup.backend(), Backend::Ready(_)));
    assert!(startup.app().is_ok());
    let database = data.join(DATABASE_FILE);
    assert!(
        database.is_file(),
        "the directory and the file were created"
    );
    assert_eq!(
        startup.status(),
        StartupStatusDto::Ready {
            database: database.display().to_string()
        }
    );
}

#[test]
fn a_database_from_a_newer_gymos_is_refused_and_left_untouched() {
    let dir = tempfile::tempdir().unwrap();
    create_database(dir.path());
    let database = dir.path().join(DATABASE_FILE);
    set_user_version(&database, 99);
    let before = fs::read(&database).unwrap();

    let startup = state::open(dir.path());
    let Err(error) = startup.app() else {
        panic!("a newer schema must not open");
    };
    assert_eq!(error.code, ErrorCode::SchemaTooNew);
    assert_eq!(
        startup.status(),
        StartupStatusDto::Unavailable {
            error,
            database: Some(database.display().to_string()),
            backups: Some(dir.path().display().to_string()),
            schema: Some(SchemaVersionsDto {
                found: 99,
                supported: 3
            }),
        }
    );
    assert_eq!(fs::read(&database).unwrap(), before, "byte for byte");
    /* The read-only probe may leave SQLite's empty `-wal`/`-shm` side
     * files; what matters is that nothing was backed up or migrated. */
    assert_eq!(backup_names(dir.path()), Vec::<String>::new());
}

/** The names of the backup files in `dir`. */
fn backup_names(dir: &Path) -> Vec<String> {
    fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "bak"))
        .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
        .collect()
}

#[test]
fn a_negative_schema_is_unavailable() {
    let dir = tempfile::tempdir().unwrap();
    create_database(dir.path());
    set_user_version(&dir.path().join(DATABASE_FILE), -1);
    let startup = state::open(dir.path());
    assert_eq!(startup.app().unwrap_err().code, ErrorCode::StoreUnavailable);
}

#[test]
fn a_file_that_isnt_a_database_is_unavailable_and_untouched() {
    let dir = tempfile::tempdir().unwrap();
    let database = dir.path().join(DATABASE_FILE);
    let garbage = b"this is not a SQLite database, just some bytes".repeat(200);
    fs::write(&database, &garbage).unwrap();

    let startup = state::open(dir.path());
    assert_eq!(startup.app().unwrap_err().code, ErrorCode::StoreUnavailable);
    assert!(matches!(
        startup.status(),
        StartupStatusDto::Unavailable { schema: None, .. }
    ));
    assert_eq!(fs::read(&database).unwrap(), garbage);
}

#[test]
fn a_data_directory_that_is_a_file_is_unavailable() {
    let dir = tempfile::tempdir().unwrap();
    let not_a_dir = dir.path().join("blocked");
    fs::write(&not_a_dir, b"a file where the folder should be").unwrap();
    let startup = state::open(&not_a_dir);
    assert_eq!(startup.app().unwrap_err().code, ErrorCode::StoreUnavailable);
}

#[test]
fn without_a_data_directory_every_command_gets_store_unavailable() {
    let startup = state::Startup::without_data_directory();
    assert_eq!(startup.app().unwrap_err().code, ErrorCode::StoreUnavailable);
    assert!(matches!(
        startup.status(),
        StartupStatusDto::Unavailable {
            database: None,
            backups: None,
            ..
        }
    ));
}

#[test]
fn the_backup_label_is_utc_with_safe_separators() {
    let label = backup_label(Timestamp::new(
        1_795_440_600_000,
        UtcOffset::from_minutes(-360).unwrap(),
    ));
    assert_eq!(label, "2026-11-23T13-30-00Z", "UTC, whatever the offset");
    assert!(
        label
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    );
}

/*
 * `StoreConfig` checks the backup label on every open, so every `Ready`
 * above already proves the clock's label passes. This test also makes the
 * store write a backup with it.
 */
#[test]
fn a_pending_migration_is_backed_up_under_the_clock_label_first() {
    let dir = tempfile::tempdir().unwrap();
    let database = dir.path().join(DATABASE_FILE);
    /* A file that holds data and claims schema 0: opening must back it up
     * before migrating. Its tables already exist, so the migration then
     * fails, is rolled back, and the app starts unavailable. */
    create_database(dir.path());
    set_user_version(&database, 0);

    let startup = state::open(dir.path());
    assert_eq!(startup.app().unwrap_err().code, ErrorCode::StoreUnavailable);
    let backups = backup_names(dir.path());
    let [backup] = backups.as_slice() else {
        panic!("one backup, got {backups:?}");
    };
    let label = backup
        .strip_prefix("gymos.db.")
        .and_then(|rest| rest.strip_suffix(".bak"))
        .unwrap();
    assert_eq!(label.len(), "2026-11-23T13-30-00Z".len(), "{label}");
    assert!(label.starts_with("20") && label.ends_with('Z'), "{label}");
}

#[test]
fn closing_leaves_everything_in_the_main_file() {
    let dir = tempfile::tempdir().unwrap();
    let startup = state::open(dir.path());
    let app = startup.app().unwrap();
    gymos_desktop::handlers::start_session(
        &app,
        Timestamp::new(0, UtcOffset::UTC),
        &gymos_domain::Uuid::from_u128(1).to_string(),
        &gymos_desktop::dto::NewSessionDto::default(),
    )
    .unwrap();
    drop(app);
    let wal = dir.path().join(format!("{DATABASE_FILE}-wal"));
    assert!(wal.exists(), "the session is still in the WAL");

    startup.close();
    assert!(!wal.exists(), "SQLite folded it into the main file");
    assert_eq!(startup.app().unwrap_err().code, ErrorCode::StoreUnavailable);

    /* A copy of the main file alone has the session. */
    let copy = tempfile::tempdir().unwrap();
    fs::copy(
        dir.path().join(DATABASE_FILE),
        copy.path().join(DATABASE_FILE),
    )
    .unwrap();
    let restored = state::open(copy.path()).app().unwrap();
    assert_eq!(restored.sessions_before(None, 10).unwrap().len(), 1);
}
