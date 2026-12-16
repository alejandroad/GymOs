/*!
 * The IPC commands (§6.3): thin `async` wrappers around the handlers.
 *
 * A Tauri command that isn't `async` runs on the main thread and freezes
 * the window, and the kernel is synchronous (kernel-architecture §5.2). So
 * each command takes the engine out of the managed state (an `Arc` clone;
 * locking lives inside the store, never around the engine) and runs its
 * handler on the blocking pool. A panic there becomes `INTERNAL`, not a
 * crashed app.
 */

use gymos_engine::Clock as _;
use tauri::{Manager as _, State, WebviewWindow};

use crate::adapters::SystemClock;
use crate::dto::{
    EntryGuideDto, ExerciseChangesDto, ExerciseDto, ExportedDto, ImportPreviewDto, MedalledDto,
    NewExerciseDto, NewSessionDto, NewSetDto, RecordKindDto, RecordPageDto, RecordsBoardDto,
    RunCursorDto, RunMedalsDto, RunPageDto, RunValuesDto, SessionChangesDto, SessionCursorDto,
    SessionDto, SessionMedalsDto, SessionPageDto, SessionSummaryDto, SessionVerdictsDto,
    SubjectDto, TimestampDto,
};
use crate::error::{ErrorCode, IpcError};
use crate::files::NativeDialogs;
use crate::handlers;
use crate::pending::PendingImport;
use crate::state::{Startup, StartupStatusDto};

/**
 * Runs `task` on the blocking thread pool and waits for it without
 * blocking the async runtime. A panic inside `task` is logged and reported
 * as `INTERNAL`; the store rolls back the transaction it interrupted
 * (S-1).
 *
 * # Errors
 *
 * Whatever `task` returns, or `INTERNAL` if it panicked.
 */
pub async fn blocking<T, F>(command: &'static str, task: F) -> Result<T, IpcError>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, IpcError> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(task)
        .await
        .unwrap_or_else(|error| {
            log::error!("{command}: the handler panicked or was cancelled: {error}");
            Err(IpcError::new(ErrorCode::Internal))
        })
}

/** Whether the database opened, and what to show if it didn't (T-8). */
#[tauri::command]
#[specta::specta]
pub(crate) async fn startup_status(
    startup: State<'_, Startup>,
) -> Result<StartupStatusDto, IpcError> {
    /* The first call the UI makes: proof in the log that the web view
     * loaded and reached Rust through the CSP and the capability. */
    log::debug!("startup_status: requested by the UI");
    Ok(startup.status())
}

/** Every exercise, by name. */
#[tauri::command]
#[specta::specta]
pub(crate) async fn list_exercises(
    startup: State<'_, Startup>,
) -> Result<Vec<ExerciseDto>, IpcError> {
    let app = startup.app()?;
    blocking("list_exercises", move || handlers::list_exercises(&app)).await
}

/** Creates an exercise; returns its ID. */
#[tauri::command]
#[specta::specta]
pub(crate) async fn create_exercise(
    startup: State<'_, Startup>,
    command_id: String,
    exercise: NewExerciseDto,
) -> Result<String, IpcError> {
    let app = startup.app()?;
    blocking("create_exercise", move || {
        handlers::create_exercise(&app, &command_id, exercise)
    })
    .await
}

/** Starts a session, empty or repeating a past one; returns its ID. */
#[tauri::command]
#[specta::specta]
pub(crate) async fn start_session(
    startup: State<'_, Startup>,
    command_id: String,
    session: NewSessionDto,
) -> Result<String, IpcError> {
    let app = startup.app()?;
    blocking("start_session", move || {
        handlers::start_session(&app, SystemClock::new().now(), &command_id, &session)
    })
    .await
}

/** Adds an exercise to a session; returns the entry's ID. */
#[tauri::command]
#[specta::specta]
pub(crate) async fn add_exercise(
    startup: State<'_, Startup>,
    command_id: String,
    session: String,
    exercise: String,
) -> Result<String, IpcError> {
    let app = startup.app()?;
    blocking("add_exercise", move || {
        handlers::add_exercise(&app, &command_id, &session, &exercise)
    })
    .await
}

/** Logs a set into a session entry; returns the set's ID. */
#[tauri::command]
#[specta::specta]
pub(crate) async fn log_set(
    startup: State<'_, Startup>,
    command_id: String,
    session: String,
    entry: String,
    set: NewSetDto,
) -> Result<String, IpcError> {
    let app = startup.app()?;
    blocking("log_set", move || {
        handlers::log_set(&app, &command_id, &session, &entry, set)
    })
    .await
}

/** Marks or unmarks a session as a deload. */
#[tauri::command]
#[specta::specta]
pub(crate) async fn set_deload(
    startup: State<'_, Startup>,
    command_id: String,
    session: String,
    deload: bool,
) -> Result<(), IpcError> {
    let app = startup.app()?;
    blocking("set_deload", move || {
        handlers::set_deload(&app, &command_id, &session, deload)
    })
    .await
}

