//! Everything the page can ask for. There is no other way from the page to a file or a program.
//!
//! Commands with `(async)` run beside the window's own thread, because a slow drive or an open
//! dialog must not stop the window.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use arboard::Clipboard;
use quintray_core::arrivals;
use quintray_core::formats::{Format, Kind};
use quintray_core::languages;
use quintray_core::limits;
use quintray_core::pack_list;
use quintray_core::pdf::{self, Depth};
use quintray_core::pdf_pictures;
use quintray_core::process::Cancel;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State, WebviewWindow};
use tauri_plugin_dialog::{DialogExt, FileDialogBuilder, FilePath};

use crate::desk::Desk;
use crate::settings::{self, Settings};
use crate::wire::{
    Drag, Engines, FolderFor, FoundFile, Glance, JobNews, Language, Limit, Named, OfficeFound,
    PackSeen, PackWords, PaperWish, PastJob, Room, Start, Wish, as_src, text,
};
use crate::wire_find::IndexNews;

/// How many jobs the page shows from the history.
const PAST: u32 = 500;
/// The page asks for small pictures a few at a time, as the person scrolls.
const MOST_SMALL: usize = 24;
/// So long the clipboard may take.
const PATIENCE: Duration = Duration::from_secs(3);

/// The page has loaded and wants to hear of everything from now on.
#[tauri::command]
pub fn start(
    app: AppHandle,
    desk: State<Desk>,
    jobs: Channel<Vec<JobNews>>,
    drags: Channel<Drag>,
    closing: Channel<()>,
    index: Channel<IndexNews>,
) -> Start {
    // A page that was loaded again knows nothing about the jobs of the one before.
    desk.queue.cancel_all();
    let crashed = desk.page.listens(jobs, drags, closing, index);
    let settings = settings::load(&desk.data);
    let on_battery = settings.index_on_battery;
    thread::spawn(move || app.state::<Desk>().open_library(on_battery));
    Start { crashed, settings }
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

const PAPERS: [&str; 15] = [
    "pdf", "docx", "docm", "dotx", "dotm", "xlsx", "xlsm", "xltx", "xltm", "pptx", "pptm", "ppsx",
    "ppsm", "potx", "potm",
];

#[tauri::command(async)]
pub fn choose_files(desk: State<Desk>, window: WebviewWindow, room: Room) -> Vec<String> {
    let Ok(_only_one) = desk.dialog.try_lock() else {
        return Vec::new();
    };
    let known = Format::ALL
        .into_iter()
        .filter(|format| !format.targets().is_empty())
        .filter(|format| match room {
            Room::Convert => true,
            Room::Documents => format.kind() == Kind::Picture,
            Room::Share => format.kind() != Kind::Sound,
            Room::Find => format.kind() == Kind::Picture,
            Room::Study => false,
        })
        .flat_map(Format::extensions);
    let (title, name, papers): (_, _, &[&str]) = match room {
        Room::Convert => ("Choose files to convert", "Photos, videos and sound", &[]),
        Room::Documents => ("Choose documents", "Documents and photos of pages", &PAPERS),
        Room::Share => ("Choose files to send", "Photos, videos and PDFs", &["pdf"]),
        Room::Find => (
            "Choose what Quintray should search",
            "Chats, documents and photos",
            &["txt", "zip", "vtt", "docx", "pptx", "pdf", "md"],
        ),
        Room::Study => (
            "Choose cards or a calendar",
            "Cards as text, calendar files",
            &["txt", "csv", "tsv", "ics"],
        ),
    };
    let known: Vec<_> = papers.iter().copied().chain(known).collect();
    let chosen = dialog(&window, title)
        .add_filter(name, &known)
        // For a file with a wrong name. Its content decides.
        .add_filter("All files", &["*"])
        .blocking_pick_files();
    let paths = chosen.into_iter().flatten().filter_map(path_of);
    paths.map(|path| text(&path)).collect()
}

#[tauri::command(async)]
pub fn choose_folder(desk: State<Desk>, window: WebviewWindow, what: FolderFor) -> Option<String> {
    let _only_one = desk.dialog.try_lock().ok()?;
    let title = match what {
        FolderFor::Save => "Choose where new files go",
        FolderFor::Pack => "Choose the folder with your assignment",
        FolderFor::Search => "Choose a folder that Quintray should search",
        FolderFor::Cards => "Choose where the file with your cards goes",
    };
    let chosen = dialog(&window, title).blocking_pick_folder();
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

/// Everything that the office does.
#[tauri::command(async)]
pub fn work(desk: State<Desk>, wishes: Vec<PaperWish>) {
    desk.work(wishes);
}

/// A quick look at a PDF, before the person decides.
#[tauri::command(async)]
pub fn glance(desk: State<Desk>, path: PathBuf) -> Glance {
    let cancel = Cancel::default();
    pdf::look(&desk.engines, &path, Depth::Glance, &cancel, &mut |_| {}).into()
}

/// Small pictures of some pages, for the page to show. Empty when they cannot be drawn: then it shows
/// their numbers only.
#[tauri::command(async)]
pub fn draw_pages(
    desk: State<Desk>,
    path: PathBuf,
    first: usize,
    count: usize,
    dpi: u32,
) -> Vec<String> {
    let (count, dpi) = (count.min(MOST_SMALL), dpi.clamp(10, 150));
    let drawn = pdf_pictures::small(&desk.engines, &path, first, count, dpi).unwrap_or_default();
    drawn.iter().map(|jpg| as_src(jpg)).collect()
}

#[tauri::command(async)]
pub fn office(desk: State<Desk>) -> OfficeFound {
    desk.engines.office().into()
}

#[tauri::command(async)]
pub fn languages(desk: State<Desk>) -> Vec<Language> {
    let all = languages::languages(&desk.engines, Some(&desk.languages()));
    all.into_iter().map(Language::from).collect()
}

/// Opens the folder where a person puts more languages. A note in it says how.
#[tauri::command(async)]
pub fn show_languages(desk: State<Desk>) {
    if let Ok(note) = desk.explain_languages() {
        let _ = tauri_plugin_opener::reveal_item_in_dir(note);
    }
}

/// False when another program holds the clipboard. Windows asks its last owner first, and if that one
/// hangs, the question takes for ever. So it is asked from a thread of its own.
#[tauri::command(async)]
pub fn copy_text(text: String) -> bool {
    let (done, copied) = mpsc::channel();
    thread::spawn(move || {
        let result = Clipboard::new().and_then(|mut clipboard| clipboard.set_text(text));
        // Nobody listens any more when it took too long.
        let _ = done.send(result.is_ok());
    });
    copied.recv_timeout(PATIENCE).unwrap_or(false)
}

/// Which of these are folders. In the post room, a folder is an assignment.
#[tauri::command(async)]
pub fn folders(paths: Vec<PathBuf>) -> Vec<String> {
    let folders = paths.iter().filter(|path| path.is_dir());
    folders.map(|path| text(path)).collect()
}

/// What an assignment would contain, and what stays at home. Everything is only read.
#[tauri::command(async)]
pub fn pack_list(root: PathBuf, put_back: BTreeSet<PathBuf>) -> PackSeen {
    pack_list::list(&root, &put_back, &Cancel::default()).into()
}

#[tauri::command]
pub fn pack_name(pattern: String, words: PackWords) -> Named {
    Named::by(&pattern, &words)
}

/// What files may be at most, for each place they can go to.
#[tauri::command(async)]
pub fn limits(desk: State<Desk>) -> Vec<Limit> {
    let all = limits::load(&desk.data);
    all.into_iter().map(Limit::from).collect()
}

/// Keeps the whole list, or nothing of it. Gives back what is kept now.
#[tauri::command(async)]
pub fn save_limits(desk: State<Desk>, all: Vec<Limit>) -> Result<Vec<Limit>, String> {
    let all: Vec<_> = all.into_iter().map(limits::Limit::from).collect();
    limits::save(&desk.data, &all).map_err(|error| error.to_string())?;
    Ok(self::limits(desk))
}

/// The ones that Quintray came with.
#[tauri::command(async)]
pub fn reset_limits(desk: State<Desk>) -> Result<Vec<Limit>, String> {
    limits::reset(&desk.data).map_err(|error| error.to_string())?;
    Ok(self::limits(desk))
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
    desk.shelves
        .keeper(|keeper| keeper.also_on_battery(settings.index_on_battery));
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
