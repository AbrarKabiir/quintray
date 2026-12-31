//! Runs many jobs, a few at a time, and says what happens to each.

use std::fmt::Debug;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::convert::{Done, NextStep, Problem, Stage};
use crate::engines::Engines;
use crate::history::History;
use crate::process::Cancel;
use crate::sys;

/// With less than this, a new job waits for the ones that run.
const ENOUGH_MEMORY: u64 = 2 << 30;
/// How long a job that waits for memory sleeps before it looks again.
const LOOK_AGAIN: Duration = Duration::from_millis(500);

pub type JobId = u64;

/// Work that takes files and makes new ones. The queue does not know which work it is.
pub trait Task: Debug + Send + Sync {
    /// At least one. They are only ever read.
    fn inputs(&self) -> &[PathBuf];

    fn lane(&self) -> Lane;

    /// Makes one new file or one new folder, or nothing at all.
    fn run(
        &self,
        engines: &Engines,
        cancel: &Cancel,
        on_stage: &mut dyn FnMut(Stage),
    ) -> Result<Done, Problem>;
}

/// A list can hold jobs of different kinds in this way.
impl Task for Arc<dyn Task> {
    fn inputs(&self) -> &[PathBuf] {
        (**self).inputs()
    }

    fn lane(&self) -> Lane {
        (**self).lane()
    }

    fn run(
        &self,
        engines: &Engines,
        cancel: &Cancel,
        on_stage: &mut dyn FnMut(Stage),
    ) -> Result<Done, Problem> {
        (**self).run(engines, cancel, on_stage)
    }
}

/// Jobs in different lanes do not wait for each other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lane {
    /// Pictures, sounds, pages: work for one core.
    Small,
    /// Each takes the graphics chip or all cores.
    Videos,
    /// Each reads several pages at once.
    Scans,
    /// Word, PowerPoint, Excel and LibreOffice do not like company.
    Office,
}

#[derive(Debug, Clone, PartialEq)]
pub enum State {
    Queued,
    /// How much is done, from 0 to 1.
    Running(f32),
    Verifying,
    Done(Done),
    Failed {
        /// For the person.
        reason: String,
        next: NextStep,
        /// Nothing is wrong: the original can be sent as it is.
        fine: bool,
        /// The size it can have, when the limit is out of reach.
        smallest: Option<u64>,
        /// What the engine said.
        log: String,
    },
    Cancelled,
}

impl State {
    fn works(&self) -> bool {
        matches!(self, State::Running(_) | State::Verifying)
    }

    /// Nothing will change by itself any more.
    pub fn is_final(&self) -> bool {
        !self.works() && *self != State::Queued
    }
}

#[derive(Debug, Clone)]
pub struct Job {
    pub id: JobId,
    pub task: Arc<dyn Task>,
    pub state: State,
}

/// How much may happen at once.
#[derive(Clone)]
pub struct Limits {
    /// Everything small, such as pictures, sounds and pages.
    pub pictures: usize,
    pub videos: usize,
    pub free_memory: Arc<dyn Fn() -> u64 + Send + Sync>,
}

impl std::fmt::Debug for Limits {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{} pictures, {} videos", self.pictures, self.videos)
    }
}

impl Limits {
    /// One core stays free for the person. A video uses all the others by itself.
    pub fn for_this_pc() -> Self {
        let cores = sys::physical_cores()
            .or_else(|| Some(thread::available_parallelism().ok()?.get() / 2))
            .unwrap_or(2);
        Limits {
            pictures: cores.saturating_sub(1).max(1),
            videos: 1,
            free_memory: Arc::new(|| sys::free_memory().unwrap_or(ENOUGH_MEMORY)),
        }
    }
}

struct Entry {
    job: Job,
    /// The line in the history.
    record: i64,
    lane: Lane,
    cancel: Cancel,
}

/// What a worker takes with it.
struct Work {
    id: JobId,
    record: i64,
    task: Arc<dyn Task>,
    cancel: Cancel,
}

struct Shared {
    engines: Engines,
    limits: Limits,
    history: Arc<History>,
    on_change: Box<dyn Fn(&Job) + Send + Sync>,
    list: Mutex<List>,
    /// Rings when there may be something to do, or nothing left to do.
    bell: Condvar,
}

