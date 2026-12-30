//! What happened to every job, kept in a small database.
//!
//! No conversion fails because the history does. An error here only means that a line is missing.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, params};

use crate::output;
use crate::queue::{State, Task};

/// Older jobs are dropped at the next start.
const KEEP: u32 = 5000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Where the new file is, or the folder with the new files.
    Done(PathBuf),
    /// Why there is none.
    Failed(String),
    Cancelled,
}

/// A job that has ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    /// Stays the same as long as the line is there.
    pub id: i64,
    /// The first file that went in.
    pub input: PathBuf,
    /// How many more there were.
    pub others: u32,
    pub outcome: Outcome,
    /// Seconds since 1970.
    pub ended: i64,
}

#[derive(Debug)]
pub struct History {
    /// `None` when even a database in memory did not work.
    db: Mutex<Option<Connection>>,
    /// Which run of Quintray the new jobs belong to.
    session: String,
}

type Sql<T> = rusqlite::Result<T>;

impl History {
    /// Opens the database or makes a new one. A broken one is put aside, not deleted.
    pub(crate) fn open(path: &Path, session: &str) -> io::Result<Self> {
        let try_it = || {
            let db = Connection::open(path)?;
            prepare(&db)?;
            Ok(db)
        };
        let db = try_it().or_else(|_: rusqlite::Error| {
            let aside = format!("history.db.broken-{}", now());
            fs::rename(path, path.with_file_name(aside))?;
            try_it().map_err(io::Error::other)
        })?;
        Ok(History {
            db: Mutex::new(Some(db)),
            session: session.to_owned(),
        })
    }

    /// Forgets everything at the end. For tests, and for a PC with no place to write.
    pub fn in_memory() -> Self {
        let db = Connection::open_in_memory();
        History {
            db: Mutex::new(db.and_then(|db| prepare(&db).map(|()| db)).ok()),
            session: String::new(),
        }
    }

    /// `None` when something went wrong. One missing line is better than a stopped job.
    fn with<T>(&self, work: impl FnOnce(&mut Connection) -> Sql<T>) -> Option<T> {
        let mut db = self.db.lock().unwrap_or_else(PoisonError::into_inner);
        work(db.as_mut()?).ok()
    }

    /// Writes down all jobs of a batch in one go. The numbers are for `set` and `reserve`.
    pub(crate) fn add<T: Task>(&self, tasks: &[T]) -> Vec<i64> {
        self.with(|db| {
            let batch = db.transaction()?;
            let mut ids = Vec::new();
            for task in tasks {
                let first = task.inputs().first().map(|path| path.to_string_lossy());
                let others = task.inputs().len().saturating_sub(1);
                let others = u32::try_from(others).unwrap_or(u32::MAX);
                batch
                    .prepare_cached(
                        "INSERT INTO jobs (session, input, others, state)
                             VALUES (?1, ?2, ?3, 'queued')",
                    )?
                    .execute(params![self.session, first.unwrap_or_default(), others])?;
                ids.push(batch.last_insert_rowid());
            }
            batch.commit()?;
            Ok(ids)
        })
        .unwrap_or_else(|| vec![0; tasks.len()])
    }

    pub(crate) fn set(&self, id: i64, state: &State) {
        let output;
        let (name, output, reason, log) = match state {
            State::Queued => ("queued", None, None, None),
            State::Running(_) | State::Verifying => ("running", None, None, None),
            State::Done(done) => {
                output = done.path.to_string_lossy();
                ("done", Some(output.as_ref()), None, None)
            }
            State::Failed { reason, log, .. } => ("failed", None, Some(reason), Some(log)),
            State::Cancelled => ("cancelled", None, None, None),
        };
        // A job that goes on running keeps its start time and the name of its half-made file.
        self.with(|db| {
            db.execute(
                "UPDATE jobs SET state = ?2, output = ?3, reason = ?4, log = ?5, partial = NULL,
                     changed = ?6 WHERE id = ?1 AND state <> ?2",
                params![id, name, output, reason, log, now()],
            )
        });
    }

    /// Says which half-made file this job is about to create.
    pub(crate) fn reserve(&self, id: i64, partial: &Path) {
        self.with(|db| {
            db.execute(
                "UPDATE jobs SET partial = ?2 WHERE id = ?1",
                params![id, partial.to_string_lossy()],
            )
        });
    }

