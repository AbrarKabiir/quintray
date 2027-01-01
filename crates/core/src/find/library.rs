//! The folders of a person together with their index. It reads what is new or changed, and takes out
//! what is gone.

use std::collections::{HashMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use super::folders::{self, Folder, FolderError, Folders, lower};
use super::index::{Counted, EyesOn, Index, Known, Note, Piece, Place, Results};
use super::photo::{Eyes, read_photo, read_scans};
use super::read::{Answer, Order, Skip, read};
use super::see::Seen;
use super::walk::{FileSeen, walk};
use crate::convert::Problem;
use crate::engines::Engines;
use crate::output::SaveError;
use crate::process::Cancel;

/// The small program starts once for so many files.
const PORTION: usize = 64;

#[derive(Debug)]
pub struct Library {
    data: PathBuf,
    pub(super) index: Index,
    folders: Mutex<Folders>,
    /// Two at once would only do the same work twice.
    one_at_a_time: Mutex<()>,
}

/// How far it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Progress<'a> {
    /// Counts from 0. Photos and scans come last, because they take the longest.
    pub done: usize,
    pub total: usize,
    pub now: &'a Path,
    /// It reads the words on a photo or a scan.
    pub with_eyes: bool,
}

/// What was done.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CaughtUp {
    /// Opened and read.
    pub read: usize,
    /// Photos and scans whose words were read.
    pub with_eyes: usize,
    /// They are not there any more.
    pub gone: usize,
    /// These folders are not there now. What is known of them stays.
    pub missing: Vec<i64>,
    /// There are too many files in these.
    pub too_large: Vec<i64>,
}

impl Library {
    pub fn open(data: &Path) -> io::Result<Library> {
        let index = Index::open(data)?;
        let folders = Folders::load(data);
        // When the list was lost or somebody has changed it, the words of the others go too.
        let ids: Vec<i64> = folders.all.iter().map(|folder| folder.id).collect();
        index.only_folders(&ids).map_err(io::Error::other)?;
        Ok(Library {
            index,
            folders: Mutex::new(folders),
            data: data.to_owned(),
            one_at_a_time: Mutex::default(),
        })
    }

    pub fn folders(&self) -> Folders {
        self.list().clone()
    }

    /// The one with this path.
    pub fn folder_at(&self, path: &Path) -> Option<Folder> {
        let list = self.list();
        let mut all = list.all.iter();
        all.find(|folder| folders::is_same(&folder.path, path))
            .cloned()
    }

