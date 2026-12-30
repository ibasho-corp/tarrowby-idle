//! The game's binary: the engine's macroquad backend runs the game in a
//! window.

// A release build on Windows is a GUI program: no console window.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::process::ExitCode;

fn main() -> ExitCode {
    let var = |name: &str| std::env::var(name).ok();
    if let Some(why) = game::window_guard::refusal(cfg!(debug_assertions), var) {
        eprintln!("{why}");
        return ExitCode::FAILURE;
    }
    game::run();
    ExitCode::SUCCESS
}
