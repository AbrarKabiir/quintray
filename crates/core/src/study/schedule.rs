//! When a card comes back. FSRS says after how many days, and here it is decided what that means
//! for today (ADR 31).

use chrono::NaiveDate;
use fsrs::{FSRS, FSRSError, MemoryState};
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};

use super::cards::{COLUMNS, Card, Error, Result, Sql, Study, one, read};
use super::day::{Now, day, day_of, number};

/// What was wrong is asked again after so many seconds, or earlier when nothing else is left.
const AGAIN_AFTER: i64 = 600;
/// Somebody who studies wants to see everything at least once a year.
const LONGEST: i64 = 365;
/// The clock is only called wrong when it is off by more than any time zone.
const A_DAY: i64 = 86_400;

/// How well somebody knew it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grade {
    Again = 1,
    Hard,
    Good,
    Easy,
}

impl Grade {
    pub const ALL: [Grade; 4] = [Grade::Again, Grade::Hard, Grade::Good, Grade::Easy];

    pub fn from_number(number: u8) -> Option<Grade> {
        Grade::ALL.into_iter().find(|grade| *grade as u8 == number)
    }
}

/// How much somebody wants to know, and how fast.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Aim {
    /// Of 100 cards that come back, so many should still be known.
    pub known: u8,
    pub new_a_day: u32,
}

impl Default for Aim {
    fn default() -> Self {
        Aim {
            known: 90,
            new_a_day: 20,
        }
    }
}

/// A card to be asked now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Next {
    pub card: Card,
    /// Nobody has answered it yet.
    pub is_new: bool,
    /// After how many days it comes back, for each grade. 0 is today.
    pub days: [i64; 4],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Today {
    pub day: NaiveDate,
    /// Cards that have come back.
    pub due: u32,
    /// Cards that are asked for the first time.
    pub new: u32,
    /// New ones that wait for another day.
    pub new_later: u32,
    /// Those that are done.
    pub answered: u32,
    /// The next day with cards after this one.
    pub next: Option<NaiveDate>,
    /// Somebody has answered a card later than now. So the clock of the PC is wrong, or it was.
    pub clock_is_behind: bool,
}

/// What is known about a card that was answered.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
struct State {
    stability: f32,
    fast: f32,
    difficulty: f32,
    answered: i64,
    due: i64,
    after: i64,
}

impl State {
    fn read(row: &Row) -> Sql<Option<State>> {
        let Some(stability) = row.get("stability")? else {
            return Ok(None);
        };
        Ok(Some(State {
            stability,
            fast: row.get("fast")?,
            difficulty: row.get("difficulty")?,
            answered: row.get("answered")?,
            due: row.get("due")?,
            after: row.get("after")?,
        }))
    }

    fn write(state: Option<&State>, db: &Connection, card: i64) -> Result<()> {
        one(db
            .prepare_cached(
                "UPDATE cards SET stability = ?2, fast = ?3, difficulty = ?4, answered = ?5,
                     due = ?6, after = ?7
                 WHERE id = ?1 AND deleted IS NULL",
            )?
            .execute(params![
                card,
                state.map(|s| s.stability),
                state.map(|s| s.fast),
                state.map(|s| s.difficulty),
                state.map(|s| s.answered),
                state.map(|s| s.due),
                state.map_or(0, |s| s.after),
            ]))
    }
}

