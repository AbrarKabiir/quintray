//! The cards of a person, in a file of their own. Unlike the index they cannot be made again, so a
//! copy is kept, and a damaged file is never thrown away (ADR 30).

use std::collections::HashSet;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use rusqlite::{Connection, OptionalExtension, Row, Transaction, TransactionBehavior, params};

use super::day::{Now, day_of, number};
use crate::find::ask::is_direction;
use crate::find::index::Place;
use crate::find::source::Source;
use crate::output::{SaveError, in_words};

/// The file in the data folder.
const NAME: &str = "study.db";
/// Raised when the tables change. An older file is then changed, never made anew.
const VERSION: i64 = 1;
/// Nobody learns a longer text by heart.
const LONGEST: usize = 10_000;
/// How long a deleted card can be brought back.
const KEEP_DELETED: i64 = 30 * 86_400;

pub(super) type Sql<T> = rusqlite::Result<T>;

/// Why something did not work, in words for the person.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("A card needs a question.")]
    NoQuestion,
    #[error("A card needs an answer.")]
    NoAnswer,
    #[error("This is too long for a card. Up to {LONGEST} letters fit on each side.")]
    TooLong,
    #[error("This card is not there any more.")]
    Gone,
    #[error("Your cards were saved by a newer Quintray. Install that version to use them.")]
    Newer,
    #[error("Your cards could not be saved, because the drive is full.")]
    Full,
    #[error("The file could not be read: {}", in_words(.0))]
    NotRead(io::Error),
    #[error("There are no cards in this file. Each line needs a question and an answer.")]
    NoCards,
    #[error("There are no dates in this file. A calendar file ends in .ics.")]
    NoDates,
    #[error("There are no cards to export yet.")]
    Nothing,
    #[error("The file with the cards did not come out right, so it was not saved.")]
    NotTheSame,
    #[error(transparent)]
    Save(#[from] SaveError),
    #[error("Quintray could not work out when this card comes back: {0}")]
    Schedule(String),
    #[error("The file with your cards could not be used: {0}")]
    Database(rusqlite::Error),
    #[error("The file with your cards could not be used: {}", in_words(.0))]
    Windows(#[from] io::Error),
}

impl From<rusqlite::Error> for Error {
    fn from(error: rusqlite::Error) -> Self {
        match error.sqlite_error_code() {
            Some(rusqlite::ErrorCode::DiskFull) => Error::Full,
            _ => Error::Database(error),
        }
    }
}

pub type Result<T> = std::result::Result<T, Error>;

/// How an answer is compared that somebody types.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Typed {
    /// Capital letters and spaces do not matter.
    Text,
    /// Zeros in front do not matter either.
    Number,
    /// Each digit counts.
    Digits,
}

impl Typed {
    pub fn name(self) -> &'static str {
        match self {
            Typed::Text => "text",
            Typed::Number => "number",
            Typed::Digits => "digits",
        }
    }

    pub fn from_name(name: &str) -> Option<Typed> {
        [Typed::Text, Typed::Number, Typed::Digits]
            .into_iter()
            .find(|typed| typed.name() == name)
    }
}

/// What stands on a card.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Words {
    pub front: String,
    pub back: String,
    /// How to get to the answer. Often empty.
    pub working: String,
    pub tags: Vec<String>,
    /// `None` when the card is only turned over.
    pub typed: Option<Typed>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card {
    pub id: i64,
    pub words: Words,
    pub source: Option<Source>,
}

/// Some of the cards.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct List {
    pub cards: Vec<Card>,
    /// How many fit the question.
    pub count: u32,
    /// How many there are.
    pub all: u32,
}

/// The file with the cards was damaged. It is still there under another name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notice {
    /// The copy of the last day with cards is used.
    FromCopy {
        broken: PathBuf,
    },
    Empty {
        broken: PathBuf,
    },
}

#[derive(Debug)]
pub struct Study {
    db: Mutex<Connection>,
    notice: Option<Notice>,
}

