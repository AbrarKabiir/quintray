//! What is remembered, and what is left after Quintray is killed in the middle of a job.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::Duration;

use common::{Workplace, ffmpeg, fixture};
use quintray_core::convert::Request;
use quintray_core::formats::Format::{Png, Webm};
use quintray_core::history::{Outcome, Record};
use quintray_core::queue::{Limits, Queue};
use quintray_core::session::Session;

fn requests(work: &Workplace, input: &Path, times: usize) -> Vec<Request> {
    let request = Request {
        input: input.to_owned(),
        to: if input.extension().unwrap() == "mp4" {
            Webm
        } else {
            Png
        },
        folder: work.folder().to_owned(),
        smallest: false,
    };
    vec![request; times]
}

/// A whole Quintray without a window.
fn run(session: &Session, requests: Vec<Request>) {
    let engines = common::engines().with_scratch(session.scratch());
    let queue = Queue::new(engines, Limits::for_this_pc(), session.history(), |_| {});
    queue.add(requests);
    queue.wait();
}

fn long_video(work: &Workplace) -> PathBuf {
    let path = work.input("long.mp4", b"");
    let source = ["-f", "lavfi", "-i", "testsrc2=s=1280x720:r=30:d=20"];
    let fast = ["-preset", "ultrafast", "-pix_fmt", "yuv420p"];
    ffmpeg(&[&source[..], &fast, &[path.to_str().unwrap()]].concat());
    path
}

fn everything_in(folder: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(folder).unwrap().map(|e| e.unwrap().path());
    let mut all: Vec<_> = entries
        .flat_map(|path| {
            let inside = if path.is_dir() {
                everything_in(&path)
            } else {
                Vec::new()
            };
            [vec![path], inside].concat()
        })
        .collect();
    all.sort();
    all
}

#[test]
fn the_history_survives_a_restart() {
    let (work, data) = (Workplace::new(), tempfile::tempdir().unwrap());
    let session = Session::start(data.path()).unwrap();
    let broken = work.input("broken.jpg", b"not a photo");
    run(&session, requests(&work, &fixture("photo.jpg"), 1));
    run(&session, requests(&work, &broken, 1));
    drop(session);

    let session = Session::start(data.path()).unwrap();
    let past: Vec<Record> = session.history().recent(10);
    // The newest comes first.
    assert_eq!(past.len(), 2);
    assert_eq!(past[0].input, broken);
    let unknown = "Quintray does not know this kind of file.";
    assert_eq!(past[0].outcome, Outcome::Failed(unknown.into()));
    assert_eq!(
        past[1].outcome,
        Outcome::Done(work.folder().join("photo.png"))
    );
    assert!(past[0].ended >= past[1].ended && past[1].ended > 1_700_000_000);
    assert_eq!(session.history().recent(1).len(), 1);

    session.history().clear();
    assert!(session.history().recent(10).is_empty());
    assert_eq!(
        work.files().len(),
        1,
        "clearing the history deletes no file"
    );
}

#[test]
fn a_killed_quintray_leaves_nothing_after_the_next_start() {
    let work = Workplace::new();
    let video = long_video(&work);
    let original = fs::read(&video).unwrap();
    // A file of the person that only looks like one of ours.
    let theirs = work.folder().join("long.webm.partial");
    fs::write(&theirs, "mine").unwrap();
    std::thread::sleep(Duration::from_millis(50));

    for wait in [0, 200, 700] {
        let data = tempfile::tempdir().unwrap();
        let mut quintray = Command::new(env!("CARGO_BIN_EXE_fake-engine"))
            .arg("convert-to-webm")
            .args([data.path(), &video, work.folder()])
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        // It says so when the job runs.
        let mut line = String::new();
        let mut says = BufReader::new(quintray.stdout.take().unwrap());
        says.read_line(&mut line).unwrap();
        assert_eq!(line.trim(), "running");
        std::thread::sleep(Duration::from_millis(wait));
        quintray.kill().unwrap();
        quintray.wait().unwrap();
        std::thread::sleep(Duration::from_millis(100));

        let session = Session::start(data.path()).unwrap();
        assert_eq!(
            work.files(),
            std::slice::from_ref(&theirs),
            "after {wait} ms"
        );
        let past = session.history().recent(10);
        // One was running and one was waiting.
        assert_eq!(past.len(), 2);
        for record in past {
            let reason = "Quintray was closed before this file was ready.";
            assert_eq!(record.outcome, Outcome::Failed(reason.into()));
        }
        drop(session);
        let left = everything_in(data.path());
        let names: Vec<_> = left.iter().map(|p| p.file_name().unwrap()).collect();
        assert_eq!(names, ["history.db", "sessions"], "after {wait} ms");
    }
    assert_eq!(fs::read(&theirs).unwrap(), b"mine");
    assert_eq!(fs::read(&video).unwrap(), original);
}

#[test]
fn a_second_quintray_leaves_the_first_one_alone() {
    let (work, data) = (Workplace::new(), tempfile::tempdir().unwrap());
    let first = Session::start(data.path()).unwrap();
    let engines = common::engines().with_scratch(first.scratch());
    let queue = Queue::new(engines, Limits::for_this_pc(), first.history(), |_| {});
    queue.add(requests(&work, &long_video(&work), 1));
    while work.files().is_empty() {
        std::thread::sleep(Duration::from_millis(5));
    }
    let second = Session::start(data.path()).unwrap();
    assert_eq!(work.files().len(), 1, "its half-made file is still there");
    assert!(first.scratch().is_dir());
    // An unfinished job is not history yet.
    assert!(second.history().recent(10).is_empty());
    queue.cancel_all();
    queue.wait();
    assert_eq!(second.history().recent(10)[0].outcome, Outcome::Cancelled);
}

