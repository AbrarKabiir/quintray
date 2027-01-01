//! Keeps the index up to date while Quintray is open: when a folder changes, but never in the way of
//! a job, and on battery only if the person allows it. Its thread sleeps while nothing changes.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use super::folders::Folder;
use super::library::{CaughtUp, Library};
use super::photo::Eyes;
use crate::convert::Problem;
use crate::engines::Engines;
use crate::output::PARTIAL;
use crate::pack_list::FOLDERS;
use crate::process::Cancel;
use crate::sys_watch::{Event, Waker, Watcher, is_on_own_drive};

pub use crate::sys_watch::on_battery;

/// Somebody who saves a file saves it in several steps, and often more than one file.
const SETTLE: Duration = Duration::from_secs(2);
/// After its work it rests so many times as long as the work took. So a file that changes all the
/// time never keeps the PC busy.
const REST: u32 = 20;
const LONGEST_REST: Duration = Duration::from_secs(600);
/// Only while work waits for the plug.
const LOOK_AT_PLUG: Duration = Duration::from_secs(20);

/// What it does now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Doing {
    /// The index says what the folders say.
    Nothing(CaughtUp),
    Working {
        done: usize,
        total: usize,
        now: PathBuf,
        with_eyes: bool,
    },
    /// There is work, and it goes on when this is over.
    Waiting(Why),
    /// In words for the person. It tries again at the next change.
    Failed(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// Somebody has pressed "pause".
    Paused,
    /// Somebody converts something, and that comes first.
    Busy,
    Battery,
}

/// What it needs to know.
pub struct Setup {
    pub library: Arc<Library>,
    pub engines: Engines,
    /// Where a person puts more languages for reading photos.
    pub own_languages: Option<PathBuf>,
    pub on_battery: Box<dyn Fn() -> bool + Send>,
    pub on_news: Box<dyn Fn(Doing) + Send>,
    /// Longer waits are for people, and shorter ones for tests.
    pub settle: Duration,
    pub look_at_plug: Duration,
}

impl std::fmt::Debug for Setup {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Setup")
            .field("own_languages", &self.own_languages)
            .finish_non_exhaustive()
    }
}

impl Setup {
    pub fn new(library: Arc<Library>, engines: Engines, own_languages: Option<PathBuf>) -> Self {
        Setup {
            library,
            engines,
            own_languages,
            on_battery: Box::new(on_battery),
            on_news: Box::new(|_| {}),
            settle: SETTLE,
            look_at_plug: LOOK_AT_PLUG,
        }
    }
}

/// What other threads have said.
#[derive(Debug, Default)]
struct Wishes {
    paused: bool,
    busy: bool,
    also_on_battery: bool,
    /// Somebody has added a folder or wants a new look.
    look: bool,
    end: bool,
    /// The folders at the last look, and whether each was there.
    seen: Option<Vec<(Folder, bool)>>,
    /// Stops the work that goes on now.
    running: Option<Cancel>,
}

#[derive(Debug)]
pub struct Keeper {
    library: Arc<Library>,
    wishes: Arc<Mutex<Wishes>>,
    waker: Waker,
    thread: Option<JoinHandle<()>>,
}

impl Keeper {
    /// Starts, and looks at all folders at once.
    pub fn start(setup: Setup) -> std::io::Result<Keeper> {
        let wishes = Arc::new(Mutex::new(Wishes {
            look: true,
            ..Wishes::default()
        }));
        let watcher = Watcher::new()?;
        let waker = watcher.waker();
        let library = Arc::clone(&setup.library);
        let run = Run {
            setup,
            wishes: Arc::clone(&wishes),
            watcher,
            watched: Vec::new(),
            hidden: HashMap::new(),
            anew: false,
            changed: None,
            rest_until: Instant::now(),
            said: None,
        };
        let thread = thread::Builder::new()
            .name("keeps the index".into())
            .spawn(move || run.go())?;
        Ok(Keeper {
            library,
            wishes,
            waker,
            thread: Some(thread),
        })
    }

    fn tell(&self, change: impl FnOnce(&mut Wishes)) {
        let mut wishes = lock(&self.wishes);
        change(&mut wishes);
        // What is stopped here goes on later, from where it was.
        if (wishes.paused || wishes.busy || wishes.look || wishes.end)
            && let Some(running) = wishes.running.take()
        {
            running.cancel();
        }
        drop(wishes);
        self.waker.wake();
    }

    /// Looks at all folders now. For a new folder, a stick that is back, and "look again".
    pub fn look(&self) {
        self.tell(|wishes| wishes.look = true);
    }

