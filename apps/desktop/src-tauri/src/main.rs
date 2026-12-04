/*! The GymOs desktop app. Everything lives in the library, so the same code can later build for mobile. */

/* Prevents an extra console window on Windows in release builds. */
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    gymos_desktop::run();
}