#[test]
fn a_broken_history_is_put_aside() {
    let (work, data) = (Workplace::new(), tempfile::tempdir().unwrap());
    fs::write(
        data.path().join("history.db"),
        "this was a database".repeat(500),
    )
    .unwrap();
    let session = Session::start(data.path()).unwrap();
    run(&session, requests(&work, &fixture("photo.jpg"), 1));
    assert_eq!(session.history().recent(10).len(), 1);
    let kept = everything_in(data.path());
    let aside = |p: &&PathBuf| p.to_string_lossy().contains("history.db.broken");
    assert_eq!(kept.iter().filter(aside).count(), 1);
}

#[test]
fn without_a_place_for_data_the_work_still_goes_on() {
    let work = Workplace::new();
    let file = work.input("a file, not a folder", b"");
    let session = Session::start_somehow(&file.join("data"));
    run(&session, requests(&work, &fixture("photo.jpg"), 1));
    assert_eq!(work.files().len(), 1);
    assert_eq!(session.history().recent(10).len(), 1);
    let scratch = session.scratch().to_owned();
    drop(session);
    assert!(!scratch.exists());
}

#[test]
fn a_long_batch_is_written_down_quickly() {
    let (work, data) = (Workplace::new(), tempfile::tempdir().unwrap());
    let session = Session::start(data.path()).unwrap();
    let queue = Queue::new(
        common::engines(),
        Limits::for_this_pc(),
        session.history(),
        |_| {},
    );
    let start = std::time::Instant::now();
    let gone = work.input("gone.jpg", b"");
    queue.add(requests(&work, &gone, 500));
    let added = start.elapsed();
    queue.wait();
    assert!(added < Duration::from_millis(500), "{added:?}");
    assert_eq!(session.history().recent(1000).len(), 500);
    let _: Arc<_> = session.history();
}

#[test]
fn a_half_made_folder_is_removed_after_the_next_start() {
    let work = Workplace::new();
    let data = tempfile::tempdir().unwrap();
    let mut quintray = Command::new(env!("CARGO_BIN_EXE_fake-engine"))
        .arg("fill-a-folder")
        .args([data.path(), work.folder()])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut line = String::new();
    let mut says = BufReader::new(quintray.stdout.take().unwrap());
    says.read_line(&mut line).unwrap();
    assert_eq!(line.trim(), "filled");
    quintray.kill().unwrap();
    quintray.wait().unwrap();
    let half_made = work.folder().join("Pages.partial");
    assert_eq!(fs::read_dir(&half_made).unwrap().count(), 3);

    // Nothing that Quintray makes has a folder inside. So this one is somebody else's, and stays.
    let theirs = half_made.join("theirs");
    fs::create_dir(&theirs).unwrap();
    fs::write(theirs.join("mine.txt"), "mine").unwrap();
    drop(Session::start(data.path()).unwrap());
    assert_eq!(
        everything_in(work.folder()).len(),
        3,
        "the folders and one file"
    );
    assert_eq!(fs::read(theirs.join("mine.txt")).unwrap(), b"mine");

    // The same without it: nothing is left.
    let data = tempfile::tempdir().unwrap();
    let other = Workplace::new();
    let mut quintray = Command::new(env!("CARGO_BIN_EXE_fake-engine"))
        .arg("fill-a-folder")
        .args([data.path(), other.folder()])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut says = BufReader::new(quintray.stdout.take().unwrap());
    says.read_line(&mut line).unwrap();
    quintray.kill().unwrap();
    quintray.wait().unwrap();
    drop(Session::start(data.path()).unwrap());
    assert_eq!(other.files(), Vec::<PathBuf>::new());
}

#[test]
fn a_history_written_by_0_1_still_opens() {
    let (work, data) = (Workplace::new(), tempfile::tempdir().unwrap());
    // Word for word what version 0.1.0 wrote.
    let old = rusqlite::Connection::open(data.path().join("history.db")).unwrap();
    old.execute_batch(
        r"CREATE TABLE IF NOT EXISTS jobs (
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
         CREATE INDEX IF NOT EXISTS by_state ON jobs (state, changed);
         INSERT INTO jobs (session, input, state, output, changed)
             VALUES ('7-1', 'D:\trip\a.heic', 'done', 'D:\trip\a.jpg', 1766000000);",
    )
    .unwrap();
    drop(old);

    for _ in 0..2 {
        let session = Session::start(data.path()).unwrap();
        run(&session, requests(&work, &fixture("photo.jpg"), 1));
    }
    let session = Session::start(data.path()).unwrap();
    let past = session.history().recent(10);
    assert_eq!(past.len(), 3);
    assert_eq!(past[2].input, Path::new(r"D:\trip\a.heic"));
    assert_eq!(past[2].outcome, Outcome::Done(r"D:\trip\a.jpg".into()));
    assert_eq!(past[2].others, 0);
    let kept = everything_in(data.path());
    let aside = |p: &&PathBuf| p.to_string_lossy().contains("broken");
    assert_eq!(kept.iter().filter(aside).count(), 0);
}