/// What is known about a card without the answers that were given while the clock was wrong. In the
/// year 2099 every card seems to be known for ever, and nobody would see it again.
fn believable(db: &Connection, card: i64, state: Option<State>, now: Now) -> Result<Option<State>> {
    let mut query =
        db.prepare_cached("SELECT at, before FROM answers WHERE card = ?1 ORDER BY id")?;
    let answers: Vec<(i64, String)> = query
        .query_map([card], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<Sql<_>>()?;
    let too_late = now.timestamp() + A_DAY;
    let mut state = state;
    for (i, (at, before)) in answers.iter().enumerate().rev() {
        let earlier = answers[..i].iter().map(|(at, _)| *at);
        let newest = earlier.filter(|at| *at <= too_late).max();
        if *at <= too_late && newest.is_none_or(|newest| *at >= newest - A_DAY) {
            break;
        }
        state = read_state(before)?;
    }
    Ok(state)
}

/// The text is empty for a card that nobody had answered.
fn read_state(text: &str) -> Result<Option<State>> {
    if text.is_empty() {
        return Ok(None);
    }
    serde_json::from_str(text).map(Some).map_err(io_error)
}

/// What the state would be after each grade, and in how many days the card comes back.
fn all_grades(state: Option<&State>, aim: Aim, now: Now) -> Result<[(MemoryState, i64); 4]> {
    let known = state.map(|state| MemoryState {
        stability: state.stability,
        difficulty: state.difficulty,
        stability_fast: state.fast,
    });
    // Never less than nothing, also when the clock was set back.
    let since = state.map_or(0, |state| (now.timestamp() - state.answered).max(0));
    let since = since as f32 / A_DAY as f32;
    let next = FSRS::default()
        .next_states_with_elapsed_days(known, f32::from(aim.known) / 100.0, since)
        .map_err(|error: FSRSError| Error::Schedule(error.to_string()))?;
    let mut shortest = 1;
    let mut in_days = |interval: f32| {
        // Whoever knows it better never sees it earlier.
        shortest = (interval.round() as i64).clamp(shortest, LONGEST);
        shortest
    };
    Ok([
        (next.again.memory, 0),
        (next.hard.memory, in_days(next.hard.interval)),
        (next.good.memory, in_days(next.good.interval)),
        (next.easy.memory, in_days(next.easy.interval)),
    ])
}

/// Cards that have come back. A card that was answered "later than now" is one of them, or else it
/// would be gone until the wrong date is reached.
const IS_DUE: &str = "deleted IS NULL AND (due <= :today OR answered > :now + 86400)";

impl Study {
    pub fn aim(&self) -> Result<Aim> {
        Ok(aim(&self.db())?)
    }

    /// Numbers that make no sense are moved to the next one that does.
    pub fn set_aim(&self, aim: Aim) -> Result<()> {
        let known = aim.known.clamp(70, 97);
        let new = aim.new_a_day.min(999);
        self.change_db(|db| {
            db.execute(
                "INSERT OR REPLACE INTO about (name, value) VALUES ('known', ?1), ('new', ?2)",
                params![known, new],
            )?;
            Ok(())
        })
    }

    pub fn today(&self, now: Now) -> Result<Today> {
        let db = self.db();
        let today = number(day_of(now));
        let count = |sql: &str| -> Sql<u32> {
            db.prepare_cached(sql)?.query_row(
                &[(":today", &today), (":now", &now.timestamp())][..],
                |row| row.get(0),
            )
        };
        let due = count(&format!("SELECT count(*) FROM cards WHERE {IS_DUE}"))?;
        let all_new = "SELECT count(*) FROM cards WHERE deleted IS NULL AND due IS NULL";
        let all_new: u32 = db.query_row(all_new, [], |row| row.get(0))?;
        let new = all_new.min(new_left(&db, today)?);
        let answered = db.query_row(
            "SELECT count(DISTINCT card) FROM answers JOIN cards ON cards.id = card
             WHERE day = ?1 AND deleted IS NULL AND due > ?1",
            [today],
            |row| row.get(0),
        )?;
        let next: Option<i64> = db.query_row(
            "SELECT min(due) FROM cards WHERE deleted IS NULL AND due > ?1",
            [today],
            |row| row.get(0),
        )?;
        let more_tomorrow = all_new > new && aim(&db)?.new_a_day > 0;
        let next = if more_tomorrow { Some(today + 1) } else { next };
        let last: Option<i64> =
            db.query_row("SELECT max(answered) FROM cards", [], |row| row.get(0))?;
        Ok(Today {
            day: day(today),
            due,
            new,
            new_later: all_new - new,
            answered,
            next: next.map(day),
            clock_is_behind: last.is_some_and(|last| last > now.timestamp() + A_DAY),
        })
    }

    /// The card to be asked now, or `None` when today is done.
    pub fn next(&self, now: Now) -> Result<Option<Next>> {
        let db = self.db();
        let today = number(day_of(now));
        let new_left = new_left(&db, today)?;
        let sql = format!(
            "SELECT {COLUMNS}, stability, fast, difficulty, answered, due, after,
                 CASE WHEN due IS NULL THEN 2       -- new
                      WHEN after > :now THEN 3      -- was wrong a moment ago
                      WHEN after > 0 THEN 0         -- was wrong before
                      ELSE 1 END AS turn
             FROM cards
             WHERE {IS_DUE} OR (deleted IS NULL AND due IS NULL AND :new > 0)
             -- Within a day the cards are mixed, or else one answer gives away the next. New ones
             -- come in the order in which they were made.
             ORDER BY turn, after, due, CASE turn WHEN 1 THEN id * 2654435761 % 4294967296 END, id
             LIMIT 1"
        );
        let found = db
            .prepare_cached(&sql)?
            .query_row(
                &[
                    (":today", &today),
                    (":now", &now.timestamp()),
                    (":new", &i64::from(new_left)),
                ][..],
                |row| Ok((read(row)?, State::read(row)?)),
            )
            .optional()?;
        let Some((card, state)) = found else {
            return Ok(None);
        };
        let is_new = state.is_none();
        let state = believable(&db, card.id, state, now)?;
        let grades = all_grades(state.as_ref(), aim(&db)?, now)?;
        Ok(Some(Next {
            card,
            is_new,
            days: grades.map(|(_, days)| days),
        }))
    }

    /// Writes down how well it was known, and says on which day the card comes back.
    pub fn answer(&self, card: i64, grade: Grade, now: Now) -> Result<NaiveDate> {
        let today = number(day_of(now));
        self.change_db(|db| {
            let before = db
                .prepare_cached("SELECT * FROM cards WHERE id = ?1 AND deleted IS NULL")?
                .query_row([card], State::read)
                .optional()?
                .ok_or(Error::Gone)?;
            let known = believable(db, card, before, now)?;
            let [again, hard, good, easy] = all_grades(known.as_ref(), aim(db)?, now)?;
            let (memory, days) = match grade {
                Grade::Again => again,
                Grade::Hard => hard,
                Grade::Good => good,
                Grade::Easy => easy,
            };
            let after = State {
                stability: memory.stability,
                fast: memory.stability_fast,
                difficulty: memory.difficulty,
                answered: now.timestamp(),
                due: today + days,
                after: if days == 0 {
                    now.timestamp() + AGAIN_AFTER
                } else {
                    0
                },
            };
            State::write(Some(&after), db, card)?;
            let before = before.map(|before| serde_json::to_string(&before));
            let before = before.transpose().map_err(io_error)?.unwrap_or_default();
            db.prepare_cached(
                "INSERT INTO answers (card, at, day, grade, before) VALUES (?1, ?2, ?3, ?4, ?5)",
            )?
            .execute(params![card, now.timestamp(), today, grade as u8, before])?;
            Ok(day(after.due))
        })
    }

    /// Undoes the last answer of today, and says which card it was.
    pub fn take_back(&self, now: Now) -> Result<Option<i64>> {
        let today = number(day_of(now));
        self.change_db(|db| {
            let last: Option<(i64, i64, String)> = db
                .prepare_cached(
                    "SELECT answers.id, card, before FROM answers JOIN cards ON cards.id = card
                     WHERE day = ?1 AND deleted IS NULL ORDER BY answers.id DESC LIMIT 1",
                )?
                .query_row([today], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
                .optional()?;
            let Some((answer, card, before)) = last else {
                return Ok(None);
            };
            State::write(read_state(&before)?.as_ref(), db, card)?;
            db.execute("DELETE FROM answers WHERE id = ?1", [answer])?;
            Ok(Some(card))
        })
    }

    /// The cards of today, for somebody who wants to go through them once more.
    pub fn answered_today(&self, now: Now) -> Result<Vec<Card>> {
        let sql = format!(
            "SELECT {COLUMNS} FROM cards
                 JOIN (SELECT card, min(id) AS first FROM answers WHERE day = ?1 GROUP BY card)
                 ON card = cards.id
             WHERE deleted IS NULL ORDER BY first"
        );
        let db = self.db();
        let mut query = db.prepare_cached(&sql)?;
        let cards = query.query_map([number(day_of(now))], read)?;
        Ok(cards.collect::<Sql<_>>()?)
    }
}

fn io_error(error: serde_json::Error) -> Error {
    Error::Windows(error.into())
}

fn aim(db: &Connection) -> Sql<Aim> {
    let mut aim = Aim::default();
    let mut query = db.prepare_cached("SELECT name, value FROM about")?;
    let mut rows = query.query([])?;
    while let Some(row) = rows.next()? {
        match row.get_ref(0)?.as_str().unwrap_or_default() {
            "known" => aim.known = row.get(1)?,
            "new" => aim.new_a_day = row.get(1)?,
            _ => {}
        }
    }
    Ok(aim)
}

/// How many new cards may still come today.
fn new_left(db: &Connection, today: i64) -> Sql<u32> {
    let begun: u32 = db
        .prepare_cached("SELECT count(*) FROM answers WHERE day = ?1 AND before = ''")?
        .query_row([today], |row| row.get(0))?;
    Ok(aim(db)?.new_a_day.saturating_sub(begun))
}
