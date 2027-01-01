//! Deadlines from a calendar file, such as the one of a university's portal. They stand in the same
//! file as the cards.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use chrono::{DateTime, Duration, NaiveDate, NaiveTime};
use rusqlite::{Transaction, params};

pub use super::calendar::Home;
use super::calendar::{Entry, Text, When, Window, read};
use super::cards::{Error, Result, Study, one};
use super::day::{Now, day, number};
use crate::find::text::decode;

/// What is over is shown for so many days, for somebody who has missed it.
const SHOWN: i64 = 7;
/// Dates that repeat for ever are only written down so far.
const AHEAD: i64 = 400;
const LARGEST: u64 = 20_000_000;
/// From one file.
const MOST: usize = 10_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Deadline {
    pub id: i64,
    pub title: String,
    pub note: String,
    pub place: String,
    /// Mostly the name of the course.
    pub subject: String,
    pub day: NaiveDate,
    /// On the clock of whoever asks. `None` for the whole day.
    pub time: Option<NaiveTime>,
    /// One of several dates.
    pub repeats: bool,
    pub is_done: bool,
    pub is_over: bool,
}

/// What has come of a file.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NewDates {
    pub added: u32,
    /// Other words or another date than in the last file.
    pub changed: u32,
    pub already: u32,
    pub cancelled: u32,
    /// Too long ago to be written down.
    pub over: u32,
    /// Entries without a date, or with one that makes no sense.
    pub unclear: u32,
    /// Entries with a time zone that Quintray does not know. They count as if they were here.
    pub unknown_zone: u32,
}

/// A date in the database.
struct Row {
    id: i64,
    when: When,
    text: Text,
}

impl When {
    /// Whether it is a whole day, and the number of that day or of a second.
    fn split(self) -> (bool, i64) {
        match self {
            When::Day(date) => (true, number(date)),
            When::At(at) => (false, at.timestamp()),
        }
    }

    fn join(whole: bool, at: i64) -> When {
        if whole {
            When::Day(day(at))
        } else {
            When::At(DateTime::from_timestamp(at, 0).unwrap_or_default())
        }
    }
}

impl Study {
    /// Reads the dates of a calendar file. A file with the same things again brings them up to date.
    pub fn import_deadlines(&self, file: &Path, home: &Home, now: Now) -> Result<NewDates> {
        let about = fs::metadata(file).map_err(Error::NotRead)?;
        if !about.is_file() || about.len() > LARGEST {
            return Err(Error::NoDates);
        }
        let text = decode(fs::read(file).map_err(Error::NotRead)?).ok_or(Error::NoDates)?;
        let from = now.to_utc() - Duration::days(SHOWN);
        let window = Window {
            from,
            to: now.to_utc() + Duration::days(AHEAD),
        };
        let calendar = read(&text, *home, window).ok_or(Error::NoDates)?;
        let mut news = NewDates {
            unclear: calendar.unclear,
            unknown_zone: calendar.unknown_zone,
            ..NewDates::default()
        };
        let first_day = home.on_the_wall(from).date();
        let is_old = |when: When| match when {
            When::Day(day) => day < first_day,
            When::At(at) => at < from,
        };
        let mut left = MOST;
        self.change_db(|db| {
            for mut entry in calendar.entries {
                let before = entry.dates.len();
                entry.dates.retain(|date| !is_old(date.when));
                let old = before - entry.dates.len();
                news.over += u32::from(old > 0 && entry.dates.is_empty());
                entry.dates.truncate(left);
                left -= entry.dates.len();
                write(db, &entry, &mut news)?;
            }
            // Nobody sees these any more.
            db.execute(
                "DELETE FROM deadlines WHERE NOT hidden AND CASE whole WHEN 1 THEN at < ?1 ELSE at < ?2 END",
                [
                    number(first_day) - 30,
                    (from - Duration::days(30)).timestamp(),
                ],
            )?;
            Ok(())
        })?;
        Ok(news)
    }

    /// Everything to come, and what was missed in the last days. The next one is first.
    pub fn deadlines(&self, home: &Home, now: Now) -> Result<Vec<Deadline>> {
        let here = home.on_the_wall(now.to_utc());
        let db = self.db();
        let mut query = db.prepare_cached(
            "SELECT id, whole, at, title, note, place, subject, repeats, done
             FROM deadlines WHERE NOT hidden",
        )?;
        let mut rows = query.query([])?;
        let mut all = Vec::new();
        while let Some(row) = rows.next()? {
            let (day, time) = match When::join(row.get(1)?, row.get(2)?) {
                When::Day(day) => (day, None),
                When::At(at) => {
                    let wall = home.on_the_wall(at);
                    (wall.date(), Some(wall.time()))
                }
            };
            let is_over =
                day < here.date() || (day == here.date() && time.is_some_and(|t| t < here.time()));
            if (here.date() - day).num_days() > SHOWN {
                continue;
            }
            all.push(Deadline {
                id: row.get(0)?,
                title: row.get(3)?,
                note: row.get(4)?,
                place: row.get(5)?,
                subject: row.get(6)?,
                day,
                time,
                repeats: row.get(7)?,
                is_done: row.get(8)?,
                is_over,
            });
        }
        // A whole day ends at its end.
        let end = |one: &Deadline| (one.day, one.time.is_none(), one.time, one.title.clone());
        all.sort_by_key(end);
        Ok(all)
    }

