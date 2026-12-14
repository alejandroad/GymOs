/*!
 * # gymos-desktop
 *
 * The desktop shell (DD-02, DD-06): a Tauri 2 app that opens the SQLite
 * store, builds the engine over the real clock and ID generator, and
 * exposes it to the web view as thin IPC commands.
 *
 * ## Rules for this crate
 *
 * - **No business rules.** A command parses its arguments, makes one
 *   engine call and maps the result (DD-03). Anything more belongs in the
 *   engine.
 * - **The only home of wire formats.** DTOs ([`dto`]) and the error codes
 *   ([`error`]) live here; no kernel crate derives `serde` or `specta`.
 * - **The only real clock and RNG** ([`adapters`]).
 * - **Least privilege.** Each command needs a permission that
 *   `capabilities/default.json` grants to the main window; no plugin
 *   exposes anything to JavaScript (T-11).
 *
 * ## Shape
 *
 * ```text
 * web view ── invoke ──▶ commands (async) ── spawn_blocking ──▶ handlers::<P: Ports>
 *                                                                  │ DTO → domain (TryFrom)
 *                                                                  ▼
 *                                                       GymOs<Desktop> (one call)
 * ```
 */

pub mod adapters;
pub mod bindings;
mod command_names;
mod commands;
pub mod dto;
pub mod error;
pub mod files;
mod format;
pub mod handlers;
pub mod pending;
pub mod state;

pub use command_names::COMMANDS;
pub use commands::blocking;

use tauri::Manager;
use tauri_plugin_log::{RotationStrategy, Target, TargetKind};

/** The log file's size before it rotates: 1 MiB. */
const LOG_FILE_BYTES: u128 = 1 << 20;

/**
 * Logging from Rust only (T-10): the OS log directory, rotated, plus
 * stdout in development. No permission for the plugin is granted to the
 * web view, so the UI can't write to the log.
 */
fn log_plugin() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    let level = if cfg!(debug_assertions) {
        log::LevelFilter::Debug
    } else {
        log::LevelFilter::Info
    };
    tauri_plugin_log::Builder::new()
        .clear_targets()
        .target(Target::new(TargetKind::LogDir { file_name: None }))
        .target(Target::new(TargetKind::Stdout))
        .level(level)
        /* At debug it logs every migration's full SQL. */
        .level_for("rusqlite_migration", log::LevelFilter::Info)
        .max_file_size(LOG_FILE_BYTES)
        .rotation_strategy(RotationStrategy::KeepSome(5))
        .build()
}

/** Where a failure from before logging works is written, in the OS temp directory. */
const STARTUP_ERROR_FILE: &str = "gymos-startup-error.txt";

/**
 * Sends panics to the log as well as stderr. Tauri panics if `setup` fails
 * (for example, the web view can't be created), and release builds on
 * Windows have no console to show it.
 */
fn log_panics() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        log::error!("{panic}");
        log::logger().flush();
        default_hook(panic);
    }));
}

/**
 * Starts the desktop app and runs it until the window closes.
 *
 * `setup` opens the database and only then creates the window (the config
 * says `"create": false`), so no command can arrive before the state
 * exists. A database that can't be opened doesn't stop the app: it starts in
 * the "unavailable" state (T-8). If Tauri itself can't start, the error is
 * recorded and the process exits with status 1.
 */
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    log_panics();
    let bindings = bindings::builder();
    #[expect(
        clippy::disallowed_types,
        reason = "Tauri's generated context uses a HashMap internally; its order never reaches GymOs data"
    )]
    let context = tauri::generate_context!();
    let result = tauri::Builder::default()
        .plugin(log_plugin())
        .plugin(tauri_plugin_dialog::init())
        .manage(pending::PendingImport::default())
        .invoke_handler(bindings.invoke_handler())
        .setup(|app| {
            let startup = match app.path().app_data_dir() {
                Ok(dir) => state::open(&dir),
                Err(error) => {
                    log::error!("startup: can't resolve the app-data directory: {error}");
                    state::Startup::without_data_directory()
                }
            };
            app.manage(startup);
            for window in &app.config().app.windows {
                tauri::WebviewWindowBuilder::from_config(app.handle(), window)?.build()?;
            }
            Ok(())
        })
        .build(context)
        .map(|app| {
            app.run(|handle, event| {
                if let tauri::RunEvent::Exit = event
                    && let Some(startup) = handle.try_state::<state::Startup>()
                {
                    startup.close();
                    log::info!("exit: database closed");
                }
            });
        });
    if let Err(error) = result {
        /* Tauri failed before the log plugin was installed, and a Windows
         * release build has no console, so leave a file behind too. */
        let message = format!("GymOs failed to start: {error}");
        log::error!("{message}");
        let _best_effort = std::fs::write(std::env::temp_dir().join(STARTUP_ERROR_FILE), message);
        #[expect(
            clippy::exit,
            reason = "the one place the app gives up: Tauri couldn't start, and the error is logged"
        )]
        std::process::exit(1);
    }
}
