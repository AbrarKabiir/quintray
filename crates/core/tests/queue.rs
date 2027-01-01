//! Many jobs at once, with real files.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::{Workplace, ffmpeg, fixture};
use quintray_core::convert::{Done, NextStep, Problem, Request, Stage};
use quintray_core::engines::Engines;
use quintray_core::formats::Format::{self, Mp3, Mp4, Png, Webm, Webp};
use quintray_core::history::{History, Outcome};
use quintray_core::output::Output;
use quintray_core::process::Cancel;
use quintray_core::queue::{Job, JobId, Lane, Limits, Queue, State, Task};

/// What the queue told us, in the order in which it did.
#[derive(Clone, Default)]
struct Told(Arc<Mutex<Vec<(JobId, State)>>>);

impl Told {
    fn all(&self) -> Vec<(JobId, State)> {
        self.0.lock().unwrap().clone()
    }

    /// The states of one job, without the numbers in between.
    fn path(&self, id: JobId) -> Vec<&'static str> {
        let mut path: Vec<_> = self
            .all()
            .iter()
            .filter(|(i, _)| *i == id)
            .map(|(_, state)| name(state))
            .collect();
        path.dedup();
        path
    }

    /// The most jobs that worked at the same moment, of those that `counts`.
    fn most_at_once(&self, counts: impl Fn(JobId) -> bool) -> usize {
        let mut working = HashMap::new();
        let mut most = 0;
        for (id, state) in self.all() {
            let works = matches!(state, State::Running(_) | State::Verifying);
            working.insert(id, works && counts(id));
            most = most.max(working.values().filter(|w| **w).count());
        }
        most
    }
}

fn name(state: &State) -> &'static str {
    match state {
        State::Queued => "queued",
        State::Running(_) => "running",
        State::Verifying => "verifying",
        State::Done { .. } => "done",
        State::Failed { .. } => "failed",
        State::Cancelled => "cancelled",
    }
}

const PLENTY: u64 = 64 << 30;

fn limits(pictures: usize) -> Limits {
    Limits {
        pictures,
        videos: 1,
        free_memory: Arc::new(|| PLENTY),
    }
}

fn start(work: &Workplace, limits: Limits) -> (Queue, Told) {
    let told = Told::default();
    let list = told.clone();
    let history = Arc::new(History::in_memory());
    let queue = Queue::new(work.engines.clone(), limits, history, move |job: &Job| {
        list.0.lock().unwrap().push((job.id, job.state.clone()));
    });
    (queue, told)
}

fn ask(work: &Workplace, input: &Path, to: Format) -> Request {
    Request {
        input: input.to_owned(),
        to,
        folder: work.folder().to_owned(),
        smallest: false,
    }
}

fn states(queue: &Queue) -> Vec<&'static str> {
    queue.jobs().iter().map(|job| name(&job.state)).collect()
}

fn long_video(work: &Workplace) -> std::path::PathBuf {
    let path = work.input("long.mp4", b"");
    let source = ["-f", "lavfi", "-i", "testsrc2=s=1280x720:r=30:d=20"];
    let fast = ["-preset", "ultrafast", "-pix_fmt", "yuv420p"];
    ffmpeg(&[&source[..], &fast, &[path.to_str().unwrap()]].concat());
    path
}

