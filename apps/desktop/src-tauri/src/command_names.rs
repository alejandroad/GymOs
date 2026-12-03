/*
 * The IPC commands, by name: the one list that `build.rs` turns into the
 * app manifest (so each command needs an explicit permission, T-11) and
 * that tests compare with the registered commands, the generated bindings
 * and `capabilities/default.json`.
 *
 * Plain Rust with no imports, because `build.rs` includes it too.
 */

/** Every command the UI may call, in the order of PROMPT-4 §6.3. */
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
];
