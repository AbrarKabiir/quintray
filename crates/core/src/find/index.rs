//! The index: every word of every file, and where it stands. It is a file of its own in the data
//! folder. Nothing in it is worth saving, because all of it can be read from the files again.

use std::borrow::Cow;
use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use super::ask::{Part, Question, Term, cut_out};
use super::words::words;

/// The file in the data folder.
const NAME: &str = "search.db";
/// Raised whenever words are cut in another way or the tables change. An older index is made again.
const VERSION: i64 = 1;
/// So many of the best places are looked at to find the best files.
const LOOKED_AT: usize = 400;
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
    /// Seconds since 1970.
    pub changed: i64,
    pub hash: [u8; 32],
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
            "INSERT INTO files (root, path, bytes, changed, hash) VALUES (?1, ?2, ?3, ?4, ?5)",
        )?
        .execute(params![
            file.root,
            text(&file.path),
            i64::try_from(file.bytes).unwrap_or(i64::MAX),
            file.changed,
            file.hash,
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
        erase(&self.path)?;
        (*writer, *reader) = connect(&self.path).map_err(io::Error::other)?;
        Ok(())
    }

    /// The best `most` files. An empty question has no answer.
    pub fn search(&self, asked: &str, most: usize) -> Sql<Results> {
        let question = Question::read(asked);
        if question.is_empty() {
            return Ok(Results::default());
        }
        let db = lock(&self.reader);
        let found = best(&db, &question.for_sqlite(), LOOKED_AT)?;
        let mut results = Results::default();
        let mut place_of: HashMap<i64, usize> = HashMap::new();
        for id in found {
            let Some((file, path, other)) = piece(&db, id, &question)? else {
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
        if results.hits.is_empty() {
            (results.instead, results.alone) = why_nothing(&db, &question)?;
        }
        Ok(results)
    }
}

/// Another thread that has panicked leaves no half-written row, because SQLite rolls it back.
fn lock(db: &Mutex<Connection>) -> MutexGuard<'_, Connection> {
    db.lock().unwrap_or_else(PoisonError::into_inner)
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn connect(path: &Path) -> Sql<(Connection, Connection)> {
    let writer = Connection::open(path)?;
    // Readers go on while somebody writes. After a power cut the last files may be missing, and
    // then they are read in again.
    writer.pragma_update(None, "journal_mode", "WAL")?;
    writer.pragma_update(None, "synchronous", "NORMAL")?;
    writer.pragma_update(None, "secure_delete", "ON")?;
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
                 hash BLOB NOT NULL
             );
             CREATE INDEX files_root ON files (root);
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

/// The numbers of the best pieces, the best first.
fn best(db: &Connection, match_this: &str, most: usize) -> Sql<Vec<i64>> {
    db.prepare_cached("SELECT rowid FROM words WHERE words MATCH ?1 ORDER BY rank LIMIT ?2")?
        .query_map(
            params![match_this, i64::try_from(most).unwrap_or(i64::MAX)],
            |row| row.get(0),
        )?
        .collect()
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
