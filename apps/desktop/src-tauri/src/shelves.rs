//! The library of the window: the index, and the keeper that reads what is new. Both are made in the
//! background once the page is there, so that the window opens as quickly as before.

use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use quintray_core::engines::Engines;
use quintray_core::find::keeper::{Keeper, Setup};
use quintray_core::find::library::Library;
use quintray_core::queue::JobId;

use crate::news::Page;

/// Files that only show something when their program opens them. Everything else could run: Windows
/// starts a `.js` file at a double click. So for the others the folder opens (ADR 29).
const ONLY_SHOWN: [&str; 16] = [
    "pdf", "docx", "pptx", "txt", "md", "zip", "jpg", "jpeg", "png", "webp", "gif", "heic", "tif",
    "tiff", "bmp", "avif",
];

#[derive(Default)]
pub struct Shelves {
    made: OnceLock<Result<Made, String>>,
    busy: Mutex<HashSet<JobId>>,
}

struct Made {
    library: Arc<Library>,
    /// `None` after the end.
    keeper: Mutex<Option<Keeper>>,
}

/// What it needs to know.
pub struct Needs<'a> {
    pub data: &'a Path,
    pub engines: &'a Engines,
    pub languages: PathBuf,
    pub page: &'a Page,
    pub on_battery: bool,
}

impl Shelves {
    /// Opens the index and looks at all folders. Only the first call does something.
    pub fn open(&self, needs: &Needs) {
        let made = self.made.get_or_init(|| {
            let failed = |what: &str, error| format!("{what}: {error}");
            let library = Library::open(needs.data)
                .map_err(|error| failed("The index could not be opened", error))?;
            let library = Arc::new(library);
            let own = Some(needs.languages.clone());
            let page = needs.page.clone();
            let setup = Setup {
                on_news: Box::new(move |doing| page.tell_index(doing.into())),
                ..Setup::new(Arc::clone(&library), needs.engines.clone(), own)
            };
            let keeper = Keeper::start(setup)
                .map_err(|error| failed("Windows cannot watch your folders", error))?;
            keeper.also_on_battery(needs.on_battery);
            Ok(Made {
                library,
                keeper: Mutex::new(Some(keeper)),
            })
        });
        // A job may have come in the meantime.
        if made.is_ok() {
            self.tell_busy();
        }
    }

    /// The index, as soon as it is open.
    pub fn library(&self) -> Result<&Library, String> {
        match self.made.wait() {
            Ok(made) => Ok(&made.library),
            Err(why) => Err(why.clone()),
        }
    }

    pub fn keeper(&self, tell: impl FnOnce(&Keeper)) {
        if let Some(Ok(made)) = self.made.get() {
            let keeper = made.keeper.lock().unwrap_or_else(PoisonError::into_inner);
            keeper.as_ref().map(tell);
        }
    }

    /// Reading waits while a job is there.
    pub fn job(&self, id: JobId, is_over: bool) {
        let mut busy = self.busy.lock().unwrap_or_else(PoisonError::into_inner);
        let was = busy.is_empty();
        if is_over {
            busy.remove(&id);
        } else {
            busy.insert(id);
        }
        let is_new = was != busy.is_empty();
        drop(busy);
        if is_new {
            self.tell_busy();
        }
    }

    fn tell_busy(&self) {
        let busy = self.busy.lock().unwrap_or_else(PoisonError::into_inner);
        self.keeper(|keeper| keeper.busy(!busy.is_empty()));
    }

    /// Stops reading, and waits until it has stopped.
    pub fn end(&self) {
        if let Some(Ok(made)) = self.made.get() {
            let keeper = made.keeper.lock();
            drop(keeper.unwrap_or_else(PoisonError::into_inner).take());
        }
    }

    /// The page may only ask for files in the folders that somebody has chosen.
    pub fn holds(&self, path: &Path) -> bool {
        self.library().is_ok_and(|library| {
            let all = library.folders().all;
            all.iter().any(|folder| is_below(&folder.path, path))
        })
    }
}

fn is_below(folder: &Path, path: &Path) -> bool {
    // `C:\Notes\..\secret.txt` only looks as if it were in there.
    path.starts_with(folder) && !path.components().any(|part| part == Component::ParentDir)
}

/// Whether its program can only show it, and never run it.
pub fn is_only_shown(path: &Path) -> bool {
    let end = path.extension().unwrap_or_default();
    ONLY_SHOWN.iter().any(|one| end.eq_ignore_ascii_case(one))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_that_could_run_is_opened() {
        for name in ["a.pdf", "Notes.DOCX", "whiteboard.jpg", "chat.txt"] {
            assert!(is_only_shown(Path::new(name)), "{name}");
        }
        for name in [
            "a.js",
            "a.py",
            "a.bat",
            "a.ps1",
            "a.html",
            "a.docm",
            "a.pdf.lnk",
            "Makefile",
            "a.",
        ] {
            assert!(!is_only_shown(Path::new(name)), "{name}");
        }
    }

    #[test]
    fn a_way_out_of_the_folder_is_not_in_it() {
        let notes = Path::new(r"C:\Notes");
        for (path, is_in) in [
            (r"C:\Notes\os\a.pdf", true),
            (r"C:\Notes", true),
            (r"C:\Notes 2\a.pdf", false),
            (r"C:\Notes\..\secret.txt", false),
            (r"C:\Notes\os\..\..\secret.txt", false),
        ] {
            assert_eq!(is_below(notes, Path::new(path)), is_in, "{path}");
        }
    }

    #[test]
    fn it_is_busy_until_the_last_job_is_over() {
        let shelves = Shelves::default();
        let is_busy = || !shelves.busy.lock().map_or(true, |busy| busy.is_empty());
        shelves.job(1, false);
        shelves.job(2, false);
        // Progress of the same job.
        shelves.job(1, false);
        shelves.job(1, true);
        assert!(is_busy());
        shelves.job(2, true);
        assert!(!is_busy());
        // Nobody has opened the index, and that is no reason to wait here for ever.
        shelves.end();
    }
}
