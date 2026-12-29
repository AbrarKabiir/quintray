//! The part of Quintray that does the work. It knows nothing about windows, buttons or Tauri.

pub mod engines;
pub mod formats;
pub mod output;
pub mod process;
mod sys;

/// The version shown in Settings and printed by `quintray --version`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