impl Study {
    /// Opens the cards, or makes an empty file for them.
    pub fn open(data: &Path, now: Now) -> Result<Study> {
        fs::create_dir_all(data)?;
        let path = data.join(NAME);
        let mut notice = None;
        let db = match connect(&path) {
            Err(Error::Database(error)) if is_damage(&error) => {
                let broken = put_aside(&path, now)?;
                let (db, from_copy) = open_copy(&path, now)?;
                notice = Some(if from_copy {
                    Notice::FromCopy { broken }
                } else {
                    Notice::Empty { broken }
                });
                db
            }
            other => other?,
        };
        keep_copies(&db, &path, now)?;
        db.execute(
            "DELETE FROM cards WHERE deleted < ?1",
            [now.timestamp() - KEEP_DELETED],
        )?;
        Ok(Study {
            db: Mutex::new(db),
            notice,
        })
    }

    /// Something that the person has to know about their cards.
    pub fn notice(&self) -> Option<&Notice> {
        self.notice.as_ref()
    }

    pub(super) fn db(&self) -> MutexGuard<'_, Connection> {
        self.db.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Everything in `work` happens, or nothing of it.
    pub(super) fn change_db<T>(&self, work: impl FnOnce(&Transaction) -> Result<T>) -> Result<T> {
        let mut db = self.db();
        // Another program may write at the same time. Whoever comes second waits here, and not in
        // the middle of its work.
        let all = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let result = work(&all)?;
        all.commit()?;
        Ok(result)
    }

    /// Gives back the number of the new card.
    pub fn add(&self, words: &Words, source: Option<&Source>, now: Now) -> Result<i64> {
        let words = words.checked()?;
        self.change_db(|db| insert(db, &words, source, now))
    }

    /// What the person knows about it stays.
    pub fn change(&self, id: i64, words: &Words) -> Result<()> {
        let words = words.checked()?;
        self.change_db(|db| {
            one(db.execute(
                "UPDATE cards SET front = ?2, back = ?3, working = ?4, tags = ?5, typed = ?6
                 WHERE id = ?1 AND deleted IS NULL",
                params![
                    id,
                    words.front,
                    words.back,
                    words.working,
                    words.tags.join(" "),
                    words.typed.map(Typed::name),
                ],
            ))
        })
    }

    pub fn delete(&self, id: i64, now: Now) -> Result<()> {
        let order = "UPDATE cards SET deleted = ?2 WHERE id = ?1 AND deleted IS NULL";
        self.change_db(|db| one(db.execute(order, [id, now.timestamp()])))
    }

    /// Undoes `delete`.
    pub fn bring_back(&self, id: i64) -> Result<()> {
        let order = "UPDATE cards SET deleted = NULL WHERE id = ?1";
        self.change_db(|db| one(db.execute(order, [id])))
    }

    /// The file of this card is somewhere else now.
    pub fn follow(&self, id: i64, path: &Path) -> Result<()> {
        let order = "UPDATE cards SET path = ?2 WHERE id = ?1 AND path IS NOT NULL";
        self.change_db(|db| one(db.execute(order, params![id, path.to_string_lossy()])))
    }

    pub fn card(&self, id: i64) -> Result<Option<Card>> {
        let sql = format!("SELECT {COLUMNS} FROM cards WHERE id = ?1 AND deleted IS NULL");
        Ok(self
            .db()
            .prepare_cached(&sql)?
            .query_row([id], read)
            .optional()?)
    }

