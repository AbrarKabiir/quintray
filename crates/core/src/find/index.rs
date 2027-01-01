//! The index: every word of every file, and where it stands. It is a file of its own in the data
//! folder. Nothing in it is worth saving, because all of it can be read from the files again.

use std::borrow::Cow;
use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde::{Deserialize, Serialize};

use super::ask::{Part, Question, Term, cut_out};
use super::library::AllKnown;
use super::read::Skip;
use super::see::{Seen, mark_up};
use super::words::words;

/// The file in the data folder.
const NAME: &str = "search.db";
/// Raised whenever words are cut in another way or the tables change. An older index is made again.
const VERSION: i64 = 1;
/// So many of the best places are looked at to find the best files.
const LOOKED_AT: usize = 400;
/// How often it looks for more when a few files have taken all these places.
const ROUNDS: usize = 5;
/// How many places of one file are named.
const OTHERS: usize = 20;

type Sql<T> = rusqlite::Result<T>;

/// Where a piece of text stands in its file.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Place {
    /// The file itself has this name.
    Name,
    /// In a file without places, such as a short note.
    Whole,
    Page(u32),
    Slide(u32),
    /// What the speaker wants to say about a slide.
    Notes(u32),
    /// In the index, where a piece begins. In a result, where the words stand.
    Line(u32),
    /// Below this heading.
    Heading(String),
    /// The same as for lines.
    Paragraph(u32),
    /// A day in a chat, as in 2026-03-12.
    Day(String),
    /// In a recording, in seconds from its start.
    Second(u32),
    /// Only in the index: the second at which each line of the piece begins.
    Seconds(Vec<u32>),
}

impl Place {
    /// "page 18", as it stands behind the name of a file.
    pub fn in_words(&self) -> String {
        match self {
            Place::Name => "its name".into(),
            Place::Whole => String::new(),
            Place::Page(n) => format!("page {n}"),
            Place::Slide(n) => format!("slide {n}"),
            Place::Notes(n) => format!("notes of slide {n}"),
            Place::Line(n) => format!("line {n}"),
            Place::Heading(text) => format!("below \u{201c}{text}\u{201d}"),
            Place::Paragraph(n) => format!("paragraph {n}"),
            Place::Day(day) => day_in_words(day).unwrap_or_else(|| day.clone()),
            Place::Second(n) => clock(*n),
            Place::Seconds(all) => clock(all.first().copied().unwrap_or_default()),
        }
    }

    /// For the database: what it is, a number and a text.
    fn split(&self) -> (i64, u32, Cow<'_, str>) {
        let (is_a, number, name) = match self {
            Place::Name => (0, 0, ""),
            Place::Whole => (1, 0, ""),
            Place::Page(n) => (2, *n, ""),
            Place::Slide(n) => (3, *n, ""),
            Place::Notes(n) => (4, *n, ""),
            Place::Line(n) => (5, *n, ""),
            Place::Heading(text) => (6, 0, text.as_str()),
            Place::Paragraph(n) => (7, *n, ""),
            Place::Day(text) => (8, 0, text.as_str()),
            Place::Second(n) => (9, *n, ""),
            Place::Seconds(all) => {
                let all: Vec<String> = all.iter().map(u32::to_string).collect();
                return (10, 0, all.join(" ").into());
            }
        };
        (is_a, number, name.into())
    }

    fn join(is: i64, number: u32, text: String) -> Place {
        match is {
            0 => Place::Name,
            2 => Place::Page(number),
            3 => Place::Slide(number),
            4 => Place::Notes(number),
            5 => Place::Line(number),
            6 => Place::Heading(text),
            7 => Place::Paragraph(number),
            8 => Place::Day(text),
            9 => Place::Second(number),
            10 => Place::Seconds(text.split(' ').filter_map(|n| n.parse().ok()).collect()),
            _ => Place::Whole,
        }
    }
}

/// "12 March 2026", in the order that nobody can mix up.
fn day_in_words(day: &str) -> Option<String> {
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let mut parts = day.split('-');
    let (year, month, day) = (parts.next()?, parts.next()?, parts.next()?);
    let month = MONTHS.get(month.parse::<usize>().ok()?.checked_sub(1)?)?;
    Some(format!("{} {month} {year}", day.trim_start_matches('0')))
}