    /// The window and the command line may both change the list, so it is read each time. That takes
    /// less than the thousandth part of a second.
    fn list(&self) -> MutexGuard<'_, Folders> {
        let mut list = self.folders.lock().unwrap_or_else(PoisonError::into_inner);
        match Folders::saved(&self.data) {
            Ok(saved) => *list = saved,
            // Somebody has forgotten everything.
            Err(error) if error.kind() == io::ErrorKind::NotFound => *list = Folders::default(),
            // It cannot be read at this moment, so what is known counts.
            Err(_) => {}
        }
        list
    }

    /// Changes the list and keeps it. When it cannot be kept, nothing changes.
    fn change<T>(
        &self,
        change: impl FnOnce(&mut Folders) -> Result<T, FolderError>,
    ) -> Result<T, FolderError> {
        let mut list = self.list();
        let mut new = list.clone();
        let answer = change(&mut new)?;
        new.save(&self.data)?;
        *list = new;
        Ok(answer)
    }

    /// Nothing is read yet. That is for `catch_up`.
    pub fn add(&self, path: &Path) -> Result<Folder, FolderError> {
        self.change(|list| list.add(path))
    }

    /// Its words are gone from the drive at once.
    pub fn remove(&self, id: i64) -> Result<(), FolderError> {
        self.change(|list| {
            list.all.retain(|folder| folder.id != id);
            Ok(())
        })?;
        self.index.remove_folder(id).map_err(io::Error::other)?;
        Ok(())
    }

    pub fn read_photos(&self, id: i64, yes: bool) -> Result<(), FolderError> {
        self.change(|list| {
            let folder = list.all.iter_mut().find(|folder| folder.id == id);
            folder.ok_or(FolderError::NotThere)?.photos = yes;
            Ok(())
        })
    }

    /// The answer to "is 3/4 in March or in April?". It counts for every chat that leaves it open.
    pub fn day_comes_first(&self, yes: bool) -> Result<(), FolderError> {
        let before = self.folders().day_first;
        self.change(|list| {
            list.day_first = Some(yes);
            Ok(())
        })?;
        if before != Some(yes) {
            self.index.read_chats_again().map_err(io::Error::other)?;
        }
        Ok(())
    }

    /// What the photos and scans are written in. They are read again when that changes.
    pub fn photos_are_in(&self, languages: &[String]) -> Result<(), FolderError> {
        let before = self.folders().languages;
        if languages.is_empty() || before == languages {
            return Ok(());
        }
        self.change(|list| {
            list.languages = languages.to_vec();
            Ok(())
        })?;
        self.index.read_photos_again().map_err(io::Error::other)?;
        Ok(())
    }

    /// Nothing about any file stays on this PC, and no folder is searched any more.
    pub fn forget(&self) -> io::Result<()> {
        // First the list, or what is forgotten would be read in again.
        let mut list = self.list();
        match std::fs::remove_file(self.data.join(folders::NAME)) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => *list = Folders::default(),
        }
        self.index.forget()
    }

    /// Writes a file down, unless somebody has removed its folder while it was read.
    fn put(&self, file: &Known, pieces: &[Piece]) -> Result<(), Problem> {
        let list = self.list();
        if list.all.iter().any(|folder| folder.id == file.root) {
            self.index.put(file, pieces).map_err(trouble)?;
        }
        Ok(())
    }

    pub fn search(&self, asked: &str, most: usize) -> Result<Results, Problem> {
        self.index.search(asked, most).map_err(trouble)
    }

    /// The words around a place that was found. `None` when the index does not know it any more.
    pub fn see(&self, path: &Path, place: &Place, asked: &str) -> Result<Option<Seen>, Problem> {
        self.index.see(path, place, asked).map_err(trouble)
    }

    pub fn count(&self, folder: i64) -> Result<Counted, Problem> {
        self.index.count(folder).map_err(trouble)
    }

    /// The files whose words are not found, and why. A video is no surprise, so it is not named.
    pub fn skipped(&self, folder: i64) -> Result<Vec<(PathBuf, Skip)>, Problem> {
        self.index.skipped(folder).map_err(trouble)
    }

    /// Makes the index say what the folders say. It can be stopped at any time, and goes on there.
    pub fn catch_up(
        &self,
        engines: &Engines,
        eyes: &Eyes,
        cancel: &Cancel,
        on_news: &mut dyn FnMut(&Progress),
    ) -> Result<CaughtUp, Problem> {
        let _one = self
            .one_at_a_time
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let list = self.folders();
        let mut caught = CaughtUp::default();
        let work = self.compare(&list, cancel, &mut caught)?;
        let mut run = Run {
            library: self,
            engines,
            eyes,
            cancel,
            day_first: list.day_first,
            total: work.read.len() + work.with_eyes.len(),
            done: 0,
            caught,
            with_eyes: work.with_eyes,
            on_news,
        };
        for portion in work.read.chunks(PORTION) {
            run.read(portion)?;
        }
        for todo in std::mem::take(&mut run.with_eyes) {
            run.look(&todo)?;
        }
        Ok(run.caught)
    }

    /// Looks at size and time of every file, and opens none.
    fn compare(
        &self,
        list: &Folders,
        cancel: &Cancel,
        caught: &mut CaughtUp,
    ) -> Result<Work, Problem> {
        let mut known = self.index.known().map_err(trouble)?;
        let roots: HashSet<PathBuf> = list.all.iter().map(|folder| lower(&folder.path)).collect();
        let mut work = Work::default();
        let mut closed = Vec::new();
        let mut moved = Vec::new();
        for folder in &list.all {
            let walked = match walk(&folder.path, &roots, cancel) {
                Ok(Some(walked)) => walked,
                Ok(None) => {
                    caught.missing.push(folder.id);
                    known.retain(|_, file| file.root != folder.id);
                    continue;
                }
                Err(Problem::TooManyToSearch) => {
                    caught.too_large.push(folder.id);
                    known.retain(|_, file| file.root != folder.id);
                    continue;
                }
                Err(other) => return Err(other),
            };
            closed.extend(walked.closed);
            for seen in walked.files {
                let before = known.remove(&seen.path);
                let todo = Todo {
                    photos: folder.photos,
                    root: folder.id,
                    // Without it, the small program reads the file even if it is the same.
                    hash: before.as_ref().and_then(|file| file.hash),
                    seen,
                };
                let Some(before) = before else {
                    work.read.push(todo);
                    continue;
                };
                if before.root != folder.id {
                    moved.push((before.path.clone(), folder.id));
                }
                match next(&before, &todo) {
                    Next::Nothing => {}
                    Next::Read => work.read.push(todo),
                    Next::ReadAnew => work.read.push(Todo { hash: None, ..todo }),
                    Next::Look => work.with_eyes.push(todo),
                }
            }
        }
        // What nobody has seen is gone, unless it is in a folder that did not open.
        let gone: Vec<PathBuf> = known
            .into_keys()
            .filter(|path| !closed.iter().any(|closed| path.starts_with(closed)))
            .collect();
        caught.gone = gone.len();
        self.index.tidy(&gone, &moved).map_err(trouble)?;
        // What somebody has changed today is what they are looking for.
        let newest = |todo: &Todo| std::cmp::Reverse(todo.seen.changed);
        work.read.sort_by_key(newest);
        work.with_eyes.sort_by_key(newest);
        Ok(work)
    }
}