    /// The cards with all of these words on them, the newest first.
    pub fn list(&self, asked: &str, skip: u32, most: u32) -> Result<List> {
        let asked = asked.to_lowercase();
        let asked: Vec<&str> = asked.split_whitespace().collect();
        let db = self.db();
        let sql = format!("SELECT {COLUMNS} FROM cards WHERE deleted IS NULL ORDER BY id DESC");
        let mut query = db.prepare_cached(&sql)?;
        let mut rows = query.query([])?;
        let mut list = List {
            cards: Vec::new(),
            count: 0,
            all: 0,
        };
        // SQLite only knows capital letters in English, so the words are compared here.
        while let Some(row) = rows.next()? {
            list.all += 1;
            if !asked.is_empty() {
                let mut text = String::new();
                for column in ["front", "back", "working", "tags"] {
                    text.push_str(row.get_ref(column)?.as_str().unwrap_or_default());
                    text.push('\n');
                }
                let text = text.to_lowercase();
                if !asked.iter().all(|word| text.contains(word)) {
                    continue;
                }
            }
            list.count += 1;
            if list.count > skip && list.cards.len() < most as usize {
                list.cards.push(read(row)?);
            }
        }
        Ok(list)
    }

    /// How many cards there are.
    pub fn count(&self) -> Result<u32> {
        let sql = "SELECT count(*) FROM cards WHERE deleted IS NULL";
        Ok(self.db().query_row(sql, [], |row| row.get(0))?)
    }

    /// All tags in use, in the order of the alphabet.
    pub fn tags(&self) -> Result<Vec<String>> {
        let db = self.db();
        let mut query =
            db.prepare_cached("SELECT DISTINCT tags FROM cards WHERE deleted IS NULL")?;
        let (mut all, mut seen) = (Vec::new(), HashSet::new());
        for tags in query.query_map([], |row| row.get::<_, String>(0))? {
            add_tags(&mut all, &mut seen, &tags?);
        }
        all.sort_by_key(|tag| tag.to_lowercase());
        Ok(all)
    }
}

impl Words {
    /// The same without signs that nobody sees, or why it is no card.
    pub(super) fn checked(&self) -> Result<Words> {
        let front = clean(&self.front);
        let back = clean(&self.back);
        let working = clean(&self.working);
        if front.is_empty() {
            return Err(Error::NoQuestion);
        }
        if back.is_empty() {
            return Err(Error::NoAnswer);
        }
        let is_long = |text: &String| text.chars().count() > LONGEST;
        let (mut tags, mut seen) = (Vec::new(), HashSet::new());
        for tag in &self.tags {
            add_tags(&mut tags, &mut seen, &clean(tag));
        }
        if [&front, &back, &working].into_iter().any(is_long) || is_long(&tags.join(" ")) {
            return Err(Error::TooLong);
        }
        Ok(Words {
            front,
            back,
            working,
            tags,
            typed: self.typed,
        })
    }
}

/// Adds the words of `text` that are not there yet.
fn add_tags(tags: &mut Vec<String>, seen: &mut HashSet<String>, text: &str) {
    for tag in text.split_whitespace() {
        if seen.insert(tag.to_lowercase()) {
            tags.push(tag.to_owned());
        }
    }
}

/// Without signs that could turn a line around, hide something or stop a program.
pub(super) fn clean(text: &str) -> String {
    let is_good = |c: &char| {
        let is_hidden = c.is_control() || is_direction(*c) || matches!(c, '\u{200b}' | '\u{feff}');
        matches!(c, '\n' | '\t') || !is_hidden
    };
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let text: String = text.chars().filter(is_good).collect();
    text.trim().to_owned()
}

pub(super) fn insert(
    db: &Transaction,
    words: &Words,
    source: Option<&Source>,
    now: Now,
) -> Result<i64> {
    let place = source.and_then(|source| serde_json::to_string(&source.place).ok());
    db.prepare_cached(
        "INSERT INTO cards (front, back, working, tags, typed, path, place, hash, asked, made)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
    )?
    .execute(params![
        words.front,
        words.back,
        words.working,
        words.tags.join(" "),
        words.typed.map(Typed::name),
        source.map(|source| source.path.to_string_lossy()),
        place,
        source.and_then(|source| source.hash),
        source.map(|source| &source.asked),
        now.timestamp(),
    ])?;
    Ok(db.last_insert_rowid())
}

/// An order for one card that is not there is a mistake.
pub(super) fn one(changed: Sql<usize>) -> Result<()> {
    if changed? == 0 {
        return Err(Error::Gone);
    }
    Ok(())
}