#[derive(Default)]
struct List {
    entries: Vec<Entry>,
    last_id: JobId,
    closing: bool,
}

/// The jobs of this session. Dropping it stops the engines and waits until they are gone.
pub struct Queue {
    shared: Arc<Shared>,
    /// Empty after `stop`.
    workers: Mutex<Vec<JoinHandle<()>>>,
}

impl std::fmt::Debug for Queue {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "a queue with {} jobs", self.shared.list().entries.len())
    }
}

impl Queue {
    /// `on_change` hears of every change, in order. It must be quick and must not call the queue.
    pub fn new(
        engines: Engines,
        limits: Limits,
        history: Arc<History>,
        on_change: impl Fn(&Job) + Send + Sync + 'static,
    ) -> Self {
        let lanes = [
            vec![Lane::Small; limits.pictures],
            vec![Lane::Videos; limits.videos],
            vec![Lane::Scans, Lane::Office],
        ]
        .concat();
        let shared = Arc::new(Shared {
            engines,
            limits,
            history,
            on_change: Box::new(on_change),
            list: Mutex::default(),
            bell: Condvar::new(),
        });
        let start = |lane| {
            let shared = Arc::clone(&shared);
            thread::spawn(move || shared.work(lane))
        };
        let workers = Mutex::new(lanes.into_iter().map(start).collect());
        Queue { shared, workers }
    }

    pub fn add<T: Task + 'static>(&self, tasks: Vec<T>) -> Vec<JobId> {
        let first = {
            let mut list = self.shared.list();
            let first = list.last_id + 1;
            list.last_id += tasks.len() as JobId;
            first
        };
        let ids: Vec<_> = (first..).take(tasks.len()).collect();
        self.add_as(ids.iter().copied().zip(tasks).collect());
        ids
    }

    /// The same with numbers that somebody else has chosen. No number may be used twice.
    pub fn add_as<T: Task + 'static>(&self, numbered: Vec<(JobId, T)>) {
        let (ids, tasks): (Vec<_>, Vec<_>) = numbered.into_iter().unzip();
        // The files are looked at before the list is locked, because a drive can be slow.
        let lanes: Vec<Lane> = tasks.iter().map(Task::lane).collect();
        let records = self.shared.history.add(&tasks);
        let mut list = self.shared.list();
        let work = ids.into_iter().zip(tasks).zip(lanes).zip(records);
        for (((id, task), lane), record) in work {
            list.last_id = list.last_id.max(id);
            let job = Job {
                id,
                task: Arc::new(task),
                state: State::Queued,
            };
            (self.shared.on_change)(&job);
            let mut entry = Entry {
                job,
                record,
                lane,
                cancel: Cancel::default(),
            };
            if list.closing {
                self.shared.set(&mut entry, State::Cancelled);
            }
            list.entries.push(entry);
        }
        self.shared.bell.notify_all();
    }

    pub fn cancel(&self, id: JobId) {
        self.cancel_if(|job| job.id == id);
    }

    pub fn cancel_all(&self) {
        self.cancel_if(|_| true);
    }

    fn cancel_if(&self, chosen: impl Fn(&Job) -> bool) {
        let mut list = self.shared.list();
        for entry in list.entries.iter_mut().filter(|e| chosen(&e.job)) {
            entry.cancel.cancel();
            if entry.job.state == State::Queued {
                self.shared.set(entry, State::Cancelled);
            }
        }
        self.shared.bell.notify_all();
    }

    /// Puts a failed or cancelled job back into the queue.
    pub fn retry(&self, id: JobId) {
        let mut list = self.shared.list();
        let again = |state: &State| matches!(state, State::Failed { .. } | State::Cancelled);
        if let Some(entry) = list
            .entries
            .iter_mut()
            .find(|e| e.job.id == id && again(&e.job.state))
        {
            entry.cancel = Cancel::default();
            entry.lane = entry.job.task.lane();
            self.shared.set(entry, State::Queued);
            self.shared.bell.notify_all();
        }
    }

    pub fn jobs(&self) -> Vec<Job> {
        let list = self.shared.list();
        list.entries.iter().map(|e| e.job.clone()).collect()
    }

    pub fn forget_finished(&self) {
        self.shared
            .list()
            .entries
            .retain(|e| !e.job.state.is_final());
    }

    pub fn is_busy(&self) -> bool {
        let list = self.shared.list();
        list.entries.iter().any(|e| !e.job.state.is_final())
    }

    /// Cancels everything and returns when the last engine is gone. Nothing starts after this.
    pub fn stop(&self) {
        self.shared.list().closing = true;
        self.cancel_all();
        let mut workers = self.workers.lock().unwrap_or_else(PoisonError::into_inner);
        for worker in workers.drain(..) {
            // A worker that panicked has nothing left to stop.
            let _ = worker.join();
        }
    }

    /// Returns when every job has ended.
    pub fn wait(&self) {
        let mut list = self.shared.list();
        while list.entries.iter().any(|e| !e.job.state.is_final()) {
            list = self.shared.sleep(list);
        }
    }
}

