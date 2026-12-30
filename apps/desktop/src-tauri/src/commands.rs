//! Everything the page can ask for. There is no other way from the page to a file or a program.
//!
//! Commands with `(async)` run beside the window's own thread, because a slow drive or an open
//! dialog must not stop the window.

use std::path::{Path, PathBuf};

use quintray_core::arrivals;
use quintray_core::formats::Format;
use tauri::ipc::Channel;
use tauri::{State, WebviewWindow};
use tauri_plugin_dialog::{DialogExt, FileDialogBuilder, FilePath};

use crate::desk::Desk;
use crate::settings::{self, Settings};
use crate::wire::{Drag, Engines, FoundFile, JobNews, PastJob, Start, Wish, text};

/// How many jobs the page shows from the history.
const PAST: u32 = 500;

/// The page has loaded and wants to hear of everything from now on.
#[tauri::command]
pub fn start(
    desk: State<Desk>,
    jobs: Channel<Vec<JobNews>>,
    drags: Channel<Drag>,
    closing: Channel<()>,
) -> Start {
    // A page that was loaded again knows nothing about the jobs of the one before.
    desk.queue.cancel_all();
    let crashed = desk.page.listens(jobs, drags, closing);
    Start {
        crashed,
        settings: settings::load(&desk.data),
    }
}

/// The person has said that the jobs may be stopped, or there are none. `lib.rs` tidies up.
#[tauri::command]
pub fn close(window: WebviewWindow) -> tauri::Result<()> {
    window.destroy()
}

/// The person wants the jobs to go on.
#[tauri::command]
pub fn stay_open(desk: State<Desk>) {
    desk.stays_open();
}

#[tauri::command(async)]
pub fn look(paths: Vec<PathBuf>) -> Vec<FoundFile> {
    let found = arrivals::look(&paths);
    found.into_iter().map(FoundFile::from).collect()
}

#[tauri::command(async)]
pub fn choose_files(desk: State<Desk>, window: WebviewWindow) -> Vec<String> {
    let Ok(_only_one) = desk.dialog.try_lock() else {
        return Vec::new();
    };
    let known: Vec<_> = Format::ALL
        .into_iter()
        .filter(|format| !format.targets().is_empty())
        .flat_map(Format::extensions)
        .collect();
    let chosen = dialog(&window, "Choose files to convert")
        .add_filter("Photos, videos and sound", &known)
        // For a file with a wrong name. Its content decides.
        .add_filter("All files", &["*"])
        .blocking_pick_files();
    let paths = chosen.into_iter().flatten().filter_map(path_of);
    paths.map(|path| text(&path)).collect()
}

#[tauri::command(async)]
pub fn choose_folder(desk: State<Desk>, window: WebviewWindow) -> Option<String> {
    let _only_one = desk.dialog.try_lock().ok()?;
    let chosen = dialog(&window, "Choose where new files go").blocking_pick_folder();
    Some(text(&path_of(chosen?)?))
}

/// Windows' own dialog. The window behind it waits until it is closed.
fn dialog(window: &WebviewWindow, title: &str) -> FileDialogBuilder<tauri::Wry> {
    window.dialog().file().set_parent(window).set_title(title)
}

fn path_of(chosen: FilePath) -> Option<PathBuf> {
    chosen.into_path().ok()
}

#[tauri::command(async)]
pub fn paste(desk: State<Desk>) -> Vec<String> {
    desk.paste().iter().map(|path| text(path)).collect()
}

#[tauri::command(async)]
pub fn convert(desk: State<Desk>, wishes: Vec<Wish>) {
    desk.convert(wishes);
}

#[tauri::command(async)]
pub fn cancel(desk: State<Desk>, job: u64) {
    desk.queue.cancel(job);
}

#[tauri::command(async)]
pub fn cancel_all(desk: State<Desk>) {
    desk.queue.cancel_all();
}

/// Opens the folder and marks the file. The file itself is never opened in another program.
#[tauri::command(async)]
pub fn show(path: PathBuf) {
    if tauri_plugin_opener::reveal_item_in_dir(&path).is_ok() {
        return;
    }
    // The file has been moved, so its folder is the best there is.
    if let Some(folder) = path.parent().filter(|folder| folder.is_dir()) {
        let _ = tauri_plugin_opener::reveal_item_in_dir(folder);
    }
}

#[tauri::command(async)]
pub fn save(desk: State<Desk>, settings: Settings) -> Result<(), String> {
    settings::save(&desk.data, &settings).map_err(|error| error.to_string())
}

#[tauri::command(async)]
pub fn engines(desk: State<Desk>) -> Engines {
    Engines::ask(&desk.engines)
}

#[tauri::command(async)]
pub fn show_licences() {
    let beside_program = |exe: PathBuf| Some(exe.parent()?.join("licences"));
    let folder = std::env::current_exe().ok().and_then(beside_program);
    if let Some(folder) = folder.as_deref().filter(|folder: &&Path| folder.is_dir()) {
        let _ = tauri_plugin_opener::reveal_item_in_dir(folder);
    }
}

#[tauri::command(async)]
pub fn history(desk: State<Desk>) -> Vec<PastJob> {
    let past = desk.session.history().recent(PAST);
    past.into_iter().map(PastJob::from).collect()
}

#[tauri::command(async)]
pub fn forget_history(desk: State<Desk>) {
    desk.session.history().clear();
}