    /// The jobs that have ended, newest first.
    pub fn recent(&self, most: u32) -> Vec<Record> {
        self.with(|db| {
            db.prepare(
                "SELECT input, state, output, reason, changed, id, others FROM jobs
                 WHERE state IN ('done', 'failed', 'cancelled')
                 ORDER BY changed DESC, id DESC LIMIT ?1",
            )?
            .query_map([most], |row| {
                let text = |i| {
                    row.get::<_, Option<String>>(i)
                        .map(Option::unwrap_or_default)
                };
                Ok(Record {
                    id: row.get(5)?,
                    input: text(0)?.into(),
                    others: row.get(6)?,
                    outcome: match text(1)?.as_str() {
                        "done" => Outcome::Done(text(2)?.into()),
                        "failed" => Outcome::Failed(text(3)?),
                        _ => Outcome::Cancelled,
                    },
                    ended: row.get(4)?,
                })
            })?
            .collect()
        })
        .unwrap_or_default()
    }

    /// Forgets the jobs that have ended. No file is touched.
    pub fn clear(&self) {
        self.with(|db| {
            db.execute(
                "DELETE FROM jobs WHERE state IN ('done', 'failed', 'cancelled')",
                [],
            )
        });
    }

    /// Every session with jobs that never ended.
    pub(crate) fn unfinished_sessions(&self) -> Vec<String> {
        self.with(|db| {
            db.prepare("SELECT DISTINCT session FROM jobs WHERE state IN ('queued', 'running')")?
                .query_map([], |row| row.get(0))?
                .collect()
        })
        .unwrap_or_default()
    }

    /// Ends the jobs of a session that was killed, and removes what they were making.
    pub(crate) fn recover(&self, session: &str) {
        self.with(|db| {
            let half_made: Vec<(String, i64)> = db
                .prepare(
                    "SELECT partial, changed FROM jobs
                     WHERE session = ?1 AND state = 'running' AND partial IS NOT NULL",
                )?
                .query_map([session], |row| Ok((row.get(0)?, row.get(1)?)))?
                .collect::<Sql<_>>()?;
            for (partial, started) in half_made {
                let partial = Path::new(&partial);
                let is_partial = partial.to_string_lossy().ends_with(output::PARTIAL);
                if is_partial && is_ours(partial, started) && !is_in_use(db, session, partial)? {
                    output::remove(partial, |file| is_ours(file, started));
                }
            }
            db.execute(
                "UPDATE jobs SET state = 'failed', partial = NULL, changed = ?2,
                     reason = 'Quintray was closed before this file was ready.'
                 WHERE session = ?1 AND state IN ('queued', 'running')",
                params![session, now()],
            )
        });
    }
}

/// The name was written down just before the file was made. A file that is older than the job
/// belongs to the person and only has the same name.
fn is_ours(made: &Path, started: i64) -> bool {
    let created = fs::metadata(made).and_then(|m| m.created());
    created.map_or(0, seconds) >= started
}

fn is_in_use(db: &Connection, session: &str, partial: &Path) -> Sql<bool> {
    db.query_row(
        "SELECT EXISTS (SELECT 1 FROM jobs
             WHERE partial = ?1 AND session <> ?2 AND state = 'running')",
        params![partial.to_string_lossy(), session],
        |row| row.get(0),
    )
}

fn prepare(db: &Connection) -> Sql<()> {
    db.busy_timeout(Duration::from_secs(5))?;
    // The window and the command line may write at the same time.
    db.pragma_update(None, "journal_mode", "WAL")?;
    db.pragma_update(None, "synchronous", "NORMAL")?;
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS jobs (
             id      INTEGER PRIMARY KEY,
             session TEXT NOT NULL,
             input   TEXT NOT NULL,
             state   TEXT NOT NULL,
             partial TEXT,
             output  TEXT,
             reason  TEXT,
             log     TEXT,
             changed INTEGER NOT NULL DEFAULT 0
         );
         CREATE INDEX IF NOT EXISTS by_state ON jobs (state, changed);",
    )?;
    // Version 0.1 had one file for each job. A program of that version can still use the table.
    let columns = "SELECT count(*) FROM pragma_table_info('jobs') WHERE name = 'others'";
    if db.query_row(columns, [], |row| row.get::<_, u32>(0))? == 0 {
        let add = "ALTER TABLE jobs ADD COLUMN others INTEGER NOT NULL DEFAULT 0";
        // Another Quintray may have added it a moment ago, which is as good.
        if let Err(error) = db.execute(add, [])
            && !error.to_string().contains("duplicate column")
        {
            return Err(error);
        }
    }
    db.execute(
        "DELETE FROM jobs WHERE state NOT IN ('queued', 'running')
             AND id <= (SELECT max(id) FROM jobs) - ?1",
        [KEEP],
    )?;
    Ok(())
}

fn seconds(time: SystemTime) -> i64 {
    let since = time.duration_since(UNIX_EPOCH).unwrap_or_default();
    i64::try_from(since.as_secs()).unwrap_or(i64::MAX)
}

fn now() -> i64 {
    seconds(SystemTime::now())
}