/// A file that needs a look.
#[derive(Debug, Clone)]
struct Todo {
    root: i64,
    /// Whether this folder wants the words on photos.
    photos: bool,
    seen: FileSeen,
    hash: Option<[u8; 32]>,
}

#[derive(Debug, Default)]
struct Work {
    read: Vec<Todo>,
    with_eyes: Vec<Todo>,
}

enum Next {
    Nothing,
    /// If its content is still the same, that is enough.
    Read,
    ReadAnew,
    /// Only the photos in it are missing.
    Look,
}

/// What a file needs that was known before.
fn next(before: &Known, todo: &Todo) -> Next {
    let seen = &todo.seen;
    if before.bytes != seen.bytes || before.changed != seen.changed {
        return Next::Read;
    }
    match &before.note.skip {
        // It was only in the cloud, and somebody has opened it since.
        Some(Skip::InCloud) if !seen.in_cloud => return Next::ReadAnew,
        // Another program had it open. Perhaps it is free now.
        Some(Skip::Unreadable(_)) => return Next::ReadAnew,
        _ => {}
    }
    match before.note.eyes {
        EyesOn::Waiting if todo.photos => Next::Look,
        EyesOn::Done if !todo.photos => Next::ReadAnew,
        _ if before.note.read_again => Next::ReadAnew,
        _ => Next::Nothing,
    }
}

/// One time of catching up.
struct Run<'a> {
    library: &'a Library,
    engines: &'a Engines,
    eyes: &'a Eyes,
    cancel: &'a Cancel,
    day_first: Option<bool>,
    total: usize,
    done: usize,
    caught: CaughtUp,
    with_eyes: Vec<Todo>,
    on_news: &'a mut dyn FnMut(&Progress),
}