/// "1:02:03", and "2:03" in the first hour.
fn clock(seconds: u32) -> String {
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

/// A stretch of text that is shown as one: a page, a slide, some lines.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Piece {
    pub place: Place,
    pub text: String,
}

/// What Quintray knew about a file when it read it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Known {
    /// The folder of the person that it was found in.
    pub root: i64,
    pub path: PathBuf,
    pub bytes: u64,
    /// In the units of Windows.
    pub changed: i64,
    /// `None` when it was not read.
    pub hash: Option<[u8; 32]>,
    pub note: Note,
}

/// What else has to be remembered about a file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Note {
    /// Why its words are not found.
    pub skip: Option<Skip>,
    pub eyes: EyesOn,
    /// A chat that leaves open whether 3/4 is in March or in April.
    pub day_or_month: bool,
    /// Something was decided since, so that the same file gives another answer.
    pub read_again: bool,
}

/// Whether there are photos in a file, or it is one.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum EyesOn {
    #[default]
    Nothing,
    /// Their words are not read.
    Waiting,
    Done,
}

/// What the index holds of one folder.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counted {
    /// With words that can be found.
    pub files: u32,
    /// Something is wrong with them, or they are too large.
    pub skipped: u32,
    /// With photos that nobody has read.
    pub photos: u32,
    /// Chats that leave open whether 3/4 is in March or in April.
    pub day_or_month: u32,
}

