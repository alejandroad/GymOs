/*!
 * Tauri's build step: reads `tauri.conf.json` and the capabilities, and
 * declares the app's commands in an app manifest. A declared command can
 * only be called by a window whose capability grants its `allow-…`
 * permission (T-11); an undeclared one would be callable by every window,
 * so the list comes from the same file the tests check.
 */

include!("src/command_names.rs");

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let manifest = tauri_build::AppManifest::new().commands(COMMANDS);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))?;
    Ok(())
}