fn until(what: &str, ready: impl Fn() -> bool) {
    let start = Instant::now();
    while !ready() {
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "waited for: {what}"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_job_goes_through_every_state() {
    let work = Workplace::new();
    let (queue, told) = start(&work, limits(2));
    let ids = queue.add(vec![
        ask(&work, &fixture("photo.jpg"), Png),
        ask(&work, &fixture("clip.mp4"), Webm),
        ask(&work, &work.input("notes.jpg", b"not a photo"), Png),
    ]);
    queue.wait();
    assert_eq!(
        told.path(ids[0]),
        ["queued", "running", "verifying", "done"]
    );
    assert_eq!(
        told.path(ids[1]),
        ["queued", "running", "verifying", "done"]
    );
    assert_eq!(told.path(ids[2]), ["queued", "running", "failed"]);
    let State::Failed { reason, .. } = &queue.jobs()[2].state else {
        panic!("{:?}", queue.jobs()[2]);
    };
    assert_eq!(reason, "Quintray does not know this kind of file.");
}

#[test]
fn a_failure_carries_the_log_of_the_engine() {
    let work = Workplace::new();
    let (queue, _) = start(&work, limits(2));
    let bytes = fs::read(fixture("photo.png")).unwrap();
    let cut = work.input("cut.png", &bytes[..bytes.len() / 2]);
    queue.add(vec![ask(&work, &cut, Webp)]);
    queue.wait();
    let State::Failed { reason, log, .. } = &queue.jobs()[0].state else {
        panic!("{:?}", queue.jobs()[0]);
    };
    assert_eq!(reason, "This file is damaged or cut off.");
    assert!(!log.is_empty());
}

#[test]
fn the_limits_hold_and_both_kinds_run_side_by_side() {
    let work = Workplace::new();
    let (queue, told) = start(&work, limits(3));
    let videos = queue.add(vec![
        ask(&work, &fixture("clip.mp4"), Webm),
        ask(&work, &fixture("clip.mkv"), Webm),
        ask(&work, &fixture("clip.mov"), Mp3),
    ]);
    let pictures = queue.add(vec![ask(&work, &fixture("photo.jpg"), Png); 12]);
    queue.wait();
    assert_eq!(states(&queue), ["done"; 15]);
    assert_eq!(told.most_at_once(|id| videos.contains(&id)), 1);
    assert_eq!(told.most_at_once(|id| pictures.contains(&id)), 3);
    assert!(told.most_at_once(|_| true) > 3);
    // Twelve times the same name, and every file is still there.
    assert_eq!(work.files().len(), 15);
}

#[test]
fn cancel_works_in_every_state() {
    let work = Workplace::new();
    let (queue, told) = start(&work, limits(1));
    let video = long_video(&work);
    let ids = queue.add(vec![ask(&work, &video, Webm), ask(&work, &video, Webm)]);
    until("the first one to run", || {
        told.path(ids[0]).contains(&"running")
    });
    queue.cancel(ids[1]);
    assert_eq!(states(&queue), ["running", "cancelled"]);
    queue.cancel(ids[0]);
    queue.wait();
    assert_eq!(states(&queue), ["cancelled"; 2]);
    assert_eq!(told.path(ids[1]), ["queued", "cancelled"]);
    assert!(work.files().is_empty());
    // A finished job stays finished.
    let done = queue.add(vec![ask(&work, &fixture("photo.jpg"), Png)]);
    queue.wait();
    queue.cancel(done[0]);
    assert_eq!(states(&queue)[2], "done");
}

#[test]
fn cancel_all_empties_the_queue() {
    let work = Workplace::new();
    let (queue, _) = start(&work, limits(2));
    queue.add(vec![ask(&work, &long_video(&work), Webm); 3]);
    queue.add(vec![ask(&work, &fixture("photo.jpg"), Png); 40]);
    queue.cancel_all();
    queue.wait();
    let left = states(&queue);
    assert!(
        left.iter().all(|s| ["cancelled", "done"].contains(s)),
        "{left:?}"
    );
    assert!(left.contains(&"cancelled"));
    let done = left.iter().filter(|s| **s == "done").count();
    assert_eq!(work.files().len(), done);
}

#[test]
fn a_failed_job_can_be_tried_again() {
    let work = Workplace::new();
    let (queue, told) = start(&work, limits(2));
    let input = work.input("photo.jpg", b"still being copied");
    let id = queue.add(vec![ask(&work, &input, Png)])[0];
    queue.wait();
    assert_eq!(states(&queue), ["failed"]);
    fs::copy(fixture("photo.jpg"), &input).unwrap();
    queue.retry(id);
    queue.wait();
    assert_eq!(states(&queue), ["done"]);
    let path = [
        "queued",
        "running",
        "failed",
        "queued",
        "running",
        "verifying",
        "done",
    ];
    assert_eq!(told.path(id), path);
    // Nothing happens to a job that is done.
    queue.retry(id);
    assert_eq!(states(&queue), ["done"]);
}

#[test]
fn with_little_memory_one_job_runs_at_a_time() {
    let work = Workplace::new();
    let memory = Arc::new(AtomicU64::new(1 << 30));
    let look = memory.clone();
    let mut few = limits(4);
    few.free_memory = Arc::new(move || look.load(Ordering::Relaxed));
    let (queue, told) = start(&work, few);
    queue.add(vec![ask(&work, &fixture("photo.jpg"), Png); 5]);
    queue.wait();
    // It goes on slowly. A PC that never has 2 GB free still gets its files.
    assert_eq!(states(&queue), ["done"; 5]);
    assert_eq!(told.most_at_once(|_| true), 1);

    memory.store(PLENTY, Ordering::Relaxed);
    let more = queue.add(vec![ask(&work, &fixture("photo.jpg"), Png); 8]);
    queue.wait();
    assert!(told.most_at_once(|id| more.contains(&id)) > 1);
}

#[test]
fn closing_stops_everything_and_leaves_nothing() {
    let work = Workplace::new();
    let (queue, told) = start(&work, limits(2));
    let video = long_video(&work);
    let ids = queue.add(vec![ask(&work, &video, Webm), ask(&work, &video, Mp4)]);
    until("the video to run", || {
        told.path(ids[0]).contains(&"running")
    });
    let closed = Instant::now();
    drop(queue);
    assert!(
        closed.elapsed() < Duration::from_secs(1),
        "{:?}",
        closed.elapsed()
    );
    assert!(work.files().is_empty());
}

#[test]
fn finished_jobs_can_be_put_away() {
    let work = Workplace::new();
    let (queue, _) = start(&work, limits(2));
    queue.add(vec![ask(&work, &fixture("photo.jpg"), Png)]);
    queue.wait();
    let next = queue.add(vec![ask(&work, &long_video(&work), Webm)]);
    queue.forget_finished();
    assert_eq!(queue.jobs().iter().map(|j| j.id).collect::<Vec<_>>(), next);
}

#[test]
fn the_limits_fit_this_pc() {
    let limits = Limits::for_this_pc();
    let threads = std::thread::available_parallelism().unwrap().get();
    assert!(limits.pictures >= 1 && limits.pictures < threads);
    assert_eq!(limits.videos, 1);
    let free = (limits.free_memory)();
    assert!(free > 100 << 20 && free < 1 << 42, "{free}");
}

/// The window needs to know the number before the first news about it can arrive.
#[test]
fn the_numbers_can_be_chosen_outside() {
    let work = Workplace::new();
    let (queue, told) = start(&work, limits(2));
    queue.add_as(vec![
        (70, ask(&work, &fixture("photo.jpg"), Png)),
        (
            90,
            ask(&work, &work.input("notes.jpg", b"not a photo"), Png),
        ),
    ]);
    // The queue goes on counting after them.
    let ids = queue.add(vec![ask(&work, &fixture("photo.jpg"), Webp)]);
    assert_eq!(ids, [91]);
    queue.wait();
    assert_eq!(told.path(70).last(), Some(&"done"));
    assert_eq!(told.path(90).last(), Some(&"failed"));
}

/// A failure is not the end of the road.
#[test]
fn a_failure_says_what_would_help() {
    let work = Workplace::new();
    let (queue, _) = start(&work, limits(2));
    let bytes = fs::read(fixture("photo.png")).unwrap();
    let cut = work.input("cut.png", &bytes[..bytes.len() / 2]);
    let mut nowhere = ask(&work, &fixture("photo.jpg"), Png);
    nowhere.folder = work.folder().join("nowhere");
    queue.add(vec![
        ask(&work, &cut, Webp),
        nowhere,
        ask(&work, &work.folder().join("never.jpg"), Png),
        ask(&work, &fixture("silent.mp4"), Mp3),
    ]);
    queue.wait();
    let next: Vec<_> = queue
        .jobs()
        .iter()
        .map(|job| match job.state {
            State::Failed { next, .. } => next,
            _ => panic!("{job:?}"),
        })
        .collect();
    let hoped = [
        NextStep::OtherCopy,
        NextStep::OtherFolder,
        NextStep::Again,
        NextStep::None,
    ];
    assert_eq!(next, hoped);
}

#[test]
fn a_missing_engine_is_the_thing_to_repair() {
    let work = Workplace::with(Engines::at("Z:/no engines here"));
    let (queue, _) = start(&work, limits(2));
    queue.add(vec![
        ask(&work, &fixture("photo.jpg"), Png),
        ask(&work, &fixture("clip.mp4"), Webm),
    ]);
    queue.wait();
    for job in queue.jobs() {
        assert!(
            matches!(
                &job.state,
                State::Failed {
                    next: NextStep::Engine,
                    ..
                }
            ),
            "{job:?}"
        );
    }
}

/// The window closes: whatever runs has to be gone before the program is.
#[test]
fn a_queue_that_stopped_has_nothing_left_and_starts_nothing() {
    let work = Workplace::new();
    let (queue, _) = start(&work, limits(2));
    assert!(!queue.is_busy());
    let video = long_video(&work);
    queue.add(vec![
        ask(&work, &video, Webm),
        ask(&work, &fixture("photo.jpg"), Png),
        ask(&work, &video, Webm),
    ]);
    until("a half-made file", || !work.files().is_empty());
    assert!(queue.is_busy());
    let clock = Instant::now();
    queue.stop();
    assert!(clock.elapsed() < Duration::from_secs(2));
    assert!(!queue.is_busy());
    let left = work.files();
    let half_made = |f: &&std::path::PathBuf| f.extension().is_some_and(|e| e == "partial");
    assert_eq!(left.iter().filter(half_made).count(), 0, "{left:?}");

    // A click that came too late is not forgotten in a queue that nobody works on.
    queue.add(vec![ask(&work, &fixture("photo.jpg"), Webp)]);
    assert_eq!(states(&queue).last(), Some(&"cancelled"));
    queue.stop();
}

/// The smallest job with many files: puts a copy of each into one new folder.
#[derive(Debug, Clone)]
struct Gather {
    inputs: Vec<PathBuf>,
    folder: PathBuf,
    /// Ends like this after the last file.
    ending: fn(&Cancel) -> Option<Problem>,
}

impl Task for Gather {
    fn inputs(&self) -> &[PathBuf] {
        &self.inputs
    }

    fn lane(&self) -> Lane {
        Lane::Small
    }

    fn run(
        &self,
        _: &Engines,
        cancel: &Cancel,
        on_stage: &mut dyn FnMut(Stage),
    ) -> Result<Done, Problem> {
        let output = Output::announced_folder(&self.folder, "All of them", &mut |partial| {
            on_stage(Stage::Naming(partial.to_owned()));
        })?;
        for input in &self.inputs {
            let name = input.file_name().unwrap();
            fs::copy(input, output.partial().join(name))?;
        }
        on_stage(Stage::Checking);
        // "All of them.partial" becomes "All of them". Another job may have finished its own already.
        let ready = output.partial().with_extension("");
        assert!(!ready.exists(), "{} came too early", ready.display());
        if let Some(problem) = (self.ending)(cancel) {
            return Err(problem);
        }
        Ok(Done {
            path: output.finish()?,
            proof: "All copied.".into(),
            notes: Vec::new(),
            ..Done::default()
        })
    }
}

fn gather(work: &Workplace, ending: fn(&Cancel) -> Option<Problem>) -> Gather {
    let names = ["photo.jpg", "clip.mp4", "notes.pdf"];
    Gather {
        inputs: names.map(fixture).to_vec(),
        folder: work.folder().to_owned(),
        ending,
    }
}

#[test]
fn many_files_go_in_and_many_come_out_in_one_folder() {
    let work = Workplace::new();
    let history = Arc::new(History::in_memory());
    let queue = Queue::new(
        work.engines.clone(),
        limits(2),
        Arc::clone(&history),
        |_| {},
    );
    // Two at once, and a photo beside them: each finds a name of its own.
    queue.add(vec![gather(&work, |_| None); 2]);
    queue.add(vec![ask(&work, &fixture("photo.jpg"), Png)]);
    queue.wait();
    assert_eq!(states(&queue), ["done"; 3]);
    let folders = ["All of them", "All of them (2)"].map(|name| work.folder().join(name));
    assert_eq!(work.files()[..2], folders);
    for folder in &folders {
        assert_eq!(fs::read_dir(folder).unwrap().count(), 3);
    }

    let past = history.recent(10);
    let gathered = past
        .iter()
        .find(|r| r.outcome == Outcome::Done(folders[0].clone()));
    let gathered = gathered.expect("the folder is in the history");
    assert_eq!(gathered.input, fixture("photo.jpg"));
    assert_eq!(gathered.others, 2, "and two more files");
    let photo = past.iter().find(|r| r.others == 0);
    assert!(photo.is_some(), "{past:?}");
}

#[test]
fn a_folder_that_did_not_pass_never_appears() {
    let work = Workplace::new();
    let (queue, _) = start(&work, limits(2));
    queue.add(vec![
        gather(&work, |_| Some(Problem::CheckFailed("one is wrong".into()))),
        gather(&work, |cancel| {
            while !cancel.is_cancelled() {
                std::thread::sleep(Duration::from_millis(5));
            }
            Some(Problem::Cancelled)
        }),
        gather(&work, |_| panic!("a mistake")),
    ]);
    until("one is left", || {
        states(&queue).iter().filter(|s| **s == "failed").count() == 2
    });
    queue.cancel_all();
    queue.wait();
    assert_eq!(states(&queue), ["failed", "cancelled", "failed"]);
    assert_eq!(work.files(), Vec::<PathBuf>::new());
}