/** Finishes a session, now unless `endedAt` says when, without its empty exercises. */
#[tauri::command]
#[specta::specta]
pub(crate) async fn finish_session(
    startup: State<'_, Startup>,
    command_id: String,
    session: String,
    ended_at: Option<TimestampDto>,
) -> Result<(), IpcError> {
    let app = startup.app()?;
    blocking("finish_session", move || {
        let now = SystemClock::new().now();
        handlers::finish_session(&app, now, &command_id, &session, ended_at)
    })
    .await
}

/** Replaces a session's title, note and times. */
#[tauri::command]
#[specta::specta]
pub(crate) async fn edit_session(
    startup: State<'_, Startup>,
    command_id: String,
    session: String,
    changes: SessionChangesDto,
) -> Result<(), IpcError> {
    let app = startup.app()?;
    blocking("edit_session", move || {
        let now = SystemClock::new().now();
        handlers::edit_session(&app, now, &command_id, &session, &changes)
    })
    .await
}

/** Every session in progress, newest first. */
#[tauri::command]
#[specta::specta]
pub(crate) async fn unfinished_sessions(
    startup: State<'_, Startup>,
) -> Result<Vec<SessionSummaryDto>, IpcError> {
    let app = startup.app()?;
    blocking("unfinished_sessions", move || {
        handlers::unfinished_sessions(&app)
    })
    .await
}

/** One whole session. */
#[tauri::command]
#[specta::specta]
pub(crate) async fn get_session(
    startup: State<'_, Startup>,
    session: String,
) -> Result<SessionDto, IpcError> {
    let app = startup.app()?;
    blocking("get_session", move || handlers::get_session(&app, &session)).await
}

/** A page of history, newest first. */
#[tauri::command]
#[specta::specta]
pub(crate) async fn list_sessions(
    startup: State<'_, Startup>,
    cursor: Option<SessionCursorDto>,
    limit: u32,
) -> Result<SessionPageDto, IpcError> {
    let app = startup.app()?;
    blocking("list_sessions", move || {
        handlers::list_sessions(&app, cursor, limit)
    })
    .await
}

/** The verdicts of every entry of a session. */
#[tauri::command]
#[specta::specta]
pub(crate) async fn session_verdicts(
    startup: State<'_, Startup>,
    session: String,
) -> Result<SessionVerdictsDto, IpcError> {
    let app = startup.app()?;
    blocking("session_verdicts", move || {
        handlers::session_verdicts(&app, &session)
    })
    .await
}

/** Replaces a logged set with complete new values. */
#[tauri::command]
#[specta::specta]
pub(crate) async fn edit_set(
    startup: State<'_, Startup>,
    command_id: String,
    session: String,
    entry: String,
    set: String,
    values: NewSetDto,
) -> Result<(), IpcError> {
    let app = startup.app()?;
    blocking("edit_set", move || {
        handlers::edit_set(&app, &command_id, &session, &entry, &set, values)
    })
    .await
}

/** Deletes a logged set. */
#[tauri::command]
#[specta::specta]
pub(crate) async fn delete_set(
    startup: State<'_, Startup>,
    command_id: String,
    session: String,
    entry: String,
    set: String,
) -> Result<(), IpcError> {
    let app = startup.app()?;
    blocking("delete_set", move || {
        handlers::delete_set(&app, &command_id, &session, &entry, &set)
    })
    .await
}

/** Removes an exercise entry, with its sets, from a session. */
#[tauri::command]
#[specta::specta]
pub(crate) async fn remove_exercise(
    startup: State<'_, Startup>,
    command_id: String,
    session: String,
    entry: String,
) -> Result<(), IpcError> {
    let app = startup.app()?;
    blocking("remove_exercise", move || {
        handlers::remove_exercise(&app, &command_id, &session, &entry)
    })
    .await
}

/** Deletes a session with everything logged in it. */
#[tauri::command]
#[specta::specta]
pub(crate) async fn delete_session(
    startup: State<'_, Startup>,
    command_id: String,
    session: String,
) -> Result<(), IpcError> {
    let app = startup.app()?;
    blocking("delete_session", move || {
        handlers::delete_session(&app, &command_id, &session)
    })
    .await
}

/** Replaces an exercise's name and scheme. */
#[tauri::command]
#[specta::specta]
pub(crate) async fn update_exercise(
    startup: State<'_, Startup>,
    command_id: String,
    exercise: String,
    changes: ExerciseChangesDto,
) -> Result<(), IpcError> {
    let app = startup.app()?;
    blocking("update_exercise", move || {
        handlers::update_exercise(&app, &command_id, &exercise, changes)
    })
    .await
}

/** Last time, what to beat and how each logged set compares, for one entry. */
#[tauri::command]
#[specta::specta]
pub(crate) async fn entry_guide(
    startup: State<'_, Startup>,
    session: String,
    entry: String,
) -> Result<EntryGuideDto, IpcError> {
    let app = startup.app()?;
    blocking("entry_guide", move || {
        handlers::entry_guide(&app, &session, &entry)
    })
    .await
}