pub(super) const COLUMNS: &str = "id, front, back, working, tags, typed, path, place, hash, asked";

pub(super) fn read(row: &Row) -> Sql<Card> {
    let tags: String = row.get("tags")?;
    let typed: Option<String> = row.get("typed")?;
    let path: Option<String> = row.get("path")?;
    let place: Option<String> = row.get("place")?;
    let asked: Option<String> = row.get("asked")?;
    let hash = row.get("hash")?;
    let source = path.map(|path| Source {
        path: path.into(),
        place: place
            .and_then(|place| serde_json::from_str(&place).ok())
            .unwrap_or(Place::Whole),
        hash,
        asked: asked.unwrap_or_default(),
    });
    Ok(Card {
        id: row.get("id")?,
        words: Words {
            front: row.get("front")?,
            back: row.get("back")?,
            working: row.get("working")?,
            tags: tags.split_whitespace().map(str::to_owned).collect(),
            typed: typed.as_deref().and_then(Typed::from_name),
        },
        source,
    })
}

fn connect(path: &Path) -> Result<Connection> {
    let db = Connection::open(path)?;
    db.busy_timeout(Duration::from_secs(10))?;
    let version: i64 = db.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    if version > VERSION {
        return Err(Error::Newer);
    }
    db.pragma_update(None, "journal_mode", "WAL")?;
    // Slower than for the index, but what was saved is there after a power cut.
    db.pragma_update(None, "synchronous", "FULL")?;
    let is_good: String = db.query_row("PRAGMA quick_check(1)", [], |row| row.get(0))?;
    if is_good != "ok" {
        let damage = rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_CORRUPT);
        return Err(rusqlite::Error::SqliteFailure(damage, Some(is_good)).into());
    }
    db.execute_batch(&format!(
        "BEGIN IMMEDIATE;
         CREATE TABLE IF NOT EXISTS about (name TEXT PRIMARY KEY, value) WITHOUT ROWID;
         CREATE TABLE IF NOT EXISTS cards (
             id      INTEGER PRIMARY KEY AUTOINCREMENT,
             front   TEXT NOT NULL,
             back    TEXT NOT NULL,
             working TEXT NOT NULL,
             tags    TEXT NOT NULL,
             typed   TEXT,
             path    TEXT,
             place   TEXT,
             hash    BLOB,
             asked   TEXT,
             made    INTEGER NOT NULL,
             deleted INTEGER,
             -- The exercise it was made from, so that the same mistake makes one card.
             exercise TEXT UNIQUE,
             -- What FSRS knows. All of it is NULL until the first answer.
             stability  REAL,
             fast       REAL,
             difficulty REAL,
             answered   INTEGER,
             -- The day it comes back, and the second when it comes back on that day.
             due   INTEGER,
             after INTEGER NOT NULL DEFAULT 0
         );
         CREATE INDEX IF NOT EXISTS cards_due ON cards (due);
         CREATE INDEX IF NOT EXISTS cards_front ON cards (front);
         CREATE TABLE IF NOT EXISTS answers (
             id    INTEGER PRIMARY KEY AUTOINCREMENT,
             card  INTEGER NOT NULL REFERENCES cards (id) ON DELETE CASCADE,
             at    INTEGER NOT NULL,
             day   INTEGER NOT NULL,
             grade INTEGER NOT NULL,
             -- What was known before, to undo it. An empty text for the first answer.
             before TEXT NOT NULL
         );
         CREATE INDEX IF NOT EXISTS answers_card ON answers (card);
         CREATE INDEX IF NOT EXISTS answers_day ON answers (day);
         CREATE TABLE IF NOT EXISTS deadlines (
             id      INTEGER PRIMARY KEY AUTOINCREMENT,
             -- What the calendar calls it. All dates of a thing have the same.
             uid     TEXT NOT NULL,
             whole   INTEGER NOT NULL,
             -- A day since 1970 when it is a whole day, or else a second.
             at      INTEGER NOT NULL,
             title   TEXT NOT NULL,
             note    TEXT NOT NULL,
             place   TEXT NOT NULL,
             subject TEXT NOT NULL,
             repeats INTEGER NOT NULL,
             done    INTEGER NOT NULL,
             hidden  INTEGER NOT NULL
         );
         CREATE INDEX IF NOT EXISTS deadlines_uid ON deadlines (uid);
         PRAGMA user_version = {VERSION};
         COMMIT;"
    ))?;
    db.pragma_update(None, "foreign_keys", "ON")?;
    Ok(db)
}

