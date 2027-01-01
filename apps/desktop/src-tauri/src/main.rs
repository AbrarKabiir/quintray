// Without this, Windows opens a black console window behind the app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::process::ExitCode;

fn main() -> ExitCode {
    quintray_core::process::crash_in_private();
    match quintray_desktop::run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Quintray could not start: {error}");
            ExitCode::FAILURE
        }
    }
}