/** Logs a run; returns its ID. Without `startedAt`, it just ended. */
#[tauri::command]
#[specta::specta]
pub(crate) async fn log_run(
    startup: State<'_, Startup>,
    command_id: String,
    started_at: Option<TimestampDto>,
    run: RunValuesDto,
) -> Result<String, IpcError> {
    let app = startup.app()?;
    blocking("log_run", move || {
        handlers::log_run(&app, &command_id, started_at, run)
    })
    .await
}

/** Replaces a run with complete new values. */
#[tauri::command]
#[specta::specta]
pub(crate) async fn edit_run(
    startup: State<'_, Startup>,
    command_id: String,
    run: String,
    started_at: TimestampDto,
    values: RunValuesDto,
) -> Result<(), IpcError> {
    let app = startup.app()?;
    blocking("edit_run", move || {
        handlers::edit_run(&app, &command_id, &run, started_at, values)
    })
    .await
}

/** Deletes a run. */
#[tauri::command]
#[specta::specta]
pub(crate) async fn delete_run(
    startup: State<'_, Startup>,
    command_id: String,
    run: String,
) -> Result<(), IpcError> {
    let app = startup.app()?;
    blocking("delete_run", move || {
        handlers::delete_run(&app, &command_id, &run)
    })
    .await
}

/** A page of runs, newest first. */
#[tauri::command]
#[specta::specta]
pub(crate) async fn list_runs(
    startup: State<'_, Startup>,
    cursor: Option<RunCursorDto>,
    limit: u32,
) -> Result<RunPageDto, IpcError> {
    let app = startup.app()?;
    blocking("list_runs", move || {
        handlers::list_runs(&app, cursor, limit)
    })
    .await
}

/**
 * Saves everything logged to a file the user picks; `null` if they cancel.
 * The dialog waits on the blocking pool, where it can't freeze the window.
 */
#[tauri::command]
#[specta::specta]
pub(crate) async fn export_archive(
    startup: State<'_, Startup>,
    window: WebviewWindow,
) -> Result<Option<ExportedDto>, IpcError> {
    let app = startup.app()?;
    blocking("export_archive", move || {
        handlers::export_archive(&app, &NativeDialogs(window), SystemClock::new().now())
    })
    .await
}

/** What importing a file the user picks would do; `null` if they cancel. */
#[tauri::command]
#[specta::specta]
pub(crate) async fn preview_import(
    startup: State<'_, Startup>,
    window: WebviewWindow,
) -> Result<Option<ImportPreviewDto>, IpcError> {
    let app = startup.app()?;
    blocking("preview_import", move || {
        let pending = window.state::<PendingImport>();
        handlers::preview_import(&app, &NativeDialogs(window.clone()), &pending)
    })
    .await
}

/** Imports the file that `preview_import` called `preview`. */
#[tauri::command]
#[specta::specta]
pub(crate) async fn import_archive(
    startup: State<'_, Startup>,
    window: WebviewWindow,
    command_id: String,
    preview: u32,
) -> Result<(), IpcError> {
    let app = startup.app()?;
    blocking("import_archive", move || {
        let pending = window.state::<PendingImport>();
        handlers::import_archive(&app, &pending, &command_id, preview)
    })
    .await
}

/** Every record you hold, with your medal counts and newest gold. */
#[tauri::command]
#[specta::specta]
pub(crate) async fn records_board(
    startup: State<'_, Startup>,
) -> Result<RecordsBoardDto, IpcError> {
    let app = startup.app()?;
    blocking("records_board", move || handlers::records_board(&app)).await
}

/** One record's attempts in today's order, a page at a time. */
#[tauri::command]
#[specta::specta]
pub(crate) async fn record_page(
    startup: State<'_, Startup>,
    subject: SubjectDto,
    kind: RecordKindDto,
    offset: u32,
    limit: u32,
) -> Result<RecordPageDto, IpcError> {
    let app = startup.app()?;
    blocking("record_page", move || {
        handlers::record_page(&app, subject, kind, offset, limit)
    })
    .await
}

/** Each session's medals and mentions, best first. */
#[tauri::command]
#[specta::specta]
pub(crate) async fn medals_of_sessions(
    startup: State<'_, Startup>,
    sessions: Vec<String>,
) -> Result<Vec<SessionMedalsDto>, IpcError> {
    let app = startup.app()?;
    blocking("medals_of_sessions", move || {
        handlers::medals_of_sessions(&app, &sessions)
    })
    .await
}

/** Each run's medals, best first. */
#[tauri::command]
#[specta::specta]
pub(crate) async fn medals_of_runs(
    startup: State<'_, Startup>,
    runs: Vec<String>,
) -> Result<Vec<RunMedalsDto>, IpcError> {
    let app = startup.app()?;
    blocking("medals_of_runs", move || {
        handlers::medals_of_runs(&app, &runs)
    })
    .await
}

/** The newest settled medals, newest first. */
#[tauri::command]
#[specta::specta]
pub(crate) async fn recent_medals(
    startup: State<'_, Startup>,
    limit: u32,
) -> Result<Vec<MedalledDto>, IpcError> {
    let app = startup.app()?;
    blocking("recent_medals", move || {
        handlers::recent_medals(&app, limit)
    })
    .await
}