    /// Looks only if a folder came, went or is back. Windows does not tell when a searched folder gets
    /// another name, and the command line changes the list too. For when somebody comes back.
    pub fn check(&self) {
        let now = seen(self.library.folders().all);
        let is_new = {
            let wishes = lock(&self.wishes);
            !wishes.look && wishes.seen.as_ref().is_some_and(|seen| *seen != now)
        };
        if is_new {
            self.look();
        }
    }

    pub fn pause(&self, yes: bool) {
        self.tell(|wishes| wishes.paused = yes);
    }

    /// A job runs, or the last one is over.
    pub fn busy(&self, yes: bool) {
        self.tell(|wishes| wishes.busy = yes);
    }

    pub fn also_on_battery(&self, yes: bool) {
        self.tell(|wishes| wishes.also_on_battery = yes);
    }
}

impl Drop for Keeper {
    fn drop(&mut self) {
        self.tell(|wishes| wishes.end = true);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn lock(wishes: &Mutex<Wishes>) -> MutexGuard<'_, Wishes> {
    wishes.lock().unwrap_or_else(PoisonError::into_inner)
}

fn seen(all: Vec<Folder>) -> Vec<(Folder, bool)> {
    let is_there = |folder: Folder| {
        let there = folder.path.exists();
        (folder, there)
    };
    all.into_iter().map(is_there).collect()
}

/// What the thread has.
struct Run {
    setup: Setup,
    wishes: Arc<Mutex<Wishes>>,
    watcher: Watcher,
    /// The folders as they were at the last look.
    watched: Vec<Folder>,
    /// Whether nobody searches in this folder. Windows is asked once for each.
    hidden: HashMap<PathBuf, bool>,
    /// Somebody wants a look, so nothing that was known about the folders counts.
    anew: bool,
    /// When something has changed that is not in the index yet.
    changed: Option<Instant>,
    rest_until: Instant,
    said: Option<Doing>,
}

impl Run {
    fn go(mut self) {
        loop {
            let (why, end) = {
                let mut wishes = lock(&self.wishes);
                if std::mem::take(&mut wishes.look) {
                    // Somebody waits for this, so it does not rest before.
                    let now = Instant::now();
                    self.changed = now.checked_sub(self.setup.settle).or(Some(now));
                    self.rest_until = now;
                    self.anew = true;
                }
                let why = if wishes.paused {
                    Some(Why::Paused)
                } else if wishes.busy {
                    Some(Why::Busy)
                } else if !wishes.also_on_battery
                    && self.changed.is_some()
                    && (self.setup.on_battery)()
                {
                    Some(Why::Battery)
                } else {
                    None
                };
                (why, wishes.end)
            };
            if end {
                return;
            }
            let longest = match (self.changed, why) {
                // Nothing to do. It sleeps until Windows or a person wakes it.
                (None, _) => None,
                (Some(_), Some(why)) => {
                    self.say(Doing::Waiting(why));
                    (why == Why::Battery).then_some(self.setup.look_at_plug)
                }
                (Some(changed), None) => {
                    let start = (changed + self.setup.settle).max(self.rest_until);
                    let wait = start.saturating_duration_since(Instant::now());
                    if wait.is_zero() {
                        self.catch_up();
                        continue;
                    }
                    Some(wait)
                }
            };
            match self.watcher.wait(longest) {
                Ok(Event::Changed(id, paths)) => {
                    if self.changed.is_none() && self.matters(id, &paths) {
                        self.changed = Some(Instant::now());
                    }
                }
                Ok(Event::ChangedMuch(_) | Event::Gone(_)) => {
                    self.hidden.clear();
                    self.changed.get_or_insert_with(Instant::now);
                }
                Ok(Event::Woken | Event::Nothing) => {}
                // Without news from Windows it still does what a person asks for.
                Err(_) => thread::sleep(Duration::from_secs(1)),
            }
        }
    }

    fn say(&mut self, doing: Doing) {
        if self.said.as_ref() != Some(&doing) {
            (self.setup.on_news)(doing.clone());
            self.said = Some(doing);
        }
    }