impl Drop for Queue {
    fn drop(&mut self) {
        self.stop();
    }
}

impl Shared {
    /// A panic in another thread does not make the list wrong, so it is used anyway.
    fn list(&self) -> MutexGuard<'_, List> {
        self.list.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn sleep<'a>(&self, list: MutexGuard<'a, List>) -> MutexGuard<'a, List> {
        let woken = self.bell.wait(list);
        woken.unwrap_or_else(PoisonError::into_inner)
    }

    fn set(&self, entry: &mut Entry, state: State) {
        // Progress is not history.
        if std::mem::discriminant(&entry.job.state) != std::mem::discriminant(&state) {
            self.history.set(entry.record, &state);
        }
        entry.job.state = state;
        (self.on_change)(&entry.job);
    }

    fn set_by_id(&self, id: JobId, state: State) {
        let mut list = self.list();
        if let Some(entry) = list.entries.iter_mut().find(|e| e.job.id == id) {
            self.set(entry, state);
        }
    }

    /// The life of one worker.
    fn work(&self, lane: Lane) {
        while let Some(work) = self.next(lane) {
            let id = work.id;
            let mut on_stage = |stage| {
                let state = match stage {
                    Stage::Naming(partial) => return self.history.reserve(work.record, &partial),
                    Stage::Converting(share) => State::Running(share),
                    Stage::Checking => State::Verifying,
                };
                self.set_by_id(id, state);
            };
            let job = || work.task.run(&self.engines, &work.cancel, &mut on_stage);
            let state = match catch_unwind(AssertUnwindSafe(job)) {
                Ok(Ok(done)) => State::Done(done),
                Ok(Err(Problem::Cancelled)) => State::Cancelled,
                Ok(Err(problem)) => State::Failed {
                    reason: problem.to_string(),
                    next: problem.next(),
                    fine: problem.is_fine(),
                    smallest: problem.smallest(),
                    log: problem.log().to_owned(),
                },
                Err(_) => State::Failed {
                    reason: "Quintray made a mistake with this file.".into(),
                    next: NextStep::OtherFormat,
                    fine: false,
                    smallest: None,
                    log: "panic".into(),
                },
            };
            self.set_by_id(id, state);
            self.bell.notify_all();
        }
    }

    /// Sleeps until there is a job for this lane. `None` means that the program is closing.
    fn next(&self, lane: Lane) -> Option<Work> {
        let mut list = self.list();
        loop {
            if list.closing {
                return None;
            }
            let others = list.entries.iter().any(|e| e.job.state.works());
            let mine = |e: &&mut Entry| e.lane == lane && e.job.state == State::Queued;
            let Some(entry) = list.entries.iter_mut().find(mine) else {
                list = self.sleep(list);
                continue;
            };
            // Alone it may always start, or a PC with little memory would wait for ever.
            if others && (self.limits.free_memory)() < ENOUGH_MEMORY {
                let woken = self.bell.wait_timeout(list, LOOK_AGAIN);
                list = woken.unwrap_or_else(PoisonError::into_inner).0;
                continue;
            }
            self.set(entry, State::Running(0.0));
            return Some(Work {
                id: entry.job.id,
                record: entry.record,
                task: Arc::clone(&entry.job.task),
                cancel: entry.cancel.clone(),
            });
        }
    }
}
