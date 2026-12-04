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

use tauri::State;

use crate::dto::{
    ExerciseDto, NewExerciseDto, NewSessionDto, NewSetDto, SessionCursorDto, SessionDto,
    SessionPageDto, SessionVerdictsDto,
};
use crate::error::{ErrorCode, IpcError};
use crate::handlers;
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

/** Starts a session now; returns its ID. */
#[tauri::command]
#[specta::specta]
pub(crate) async fn start_session(
    startup: State<'_, Startup>,
    command_id: String,
    session: NewSessionDto,
) -> Result<String, IpcError> {
    let app = startup.app()?;
    blocking("start_session", move || {
        handlers::start_session(&app, &command_id, session)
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

/** Finishes a session now. */
#[tauri::command]
#[specta::specta]
pub(crate) async fn finish_session(
    startup: State<'_, Startup>,
    command_id: String,
    session: String,
) -> Result<(), IpcError> {
    let app = startup.app()?;
    blocking("finish_session", move || {
        handlers::finish_session(&app, &command_id, &session)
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