/// A file with what was asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    pub path: PathBuf,
    pub place: Place,
    pub snippet: Vec<Part>,
    /// More places in the same file, the best first.
    pub others: Vec<Other>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Other {
    pub place: Place,
    pub snippet: Vec<Part>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Results {
    pub hits: Vec<Hit>,
    /// There are more files than were asked for.
    pub more: bool,
    /// When nothing was found: the same question with words that are there.
    pub instead: Option<String>,
    /// When every word is there, but never all of them on one page: in how many files each is.
    pub alone: Vec<(String, u32)>,
}

#[derive(Debug)]
pub struct Index {
    path: PathBuf,
    /// One writes and one reads, so a search never waits for a file that is being read in.
    writer: Mutex<Connection>,
    reader: Mutex<Connection>,
}

impl Index {
    /// Opens the index, or makes an empty one when there is none that can be used.
    pub fn open(data: &Path) -> io::Result<Index> {
        fs::create_dir_all(data)?;
        let path = data.join(NAME);
        let (writer, reader) = connect(&path).or_else(|_| {
            erase(&path)?;
            connect(&path).map_err(io::Error::other)
        })?;
        Ok(Index {
            path,
            writer: Mutex::new(writer),
            reader: Mutex::new(reader),
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Writes a file down. What was known about it before is gone.
    pub fn put(&self, file: &Known, pieces: &[Piece]) -> Sql<()> {
        let mut db = lock(&self.writer);
        let work = db.transaction()?;
        take_out(&work, &file.path)?;
        work.prepare_cached(
            "INSERT INTO files (root, path, bytes, changed, hash, skip, eyes, day_or_month)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        )?
        .execute(params![
            file.root,
            text(&file.path),
            i64::try_from(file.bytes).unwrap_or(i64::MAX),
            file.changed,
            file.hash,
            file.note.skip.as_ref().map(as_text),
            file.note.eyes as i64,
            file.note.day_or_month,
        ])?;
        let id = work.last_insert_rowid();
        let name = file.path.file_name().unwrap_or_default().to_string_lossy();
        add(&work, id, &Place::Name, &name)?;
        for piece in pieces {
            add(&work, id, &piece.place, &piece.text)?;
        }
        work.commit()
    }

    pub fn remove(&self, path: &Path) -> Sql<()> {
        let mut db = lock(&self.writer);
        let work = db.transaction()?;
        take_out(&work, path)?;
        work.commit()
    }

    /// The file was saved again, but nothing in it has changed.
    pub fn same(&self, path: &Path, bytes: u64, changed: i64) -> Sql<()> {
        lock(&self.writer)
            .prepare_cached("UPDATE files SET bytes = ?2, changed = ?3 WHERE path = ?1")?
            .execute(params![
                text(path),
                i64::try_from(bytes).unwrap_or(i64::MAX),
                changed
            ])?;
        Ok(())
    }

    /// Everything that is known, without the words.
    pub(crate) fn known(&self) -> Sql<AllKnown> {
        let db = lock(&self.reader);
        let mut all = db.prepare_cached(
            "SELECT root, path, bytes, changed, hash, skip, eyes, day_or_month, read_again
             FROM files",
        )?;
        let files = all.query_map([], |row| {
            let skip: Option<String> = row.get(5)?;
            let bytes: i64 = row.get(2)?;
            let path = PathBuf::from(row.get::<_, String>(1)?);
            Ok(Known {
                root: row.get(0)?,
                path,
                bytes: u64::try_from(bytes).unwrap_or(0),
                changed: row.get(3)?,
                hash: row.get(4)?,
                note: Note {
                    skip: skip.map(|skip| from_text(&skip)),
                    eyes: match row.get(6)? {
                        0 => EyesOn::Nothing,
                        1 => EyesOn::Waiting,
                        _ => EyesOn::Done,
                    },
                    day_or_month: row.get(7)?,
                    read_again: row.get(8)?,
                },
            })
        })?;
        files
            .map(|file| file.map(|file| (file.path.clone(), file)))
            .collect()
    }

    /// Takes out what is gone, and writes down which files belong to another folder now.
    pub(crate) fn tidy(&self, gone: &[PathBuf], moved: &[(PathBuf, i64)]) -> Sql<()> {
        if gone.is_empty() && moved.is_empty() {
            return Ok(());
        }
        let mut db = lock(&self.writer);
        let work = db.transaction()?;
        for path in gone {
            take_out(&work, path)?;
        }
        for (path, root) in moved {
            work.prepare_cached("UPDATE files SET root = ?2 WHERE path = ?1")?
                .execute(params![text(path), root])?;
        }
        work.commit()
    }

    /// Takes a folder out so that none of its words stays on the drive.
    pub(crate) fn remove_folder(&self, root: i64) -> Sql<()> {
        let mut db = lock(&self.writer);
        let work = db.transaction()?;
        // SQLite only writes down that words have gone. It has to pack them anew to forget them.
        work.execute_batch(&format!(
            "DELETE FROM words WHERE rowid IN
                 (SELECT id FROM pieces WHERE file IN (SELECT id FROM files WHERE root = {root}));
             DELETE FROM pieces WHERE file IN (SELECT id FROM files WHERE root = {root});
             DELETE FROM files WHERE root = {root};
             INSERT INTO words (words) VALUES ('optimize');"
        ))?;
        work.commit()?;
        db.execute_batch("VACUUM; PRAGMA wal_checkpoint(TRUNCATE);")
    }

    /// Takes out what belongs to none of these.
    pub(crate) fn only_folders(&self, ids: &[i64]) -> Sql<()> {
        let roots: Vec<i64> = lock(&self.reader)
            .prepare_cached("SELECT DISTINCT root FROM files")?
            .query_map([], |row| row.get(0))?
            .collect::<Sql<_>>()?;
        for root in roots.iter().filter(|root| !ids.contains(root)) {
            self.remove_folder(*root)?;
        }
        Ok(())
    }

    pub(crate) fn read_chats_again(&self) -> Sql<()> {
        lock(&self.writer)
            .execute("UPDATE files SET read_again = 1 WHERE day_or_month", [])
            .map(drop)
    }

    /// Photos and scans, in other languages than before.
    pub(crate) fn read_photos_again(&self) -> Sql<()> {
        lock(&self.writer)
            .execute("UPDATE files SET read_again = 1 WHERE eyes = 2", [])
            .map(drop)
    }

    /// `None` when the file is not known, or was not read.
    pub(crate) fn hash_of(&self, path: &Path) -> Sql<Option<[u8; 32]>> {
        let hash = lock(&self.reader)
            .prepare_cached("SELECT hash FROM files WHERE path = ?1")?
            .query_row([text(path)], |row| row.get(0))
            .optional()?;
        Ok(hash.flatten())
    }

    /// Every file with this content.
    pub(crate) fn with_hash(&self, hash: [u8; 32]) -> Sql<Vec<PathBuf>> {
        lock(&self.reader)
            .prepare_cached("SELECT path FROM files WHERE hash = ?1 ORDER BY path")?
            .query_map([hash], |row| Ok(row.get::<_, String>(0)?.into()))?
            .collect()
    }

    /// Every file with this name, in whatever folder.
    pub(crate) fn named(&self, name: &str) -> Sql<Vec<PathBuf>> {
        let name = name.to_lowercase();
        let db = lock(&self.reader);
        let mut query = db.prepare_cached("SELECT path FROM files")?;
        let mut paths = Vec::new();
        for path in query.query_map([], |row| row.get::<_, String>(0))? {
            let path = PathBuf::from(path?);
            let is_it = |found: &std::ffi::OsStr| found.to_string_lossy().to_lowercase() == name;
            if path.file_name().is_some_and(is_it) {
                paths.push(path);
            }
        }
        Ok(paths)
    }

    /// The words of a file with the same content whose photos were read.
    pub(crate) fn pieces_of(&self, hash: [u8; 32]) -> Sql<Option<Vec<Piece>>> {
        let db = lock(&self.reader);
        let file: Option<i64> = db
            .prepare_cached(
                "SELECT id FROM files WHERE hash = ?1 AND eyes = 2 AND NOT read_again LIMIT 1",
            )?
            .query_row([hash], |row| row.get(0))
            .optional()?;
        let Some(file) = file else {
            return Ok(None);
        };
        db.prepare_cached(
            "SELECT is_a, number, name, text FROM pieces WHERE file = ?1 AND is_a > 0 ORDER BY id",
        )?
        .query_map([file], |row| {
            Ok(Piece {
                place: Place::join(row.get(0)?, row.get(1)?, row.get(2)?),
                text: row.get(3)?,
            })
        })?
        .collect::<Sql<Vec<_>>>()
        .map(Some)
    }

    pub(crate) fn count(&self, root: i64) -> Sql<Counted> {
        lock(&self.reader)
            .prepare_cached(
                "SELECT count(*) FILTER (WHERE skip IS NULL AND (eyes <> 1 OR EXISTS
                            (SELECT 1 FROM pieces WHERE file = files.id AND is_a > 0))),
                        count(*) FILTER (WHERE skip NOT IN (?2, ?3)),
                        count(*) FILTER (WHERE eyes = 1),
                        count(*) FILTER (WHERE day_or_month)
                 FROM files WHERE root = ?1",
            )?
            .query_row(
                params![root, as_text(&Skip::OtherKind), as_text(&Skip::NoWords)],
                |row| {
                    Ok(Counted {
                        files: row.get(0)?,
                        skipped: row.get(1)?,
                        photos: row.get(2)?,
                        day_or_month: row.get(3)?,
                    })
                },
            )
    }

    pub(crate) fn skipped(&self, root: i64) -> Sql<Vec<(PathBuf, Skip)>> {
        lock(&self.reader)
            .prepare_cached(
                "SELECT path, skip FROM files
                 WHERE root = ?1 AND skip NOT IN (?2, ?3) ORDER BY path",
            )?
            .query_map(
                params![root, as_text(&Skip::OtherKind), as_text(&Skip::NoWords)],
                |row| {
                    let (path, skip): (String, String) = (row.get(0)?, row.get(1)?);
                    Ok((path.into(), from_text(&skip)))
                },
            )?
            .collect()
    }

    /// Throws the whole index away, also from the drive.
    pub fn forget(&self) -> io::Result<()> {
        // Always in this order, so that nobody waits for the other.
        let mut writer = lock(&self.writer);
        let mut reader = lock(&self.reader);
        // The files can only go once nobody has them open.
        for db in [&mut *reader, &mut *writer] {
            let nothing = Connection::open_in_memory().map_err(io::Error::other)?;
            drop(std::mem::replace(db, nothing));
        }
        // Another program may have it open, such as Quintray's window. Then all of it is taken out,
        // and the empty file stays.
        let is_gone = erase(&self.path).is_ok();
        (*writer, *reader) = connect(&self.path).map_err(io::Error::other)?;
        if !is_gone {
            take_all_out(&mut writer).map_err(io::Error::other)?;
        }
        Ok(())
    }

    /// The best `most` files. An empty question has no answer.
    pub fn search(&self, asked: &str, most: usize) -> Sql<Results> {
        let question = Question::read(asked);
        if question.is_empty() {
            return Ok(Results::default());
        }
        let db = lock(&self.reader);
        let mut results = Results::default();
        let mut place_of: HashMap<i64, usize> = HashMap::new();
        for _ in 0..ROUNDS {
            // One long file can have all the best places. So the next round is without the files that
            // are found already.
            let files: Vec<i64> = place_of.keys().copied().collect();
            let found = best(&db, &question.for_sqlite(), &files)?;
            let is_all = found.len() < LOOKED_AT;
            gather(&db, &question, found, most, &mut place_of, &mut results)?;
            if is_all || results.more {
                break;
            }
        }
        if results.hits.is_empty() {
            (results.instead, results.alone) = why_nothing(&db, &question)?;
        }
        Ok(results)
    }

    /// The words around a place that `search` has given.
    pub(crate) fn see(&self, path: &Path, place: &Place, asked: &str) -> Sql<Option<Seen>> {
        let question = Question::read(asked);
        let db = lock(&self.reader);
        let mut all = db.prepare_cached(
            "SELECT pieces.id, is_a, number, name FROM pieces JOIN files ON files.id = file
             WHERE path = ?1 AND is_a > 0 ORDER BY pieces.id",
        )?;
        let all = all
            .query_map([text(path)], |row| {
                Ok((
                    row.get(0)?,
                    Place::join(row.get(1)?, row.get(2)?, row.get(3)?),
                ))
            })?
            .collect::<Sql<Vec<(i64, Place)>>>()?;
        let read = |at: usize| -> Sql<String> {
            db.prepare_cached("SELECT text FROM pieces WHERE id = ?1")?
                .query_row([all[at].0], |row| row.get(0))
        };
        // A long day of a chat is several pieces with the same name.
        let mut best: Option<(usize, usize, String)> = None;
        for at in fitting(&all, place) {
            let text = read(at)?;
            let marks = question.marks(&text).len();
            if best.as_ref().is_none_or(|(most, ..)| marks > *most) {
                best = Some((marks, at, text));
            }
        }
        let Some((_, at, text)) = best else {
            return Ok(None);
        };
        let found = cut_out(&text, &question).1;
        let has_neighbours = !matches!(
            place,
            Place::Name | Place::Whole | Place::Page(_) | Place::Slide(_) | Place::Notes(_)
        );
        let from = at.saturating_sub(usize::from(has_neighbours));
        let to = (at + usize::from(has_neighbours)).min(all.len() - 1);
        let mut around = String::new();
        let mut start = 0;
        for one in from..=to {
            if !around.is_empty() && !around.ends_with('\n') {
                around.push('\n');
            }
            if one == at {
                start = around.len();
                around.push_str(&text);
            } else {
                around.push_str(&read(one)?);
            }
        }
        let (parts, first) = mark_up(&around, &question, start + found);
        Ok(Some(Seen {
            parts,
            first,
            starts_later: has_neighbours && from > 0,
            goes_on: has_neighbours && to + 1 < all.len(),
        }))
    }
}

/// Which pieces of a file this place can be in.
fn fitting(all: &[(i64, Place)], place: &Place) -> Vec<usize> {
    // A result names the very line, and a piece only its first one.
    let begins = |stored: &Place| match (stored, place) {
        (Place::Line(first), Place::Line(n)) | (Place::Paragraph(first), Place::Paragraph(n)) => {
            first <= n
        }
        _ => false,
    };
    let is_here = |stored: &Place| match (stored, place) {
        (Place::Seconds(all), Place::Second(n)) => all.contains(n),
        _ => stored == place,
    };
    match place {
        // Its name was found, so its beginning is shown.
        Place::Name => (0..all.len().min(1)).collect(),
        Place::Line(_) | Place::Paragraph(_) => {
            let last = all.iter().rposition(|(_, stored)| begins(stored));
            last.into_iter().collect()
        }
        _ => (0..all.len()).filter(|&at| is_here(&all[at].1)).collect(),
    }
}

/// Another thread that has panicked leaves no half-written row, because SQLite rolls it back.
fn lock(db: &Mutex<Connection>) -> MutexGuard<'_, Connection> {
    db.lock().unwrap_or_else(PoisonError::into_inner)
}

fn as_text(skip: &Skip) -> String {
    serde_json::to_string(skip).unwrap_or_default()
}

fn from_text(skip: &str) -> Skip {
    serde_json::from_str(skip).unwrap_or(Skip::OtherKind)
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn connect(path: &Path) -> Sql<(Connection, Connection)> {
    let mut writer = Connection::open(path)?;
    // Readers go on while somebody writes. After a power cut the last files may be missing, and
    // then they are read in again.
    writer.pragma_update(None, "journal_mode", "WAL")?;
    writer.pragma_update(None, "synchronous", "NORMAL")?;
    writer.pragma_update(None, "secure_delete", "ON")?;
    // The window and the command line may both be at work.
    writer.busy_timeout(Duration::from_secs(10))?;
    // SQLite waits only for the right to begin. Somebody who has read already and then wants to write
    // is sent away at once, so every change asks for the right to write before it reads.
    writer.set_transaction_behavior(TransactionBehavior::Immediate);
    let version: i64 = writer.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    if version != VERSION {
        let tables: i64 =
            writer.query_row("SELECT count(*) FROM sqlite_schema", [], |row| row.get(0))?;
        if tables > 0 {
            // From another Quintray. The caller makes a new one.
            return Err(rusqlite::Error::InvalidQuery);
        }
        // `words` holds only the words, and `pieces` the text. Each word is cut out already, with
        // a space behind it, so SQLite has nothing left to decide.
        writer.execute_batch(&format!(
            "BEGIN;
             CREATE TABLE files (
                 id INTEGER PRIMARY KEY,
                 root INTEGER NOT NULL,
                 path TEXT NOT NULL UNIQUE,
                 bytes INTEGER NOT NULL,
                 changed INTEGER NOT NULL,
                 hash BLOB,
                 skip TEXT,
                 eyes INTEGER NOT NULL,
                 day_or_month INTEGER NOT NULL,
                 read_again INTEGER NOT NULL DEFAULT 0
             );
             CREATE INDEX files_root ON files (root);
             CREATE INDEX files_hash ON files (hash);
             CREATE TABLE pieces (
                 id INTEGER PRIMARY KEY,
                 file INTEGER NOT NULL,
                 is_a INTEGER NOT NULL,
                 number INTEGER NOT NULL,
                 name TEXT NOT NULL,
                 text TEXT NOT NULL
             );
             CREATE INDEX pieces_file ON pieces (file);
             CREATE VIRTUAL TABLE words USING fts5 (
                 text, content = '', contentless_delete = 1, tokenize = 'ascii', prefix = '2 3'
             );
             CREATE VIRTUAL TABLE every_word USING fts5vocab (words, 'row');
             PRAGMA user_version = {VERSION};
             COMMIT;"
        ))?;
    }
    let reader = Connection::open(path)?;
    // A damaged file often opens well and fails later.
    let state: String = reader.query_row("PRAGMA quick_check(1)", [], |row| row.get(0))?;
    if state != "ok" {
        return Err(rusqlite::Error::InvalidQuery);
    }
    reader.pragma_update(None, "query_only", "ON")?;
    reader.prepare("SELECT rowid FROM words LIMIT 1")?;
    Ok((writer, reader))
}

fn take_all_out(db: &mut Connection) -> Sql<()> {
    let work = db.transaction()?;
    work.execute_batch(
        "INSERT INTO words (words) VALUES ('delete-all');
         DELETE FROM pieces;
         DELETE FROM files;",
    )?;
    work.commit()?;
    db.execute_batch("VACUUM; PRAGMA wal_checkpoint(TRUNCATE);")
}

/// The database and the two files that SQLite keeps beside it.
fn erase(path: &Path) -> io::Result<()> {
    for end in ["", "-wal", "-shm"] {
        let mut name = path.as_os_str().to_owned();
        name.push(end);
        match fs::remove_file(PathBuf::from(name)) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
    }
    Ok(())
}

fn add(db: &Connection, file: i64, place: &Place, text: &str) -> Sql<()> {
    let (is_a, number, name) = place.split();
    db.prepare_cached(
        "INSERT INTO pieces (file, is_a, number, name, text) VALUES (?1, ?2, ?3, ?4, ?5)",
    )?
    .execute(params![file, is_a, number, name, text])?;
    let mut cut = String::with_capacity(text.len());
    for word in words(text) {
        cut.push_str(&word.folded);
        cut.push(' ');
    }
    db.prepare_cached("INSERT INTO words (rowid, text) VALUES (?1, ?2)")?
        .execute(params![db.last_insert_rowid(), cut])?;
    Ok(())
}

fn take_out(db: &Connection, path: &Path) -> Sql<()> {
    let file: Option<i64> = db
        .prepare_cached("SELECT id FROM files WHERE path = ?1")?
        .query_row([text(path)], |row| row.get(0))
        .optional()?;
    let Some(file) = file else {
        return Ok(());
    };
    for order in [
        "DELETE FROM words WHERE rowid IN (SELECT id FROM pieces WHERE file = ?1)",
        "DELETE FROM pieces WHERE file = ?1",
        "DELETE FROM files WHERE id = ?1",
    ] {
        db.prepare_cached(order)?.execute([file])?;
    }
    Ok(())
}

/// The numbers of the best pieces, the best first. None of them is in one of these files.
fn best(db: &Connection, match_this: &str, not_in: &[i64]) -> Sql<Vec<i64>> {
    let not_in = serde_json::to_string(not_in).unwrap_or_default();
    db.prepare_cached(
        "SELECT rowid FROM words WHERE words MATCH ?1 AND rowid NOT IN
             (SELECT id FROM pieces WHERE file IN (SELECT value FROM json_each(?2)))
         ORDER BY rank LIMIT ?3",
    )?
    .query_map(params![match_this, not_in, LOOKED_AT as i64], |row| {
        row.get(0)
    })?
    .collect()
}

/// Puts pieces to their files. The first one of a file is its best.
fn gather(
    db: &Connection,
    question: &Question,
    found: Vec<i64>,
    most: usize,
    place_of: &mut HashMap<i64, usize>,
    results: &mut Results,
) -> Sql<()> {
    for id in found {
        let Some((file, path, other)) = piece(db, id, question)? else {
            continue;
        };
        if let Some(&at) = place_of.get(&file) {
            let others = &mut results.hits[at].others;
            if others.len() < OTHERS {
                others.push(other);
            }
        } else if results.hits.len() < most {
            place_of.insert(file, results.hits.len());
            results.hits.push(Hit {
                path: PathBuf::from(path),
                place: other.place,
                snippet: other.snippet,
                others: Vec::new(),
            });
        } else {
            results.more = true;
        }
    }
    Ok(())
}

fn piece(db: &Connection, id: i64, question: &Question) -> Sql<Option<(i64, String, Other)>> {
    db.prepare_cached(
        "SELECT files.id, files.path, is_a, number, name, text
         FROM pieces JOIN files ON files.id = pieces.file WHERE pieces.id = ?1",
    )?
    .query_row([id], |row| {
        let text: String = row.get(5)?;
        let (snippet, at) = cut_out(&text, question);
        let mut place = Place::join(row.get(2)?, row.get(3)?, row.get(4)?);
        // Each paragraph is one line of a piece, and each sentence of a recording too.
        let before = text[..at].bytes().filter(|byte| *byte == b'\n').count();
        match &mut place {
            Place::Line(number) | Place::Paragraph(number) => {
                *number = number.saturating_add(u32::try_from(before).unwrap_or(u32::MAX));
            }
            Place::Seconds(all) => {
                place = Place::Second(all.get(before).copied().unwrap_or_default());
            }
            _ => {}
        }
        let other = Other { place, snippet };
        Ok((row.get(0)?, row.get(1)?, other))
    })
    .optional()
}

type Why = (Option<String>, Vec<(String, u32)>);

/// Helps somebody who has found nothing: a word that is written in another way, or words that are
/// there but never together.
fn why_nothing(db: &Connection, question: &Question) -> Sql<Why> {
    let mut instead = Vec::new();
    let mut alone = Vec::new();
    let mut is_known = true;
    let mut is_better = false;
    for term in &question.terms {
        let files = files_with(db, term)?;
        let shown = term.words.join(" ");
        if files > 0 {
            instead.push(shown.clone());
            alone.push((shown, files));
            continue;
        }
        is_known = false;
        match term.words.as_slice() {
            [word] => match closest(db, word)? {
                Some(other) => {
                    is_better = true;
                    instead.push(other);
                }
                None => return Ok((None, Vec::new())),
            },
            _ => return Ok((None, Vec::new())),
        }
    }
    Ok(if is_known {
        (None, alone)
    } else {
        (is_better.then(|| instead.join(" ")), Vec::new())
    })
}

fn files_with(db: &Connection, term: &Term) -> Sql<u32> {
    db.prepare_cached(
        "SELECT count(DISTINCT file) FROM pieces
         WHERE id IN (SELECT rowid FROM words WHERE words MATCH ?1)",
    )?
    .query_row([term.for_sqlite()], |row| row.get(0))
}

/// The word in the index that differs least. The first letter is nearly always right.
fn closest(db: &Connection, word: &str) -> Sql<Option<String>> {
    let long = word.chars().count();
    // In a short word, another letter makes another word.
    let most = match long {
        0..=3 => return Ok(None),
        4..=7 => 1,
        _ => 2,
    };
    let Some(first) = word.chars().next() else {
        return Ok(None);
    };
    let after = char::from_u32(u32::from(first) + 1).unwrap_or(char::MAX);
    let mut found = db.prepare_cached(
        "SELECT term, doc FROM every_word WHERE term >= ?1 AND term < ?2
         AND length(term) BETWEEN ?3 AND ?4",
    )?;
    let least = i64::try_from(long - most).unwrap_or(0);
    let longest = i64::try_from(long + most).unwrap_or(i64::MAX);
    let mut rows = found.query(params![
        first.to_string(),
        after.to_string(),
        least,
        longest
    ])?;
    let mut best: Option<(usize, i64, String)> = None;
    while let Some(row) = rows.next()? {
        let (term, count): (String, i64) = (row.get(0)?, row.get(1)?);
        let far = distance(word, &term);
        if far > most {
            continue;
        }
        // As near as possible, and then the more common one.
        if best
            .as_ref()
            .is_none_or(|(f, c, _)| (far, -count) < (*f, -*c))
        {
            best = Some((far, count, term));
        }
    }
    Ok(best.map(|(_, _, term)| term))
}

/// How many letters have to change, come or go. Two that have swapped their places count once.
fn distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut before = Vec::new();
    let mut last: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut now = vec![i];
        for j in 1..=b.len() {
            let other = usize::from(a[i - 1] != b[j - 1]);
            let mut least = (last[j] + 1).min(now[j - 1] + 1).min(last[j - 1] + other);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                let swapped: &Vec<usize> = &before;
                least = least.min(swapped[j - 2] + 1);
            }
            now.push(least);
        }
        before = std::mem::replace(&mut last, now);
    }
    last.last().copied().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::distance;

    #[test]
    fn words_that_look_alike_are_near() {
        for (a, b, far) in [
            ("banker", "banker", 0),
            ("bankir", "banker", 1),
            ("bnaker", "banker", 1),
            ("bankers", "banker", 1),
            ("deadlock", "livelock", 4),
            ("", "abc", 3),
        ] {
            assert_eq!(distance(a, b), far, "{a} {b}");
        }
    }
}
