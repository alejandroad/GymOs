/*!
 * The generated TypeScript bindings (T-3): exporting is deterministic, the
 * committed `apps/desktop/src/bindings.ts` is current, and the command
 * list agrees everywhere it appears (bindings, app manifest, capability).
 *
 * To regenerate after changing a DTO or a command:
 *
 * ```sh
 * cargo test -p gymos-desktop --test bindings -- --ignored
 * ```
 */

#![expect(
    clippy::unwrap_used,
    reason = "test helpers: an unexpected error is a failed test"
)]

use std::collections::BTreeSet;
use std::fs;

use gymos_desktop::{COMMANDS, bindings};

fn exported() -> String {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("bindings.ts");
    bindings::export(&path).unwrap();
    fs::read_to_string(path).unwrap()
}

/** Rewrites the committed bindings. Run with `--ignored`. */
#[test]
#[ignore = "writes apps/desktop/src/bindings.ts; run explicitly to regenerate"]
fn export_bindings() {
    bindings::export(&bindings::bindings_path()).unwrap();
}

#[test]
fn exporting_twice_produces_identical_bytes() {
    assert_eq!(exported(), exported());
}

#[test]
fn the_committed_bindings_are_current() {
    let committed = fs::read_to_string(bindings::bindings_path()).unwrap();
    assert!(
        committed == exported(),
        "apps/desktop/src/bindings.ts is stale; regenerate it with \
         `cargo test -p gymos-desktop --test bindings -- --ignored`"
    );
}

/** Every `TAURI_INVOKE("name"` in the bindings. */
fn invoked_commands(bindings: &str) -> BTreeSet<String> {
    bindings
        .split("TAURI_INVOKE(\"")
        .skip(1)
        .filter_map(|rest| rest.split('"').next())
        .map(str::to_owned)
        .collect()
}

#[test]
fn the_bindings_invoke_exactly_the_declared_commands() {
    let declared: BTreeSet<String> = COMMANDS.iter().map(|&c| c.to_owned()).collect();
    assert_eq!(
        declared.len(),
        COMMANDS.len(),
        "no command is declared twice"
    );
    assert_eq!(invoked_commands(&exported()), declared);
}

#[test]
fn the_capability_grants_exactly_the_declared_commands() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/capabilities/default.json");
    let capability: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
    let granted: BTreeSet<String> = capability["permissions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p.as_str().unwrap().to_owned())
        .collect();
    let expected: BTreeSet<String> = COMMANDS
        .iter()
        .map(|c| format!("allow-{}", c.replace('_', "-")))
        .collect();
    assert_eq!(
        granted, expected,
        "the main window gets the app's commands and nothing else (T-11)"
    );
    assert_eq!(capability["windows"], serde_json::json!(["main"]));
}
