//! The part of Quintray that does the work. It knows nothing about windows, buttons or Tauri.

pub mod arrivals;
mod clean;
pub mod convert;
pub mod documents;
pub mod engines;
pub mod find;
pub mod fit;
mod fit_pdf;
mod fit_picture;
mod fit_video;
pub mod formats;
pub mod history;
pub mod keep;
pub mod languages;
pub mod limits;
mod look;
mod media;
mod media_check;
pub mod media_plan;
pub mod office;
pub mod output;
pub mod pack;
pub mod pack_list;
pub mod pages;
pub mod pdf;
pub mod pdf_pictures;
mod pdf_writer;
pub mod picture_pdf;
mod pictures;
pub mod process;
pub mod queue;
pub mod scan;
mod scan_pdf;
pub mod session;
pub mod shrink;
mod strip;
pub mod study;
mod sys;
mod sys_watch;

/// The version shown in Settings and printed by `quintray --version`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