impl Run<'_> {
    fn say(&mut self, now: &Path, with_eyes: bool) {
        (self.on_news)(&Progress {
            done: self.done,
            total: self.total,
            now,
            with_eyes,
        });
    }

    fn read(&mut self, portion: &[Todo]) -> Result<(), Problem> {
        let (closed, here): (Vec<&Todo>, Vec<&Todo>) = portion
            .iter()
            .partition(|todo| todo.seen.in_cloud || todo.seen.odd_name);
        for todo in closed {
            // Not even opened. Windows would fetch the one, and open something else for the other.
            let why = if todo.seen.odd_name {
                Skip::OddName
            } else {
                Skip::InCloud
            };
            self.keep(todo, Answer::Skipped(why))?;
        }
        let orders: Vec<Order> = here
            .iter()
            .map(|todo| Order {
                path: todo.seen.path.clone(),
                known: todo.hash,
                day_first: self.day_first,
            })
            .collect();
        if let Some(first) = here.first() {
            self.say(&first.seen.path, false);
        }
        let mut trouble = None;
        let (engines, cancel) = (self.engines, self.cancel);
        read(engines, &orders, cancel, &mut |i, answer| {
            if trouble.is_none() {
                trouble = self.keep(here[i], answer).err();
            }
        })?;
        trouble.map_or(Ok(()), Err)
    }

    /// Writes down at once what became of a file. So nothing is lost when it is stopped.
    fn keep(&mut self, todo: &Todo, answer: Answer) -> Result<(), Problem> {
        let index = &self.library.index;
        let mut note = Note::default();
        let (hash, pieces) = match answer {
            Answer::Same => {
                index
                    .same(&todo.seen.path, todo.seen.bytes, todo.seen.changed)
                    .map_err(trouble)?;
                self.done += 1;
                self.say(&todo.seen.path, false);
                return Ok(());
            }
            Answer::Read(found) => {
                note.day_or_month = found.day_or_month;
                if !found.scans.is_empty() {
                    note.eyes = EyesOn::Waiting;
                }
                (Some(found.hash), found.pieces)
            }
            Answer::Photo(hash) => {
                note.eyes = EyesOn::Waiting;
                (Some(hash), Vec::new())
            }
            Answer::Skipped(skip) => {
                note.skip = Some(skip);
                (None, Vec::new())
            }
        };
        let is_waiting = note.eyes == EyesOn::Waiting;
        self.library.put(&known(todo, hash, note), &pieces)?;
        if is_waiting && todo.photos {
            self.with_eyes.push(Todo {
                hash,
                ..todo.clone()
            });
            self.total += 1;
        }
        self.caught.read += 1;
        self.done += 1;
        self.say(&todo.seen.path, false);
        Ok(())
    }

    /// Reads the words on a photo, or on the pages of a PDF that are photos.
    fn look(&mut self, todo: &Todo) -> Result<(), Problem> {
        if self.cancel.is_cancelled() {
            return Err(Problem::Cancelled);
        }
        let path = &todo.seen.path;
        self.say(path, true);
        let index = &self.library.index;
        let mut note = Note {
            eyes: EyesOn::Done,
            ..Note::default()
        };
        // The same photo in two folders is read once.
        let copy = match todo.hash {
            Some(hash) => index.pieces_of(hash).map_err(trouble)?,
            None => None,
        };
        let pieces = if let Some(pieces) = copy {
            if pieces.is_empty() {
                note.skip = Some(Skip::NoWords);
            }
            pieces
        } else {
            let mut answer = None;
            read(
                self.engines,
                &[Order::new(path)],
                self.cancel,
                &mut |_, new| answer = Some(new),
            )?;
            self.caught.with_eyes += 1;
            match answer {
                Some(Answer::Photo(_)) => {
                    match read_photo(self.engines, path, self.eyes, self.cancel)? {
                        Ok(pieces) => pieces,
                        Err(skip) => {
                            note.skip = Some(skip);
                            Vec::new()
                        }
                    }
                }
                Some(Answer::Read(found)) => {
                    let mut pieces = found.pieces;
                    read_scans(
                        self.engines,
                        path,
                        &found.scans,
                        self.eyes,
                        self.cancel,
                        &mut |piece| pieces.push(piece),
                    )?;
                    if pieces.is_empty() {
                        note.skip = Some(Skip::NoWords);
                    }
                    pieces
                }
                Some(Answer::Skipped(skip)) => {
                    note.skip = Some(skip);
                    Vec::new()
                }
                Some(Answer::Same) | None => Vec::new(),
            }
        };
        self.library.put(&known(todo, todo.hash, note), &pieces)?;
        self.done += 1;
        self.say(path, true);
        Ok(())
    }
}

fn known(todo: &Todo, hash: Option<[u8; 32]>, note: Note) -> Known {
    Known {
        root: todo.root,
        path: todo.seen.path.clone(),
        bytes: todo.seen.bytes,
        changed: todo.seen.changed,
        hash,
        note,
    }
}

pub(super) fn trouble(error: rusqlite::Error) -> Problem {
    if error.sqlite_error_code() == Some(rusqlite::ErrorCode::DiskFull) {
        return Problem::Save(SaveError::Full);
    }
    Problem::Windows(io::Error::other(error))
}

/// All that is known, by its path.
pub(crate) type AllKnown = HashMap<PathBuf, Known>;