    fn catch_up(&mut self) {
        let cancel = Cancel::default();
        {
            let mut wishes = lock(&self.wishes);
            if wishes.paused || wishes.busy || wishes.look || wishes.end {
                return;
            }
            wishes.running = Some(cancel.clone());
        }
        // From here on, a new change counts for the next time.
        self.changed = None;
        self.hidden.retain(|_, hidden| *hidden);
        self.watch();
        let start = Instant::now();
        let mut looked_at_plug = Instant::now();
        let Setup {
            library,
            engines,
            own_languages,
            on_battery,
            on_news,
            look_at_plug,
            ..
        } = &self.setup;
        let wishes = &self.wishes;
        let mut last = None;
        let eyes = Eyes {
            languages: library.folders().languages,
            own_languages: own_languages.clone(),
        };
        let result = library.catch_up(engines, &eyes, &cancel, &mut |news| {
            let doing = Doing::Working {
                done: news.done,
                total: news.total,
                now: news.now.to_owned(),
                with_eyes: news.with_eyes,
            };
            on_news(doing.clone());
            last = Some(doing);
            if looked_at_plug.elapsed() > *look_at_plug {
                looked_at_plug = Instant::now();
                if on_battery() && !lock(wishes).also_on_battery {
                    cancel.cancel();
                }
            }
        });
        lock(&self.wishes).running = None;
        if last.is_some() {
            self.said = last;
        }
        self.rest_until = Instant::now() + (start.elapsed() * REST).min(LONGEST_REST);
        match result {
            Ok(caught) => self.say(Doing::Nothing(caught)),
            Err(Problem::Cancelled) => {
                // It goes on where it was as soon as it may.
                let now = Instant::now();
                self.changed = now.checked_sub(self.setup.settle).or(Some(now));
                self.rest_until = now;
            }
            Err(problem) => self.say(Doing::Failed(problem.to_string())),
        }
    }

    /// Watches what is in the list now, and nothing else.
    fn watch(&mut self) {
        let list = self.setup.library.folders().all;
        let anew = std::mem::take(&mut self.anew);
        let ids = self.watcher.ids();
        for id in &ids {
            let was = self.watched.iter().find(|folder| folder.id == *id);
            // Windows goes on with a folder that has another name now, and not with its old place.
            if anew || !list.iter().any(|folder| Some(folder) == was) {
                self.watcher.unwatch(*id);
            }
        }
        let ids = self.watcher.ids();
        for folder in &list {
            if !ids.contains(&folder.id) && is_on_own_drive(&folder.path) {
                let path = if folder.path.is_dir() {
                    Some(folder.path.as_path())
                } else {
                    // Windows only watches folders, so for a single file it is the one around it.
                    folder.path.parent().filter(|_| folder.path.is_file())
                };
                if let Some(path) = path {
                    // A folder that cannot be watched is still read when somebody asks for it.
                    let _ = self.watcher.watch(folder.id, path);
                }
            }
        }
        lock(&self.wishes).seen = Some(seen(list.clone()));
        self.watched = list;
    }

    /// Is one of these paths a file that is searched? Building a program changes thousands that
    /// are not.
    fn matters(&mut self, id: i64, paths: &[PathBuf]) -> bool {
        let Some(folder) = self.watched.iter().find(|folder| folder.id == id) else {
            return true;
        };
        let root = folder.path.clone();
        if !root.is_dir() {
            let name = root.file_name().map(Path::new);
            return paths.iter().any(|path| Some(path.as_path()) == name);
        }
        paths.iter().any(|path| !self.is_left_out(&root, path))
    }

    fn is_left_out(&mut self, root: &Path, inside: &Path) -> bool {
        let mut whole = root.to_owned();
        let count = inside.components().count();
        for (i, part) in inside.components().enumerate() {
            whole.push(part);
            let name = part.as_os_str().to_string_lossy().to_lowercase();
            if name.starts_with('.') || name.ends_with(PARTIAL) {
                return true;
            }
            // The last one can be a file with such a name, or a folder that was just made.
            if FOLDERS.contains(&name.as_str()) {
                return true;
            }
            if i + 1 < count {
                if self.is_hidden(&whole) {
                    return true;
                }
            } else if self.hidden.remove(&whole) == Some(true) {
                // A file in it was changed, and Windows names the folder too. Or somebody shows it
                // again, so Windows is asked anew.
                return self.is_hidden(&whole);
            }
        }
        false
    }

    fn is_hidden(&mut self, folder: &Path) -> bool {
        use std::os::windows::fs::MetadataExt as _;
        const HIDDEN: u32 = 0x2;
        if let Some(known) = self.hidden.get(folder) {
            return *known;
        }
        let about = std::fs::metadata(folder);
        let hidden = about.is_ok_and(|about| about.file_attributes() & HIDDEN != 0);
        self.hidden.insert(folder.to_owned(), hidden);
        hidden
    }
}