    /// How many are still open today.
    pub fn deadlines_today(&self, home: &Home, now: Now) -> Result<u32> {
        let today = home.on_the_wall(now.to_utc()).date();
        let all = self.deadlines(home, now)?;
        let open = all
            .iter()
            .filter(|one| one.day == today && !one.is_done && !one.is_over);
        Ok(u32::try_from(open.count()).unwrap_or(u32::MAX))
    }

    /// Handed in, or not after all.
    pub fn finish(&self, id: i64, yes: bool) -> Result<()> {
        let order = "UPDATE deadlines SET done = ?2 WHERE id = ?1";
        self.change_db(|db| one(db.execute(order, params![id, yes])))
    }

    /// A lecture is no deadline. All of its dates go, also those of the next files.
    pub fn leave_out(&self, id: i64, yes: bool) -> Result<()> {
        let order = "UPDATE deadlines SET hidden = ?2
                     WHERE uid = (SELECT uid FROM deadlines WHERE id = ?1)";
        self.change_db(|db| one(db.execute(order, params![id, yes])))
    }
}

/// Brings the dates of one thing up to date.
fn write(db: &Transaction, entry: &Entry, news: &mut NewDates) -> Result<()> {
    let mut hidden = false;
    let mut there: HashMap<When, Row> = HashMap::new();
    let mut query = db.prepare_cached(
        "SELECT id, whole, at, title, note, place, subject, hidden FROM deadlines WHERE uid = ?1",
    )?;
    let mut rows = query.query([&entry.uid])?;
    while let Some(row) = rows.next()? {
        hidden |= row.get::<_, bool>(7)?;
        let row = Row {
            id: row.get(0)?,
            when: When::join(row.get(1)?, row.get(2)?),
            text: Text {
                title: row.get(3)?,
                note: row.get(4)?,
                place: row.get(5)?,
                subject: row.get(6)?,
            },
        };
        there.insert(row.when, row);
    }
    let mut new = Vec::new();
    for date in &entry.dates {
        let text = date.text.as_ref().unwrap_or(&entry.text);
        match there.remove(&date.when) {
            Some(row) => {
                let is_same = row.text == *text;
                update(db, row.id, date.when, text, entry)?;
                if is_same {
                    news.already += 1;
                } else {
                    news.changed += 1;
                }
            }
            None => new.push((date.when, text)),
        }
    }
    // What is left stands in the database and not in the file.
    let mut left: Vec<Row> = there.into_values().collect();
    if entry.only_some {
        left.retain(|row| entry.cancelled.contains(&row.when));
    }
    left.sort_by_key(|row| row.when);
    let mut left = left.into_iter();
    for (when, text) in new {
        // Something with one date that is another one now has moved.
        if let Some(row) = left.next() {
            update(db, row.id, when, text, entry)?;
            db.execute(
                "UPDATE deadlines SET done = ?2 WHERE id = ?1",
                params![row.id, entry.is_done],
            )?;
            news.changed += 1;
        } else {
            let (whole, at) = when.split();
            db.prepare_cached(
                "INSERT INTO deadlines
                     (uid, whole, at, title, note, place, subject, repeats, done, hidden)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            )?
            .execute(params![
                entry.uid,
                whole,
                at,
                text.title,
                text.note,
                text.place,
                text.subject,
                entry.repeats,
                entry.is_done,
                hidden
            ])?;
            news.added += 1;
        }
    }
    for row in left {
        db.execute("DELETE FROM deadlines WHERE id = ?1", [row.id])?;
        news.cancelled += 1;
    }
    Ok(())
}

fn update(db: &Transaction, id: i64, when: When, text: &Text, entry: &Entry) -> Result<()> {
    let (whole, at) = when.split();
    // What the person has ticked stays, also when the file does not know it.
    db.prepare_cached(
        "UPDATE deadlines SET whole = ?2, at = ?3, title = ?4, note = ?5, place = ?6, subject = ?7,
             repeats = ?8, done = max(done, ?9)
         WHERE id = ?1",
    )?
    .execute(params![
        id,
        whole,
        at,
        text.title,
        text.note,
        text.place,
        text.subject,
        entry.repeats,
        entry.is_done
    ])?;
    Ok(())
}
