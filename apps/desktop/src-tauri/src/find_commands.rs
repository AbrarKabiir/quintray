//! What the page can ask of the library. The same rules as in `commands.rs`.

use std::path::{Path, PathBuf};

use quintray_core::find::library::Library;
use quintray_core::find::see;
use tauri::State;

use crate::desk::Desk;
use crate::shelves::is_only_shown;
use crate::wire::text;
use crate::wire_find::{Added, Answer, FoundPicture, FoundText, NotSearched, Opened, Searched};

/// So many files the page may ask for at once.
const MOST: usize = 200;

/// Changes something, and gives back how it is now.
fn change<E: ToString>(
    desk: &Desk,
    change: impl FnOnce(&Library) -> Result<(), E>,
) -> Result<Searched, String> {
    let library = desk.shelves.library()?;
    change(library).map_err(|error| error.to_string())?;
    // The keeper reads what is new, and stops reading what is not wanted any more.
    desk.shelves
        .keeper(quintray_core::find::keeper::Keeper::look);
    Ok(library.into())
}

/// The page asks when somebody comes back to it. So this is also the moment to see whether a folder
/// went or came meanwhile.
#[tauri::command(async)]
pub fn searched(desk: State<Desk>) -> Result<Searched, String> {
    let searched = desk.shelves.library()?.into();
    desk.shelves
        .keeper(quintray_core::find::keeper::Keeper::check);
    Ok(searched)
}

#[tauri::command(async)]
pub fn add_folders(desk: State<Desk>, paths: Vec<PathBuf>) -> Result<Added, String> {
    let mut refused = Vec::new();
    let searched = change(&desk, |library| {
        for path in &paths {
            if let Err(why) = library.add(path) {
                refused.push(NotSearched {
                    path: text(path),
                    why: why.to_string(),
                });
            }
        }
        Ok::<_, String>(())
    })?;
    Ok(Added { searched, refused })
}

#[tauri::command(async)]
pub fn remove_folder(desk: State<Desk>, id: i64) -> Result<Searched, String> {
    change(&desk, |library| library.remove(id))
}

#[tauri::command(async)]
pub fn read_photos(desk: State<Desk>, id: i64, yes: bool) -> Result<Searched, String> {
    change(&desk, |library| library.read_photos(id, yes))
}

#[tauri::command(async)]
pub fn day_first(desk: State<Desk>, yes: bool) -> Result<Searched, String> {
    change(&desk, |library| library.day_comes_first(yes))
}

#[tauri::command(async)]
pub fn photos_are_in(desk: State<Desk>, languages: Vec<String>) -> Result<Searched, String> {
    change(&desk, |library| library.photos_are_in(&languages))
}

#[tauri::command(async)]
pub fn forget_everything(desk: State<Desk>) -> Result<Searched, String> {
    change(&desk, Library::forget)
}

/// The files of one folder whose words cannot be found, and why.
#[tauri::command(async)]
pub fn not_searched(desk: State<Desk>, id: i64) -> Result<Vec<NotSearched>, String> {
    let all = desk.shelves.library()?.skipped(id);
    let all = all.map_err(|problem| problem.to_string())?;
    let one = |(path, why): (PathBuf, quintray_core::find::read::Skip)| NotSearched {
        path: text(&path),
        why: why.in_words().into(),
    };
    Ok(all.into_iter().map(one).collect())
}

#[tauri::command(async)]
pub fn search(desk: State<Desk>, asked: &str, most: usize) -> Result<Answer, String> {
    let results = desk.shelves.library()?.search(asked, most.min(MOST));
    results
        .map(Answer::from)
        .map_err(|problem| problem.to_string())
}

/// The words around a place that was found. `spot` is the key of that place.
#[tauri::command(async)]
pub fn see_found(
    desk: State<Desk>,
    path: PathBuf,
    spot: &str,
    asked: &str,
) -> Result<Option<FoundText>, String> {
    let Ok(place) = serde_json::from_str(spot) else {
        return Ok(None);
    };
    let seen = desk.shelves.library()?.see(&path, &place, asked);
    seen.map(|seen| seen.map(FoundText::from))
        .map_err(|problem| problem.to_string())
}

/// The page itself with the words marked, if it is a page or a photo that can be drawn.
#[tauri::command(async)]
pub fn picture_of_found(
    desk: State<Desk>,
    path: PathBuf,
    spot: &str,
    asked: &str,
) -> Option<FoundPicture> {
    if !desk.shelves.holds(&path) {
        return None;
    }
    let place = serde_json::from_str(spot).ok()?;
    see::picture(&desk.engines, &path, &place, asked).map(FoundPicture::from)
}

/// Opens a file that was found in its own program, or shows its folder when opening would run it.
#[tauri::command(async)]
pub fn open_found(desk: State<Desk>, path: PathBuf) -> Opened {
    if !desk.shelves.holds(&path) || !path.is_file() {
        // It has been moved or deleted, and the index should hear of it.
        desk.shelves
            .keeper(quintray_core::find::keeper::Keeper::look);
        return Opened::Gone;
    }
    let is_open =
        is_only_shown(&path) && tauri_plugin_opener::open_path(&path, None::<&str>).is_ok();
    if is_open {
        return Opened::File;
    }
    show(&path);
    Opened::Folder
}

fn show(path: &Path) {
    let _ = tauri_plugin_opener::reveal_item_in_dir(path);
}

#[tauri::command(async)]
pub fn pause_index(desk: State<Desk>, yes: bool) {
    desk.shelves.keeper(|keeper| keeper.pause(yes));
}

/// For a stick that is back, and after trouble.
#[tauri::command(async)]
pub fn look_again(desk: State<Desk>) {
    desk.shelves
        .keeper(quintray_core::find::keeper::Keeper::look);
}