/// Not when it is only locked, or when the drive is full.
fn is_damage(error: &rusqlite::Error) -> bool {
    use rusqlite::ErrorCode::{DatabaseCorrupt, NotADatabase};
    matches!(
        error.sqlite_error_code(),
        Some(DatabaseCorrupt | NotADatabase)
    )
}

fn with_end(path: &Path, end: &str) -> PathBuf {
    let mut name = OsString::from(path);
    name.push(end);
    name.into()
}

fn copy_of(path: &Path) -> PathBuf {
    with_end(path, ".copy")
}

/// Gives the damaged file another name, and what SQLite has beside it too.
fn put_aside(path: &Path, now: Now) -> io::Result<PathBuf> {
    let name = |n: u32| {
        let more = if n == 0 {
            String::new()
        } else {
            format!("-{n}")
        };
        with_end(path, &format!(".broken-{}{more}", now.format("%Y-%m-%d")))
    };
    let mut broken = name(0);
    for n in 1.. {
        if !broken.exists() {
            break;
        }
        broken = name(n);
    }
    fs::rename(path, &broken)?;
    for end in ["-wal", "-shm"] {
        match fs::rename(with_end(path, end), with_end(&broken, end)) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
    }
    Ok(broken)
}

/// Goes on with the last copy, or with nothing when that is damaged too.
fn open_copy(path: &Path, now: Now) -> Result<(Connection, bool)> {
    let copy = copy_of(path);
    if copy.is_file() {
        fs::copy(&copy, path)?;
        match connect(path) {
            Err(Error::Database(error)) if is_damage(&error) => {
                put_aside(path, now)?;
            }
            other => return Ok((other?, true)),
        }
    }
    Ok((connect(path)?, false))
}

/// One copy from the last day that Quintray was used, and one from before each update.
fn keep_copies(db: &Connection, path: &Path, now: Now) -> Result<()> {
    let about = |name: &str| -> Sql<Option<String>> {
        db.query_row("SELECT value FROM about WHERE name = ?1", [name], |row| {
            row.get(0)
        })
        .optional()
    };
    let write = |name: &str, value: &str| {
        db.execute(
            "INSERT OR REPLACE INTO about (name, value) VALUES (?1, ?2)",
            [name, value],
        )
    };
    let cards: i64 = db.query_row("SELECT count(*) FROM cards", [], |row| row.get(0))?;
    let used_by = about("version")?;
    if used_by.as_deref() != Some(crate::VERSION) {
        if let Some(old) = used_by.filter(|_| cards > 0) {
            // It was written by us, but it becomes a part of a file name.
            let old: String = old
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-'))
                .collect();
            copy_to(db, &with_end(path, &format!(".from-{old}")))?;
        }
        write("version", crate::VERSION)?;
    }
    let today = number(day_of(now)).to_string();
    if cards > 0 && about("copied")?.as_deref() != Some(today.as_str()) {
        write("copied", &today)?;
        copy_to(db, &copy_of(path))?;
    }
    Ok(())
}

/// The old copy stays until the new one is complete.
fn copy_to(db: &Connection, copy: &Path) -> Result<()> {
    let new = with_end(copy, &format!(".new-{}", std::process::id()));
    match fs::remove_file(&new) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error.into()),
        _ => {}
    }
    db.execute("VACUUM INTO ?1", [new.to_string_lossy()])?;
    fs::rename(&new, copy)?;
    Ok(())
}
