/*
 * The IPC commands, by name: the one list that `build.rs` turns into the
 * app manifest (so each command needs an explicit permission, T-11) and
 * that tests compare with the registered commands, the generated bindings
 * and `capabilities/default.json`.
 *
 * Plain Rust with no imports, because `build.rs` includes it too.
 */

/** Every command the UI may call, in the order they were added. */
pub const COMMANDS: &[&str] = &[
    "startup_status",
    "list_exercises",
    "create_exercise",
    "start_session",
    "add_exercise",
    "log_set",
    "set_deload",
    "finish_session",
    "get_session",
    "list_sessions",
    "session_verdicts",
    "edit_set",
    "delete_set",
    "remove_exercise",
    "delete_session",
    "update_exercise",
    "entry_guide",
    "log_run",
    "edit_run",
    "delete_run",
    "list_runs",
    "export_archive",
    "preview_import",
    "import_archive",
    "edit_session",
    "unfinished_sessions",
    "records_board",
    "record_page",
    "medals_of_sessions",
    "medals_of_runs",
    "recent_medals",
];
