//! Shared by the tests that use real files and real engines.
#![allow(
    dead_code,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test code, and not every test file uses all of it"
)]

pub mod library;
pub mod made;
pub mod steps;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::thread;

use quintray_core::convert::{Done, Problem, Request, Stage, convert};
use quintray_core::engines::{Engine, Engines};
use quintray_core::find::index::{Index, Known, Note, Place};
use quintray_core::find::read::{self, Answer, Found, Order};
use quintray_core::formats::Format;
use quintray_core::process::Cancel;
use quintray_core::queue::Task;
use tempfile::TempDir;

pub fn fixture(name: &str) -> PathBuf {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name);
    assert!(
        path.is_file(),
        "{name} is missing. Run scripts/make-fixtures.mjs"
    );
    path
}

pub fn engines() -> Engines {
    Engines::find()
        .with_pages(env!("CARGO_BIN_EXE_quintray-pages"))
        .with_office_program(env!("CARGO_BIN_EXE_quintray-office"))
}

/// Runs qpdf directly, to change a PDF.
pub fn qpdf(args: &[&str]) {
    let said = Command::new(engines().path(Engine::Qpdf))
        .args(args)
        .output()
        .unwrap();
    let log = String::from_utf8_lossy(&said.stderr);
    assert!(said.status.success(), "{args:?}: {log}");
}

/// Runs ImageMagick directly, to make or to look at a picture.
pub fn magick(args: &[&str], input: &Path) -> Vec<u8> {
    let said = Command::new(engines().path(Engine::ImageMagick))
        .args(args)
        .stdin(fs::File::open(input).unwrap())
        .output()
        .unwrap();
    let log = String::from_utf8_lossy(&said.stderr);
    assert!(said.status.success(), "{args:?}: {log}");
    said.stdout
}

/// Reads files for the search. None of them may change.
pub fn read_all(paths: &[PathBuf]) -> Vec<Answer> {
    let orders: Vec<_> = paths.iter().map(|path| Order::new(path)).collect();
    let look = || -> Vec<_> { paths.iter().map(|path| fs::read(path).ok()).collect() };
    let before = look();
    let mut answers = Vec::new();
    let mut on_answer = |i, answer| {
        assert_eq!(i, answers.len());
        answers.push(answer);
    };
    read::read(&engines(), &orders, &Cancel::default(), &mut on_answer).unwrap();
    assert!(before == look(), "a file has changed");
    answers
}

/// Every place in a file where these words stand, as a result would name it. The best comes first.
pub fn places(found: &Found, asked: &str) -> Vec<Place> {
    let data = tempfile::tempdir().unwrap();
    let index = Index::open(data.path()).unwrap();
    let known = Known {
        root: 1,
        path: "C:/a".into(),
        bytes: 1,
        changed: 1,
        hash: Some(found.hash),
        note: Note::default(),
    };
    index.put(&known, &found.pieces).unwrap();
    let hits = index.search(&format!("\"{asked}\""), 5).unwrap().hits;
    let places = hits.into_iter().flat_map(|hit| {
        let others = hit.others.into_iter().map(|other| other.place);
        std::iter::once(hit.place).chain(others)
    });
    places.collect()
}

pub fn close(seen: [u8; 3], hoped: [u8; 3], by: u8) -> bool {
    seen.iter().zip(hoped).all(|(a, b)| a.abs_diff(b) <= by)
}

/// Three empty folders: one for inputs, one for new files and one for what the engines leave.
pub struct Workplace {
    inputs: TempDir,
    output: TempDir,
    scratch: TempDir,
    pub engines: Engines,
}

impl Workplace {
    pub fn new() -> Self {
        Workplace::with(engines())
    }

    pub fn with(engines: Engines) -> Self {
        let scratch = tempfile::tempdir().unwrap();
        Workplace {
            inputs: tempfile::tempdir().unwrap(),
            output: tempfile::tempdir().unwrap(),
            engines: engines.with_scratch(scratch.path()),
            scratch,
        }
    }

    /// The same, but the new files go to a folder inside `place`.
    pub fn saving_in(place: &Path) -> Self {
        Workplace {
            output: tempfile::tempdir_in(place).unwrap(),
            ..Workplace::new()
        }
    }

    pub fn input(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.inputs.path().join(name);
        fs::write(&path, bytes).unwrap();
        path
    }

    pub fn folder(&self) -> &Path {
        self.output.path()
    }

    /// The files in the output folder, half-made ones too.
    pub fn files(&self) -> Vec<PathBuf> {
        let mut files: Vec<_> = fs::read_dir(self.folder())
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();
        files.sort();
        files
    }

    pub fn convert(&self, input: &Path, to: Format) -> Result<Done, Problem> {
        self.convert_until(input, to, &Cancel::default())
    }

    pub fn convert_smallest(&self, input: &Path, to: Format) -> Result<Done, Problem> {
        self.job(input, to, true, &Cancel::default())
    }

    pub fn convert_until(
        &self,
        input: &Path,
        to: Format,
        cancel: &Cancel,
    ) -> Result<Done, Problem> {
        self.job(input, to, false, cancel)
    }

    /// Any other work, with the same two rules.
    pub fn run(&self, task: &dyn Task) -> Result<Done, Problem> {
        self.run_until(task, &Cancel::default(), &mut |_| {})
    }

    pub fn run_until(
        &self,
        task: &dyn Task,
        cancel: &Cancel,
        on_stage: &mut dyn FnMut(Stage),
    ) -> Result<Done, Problem> {
        let read = || -> Vec<_> {
            task.inputs()
                .iter()
                .map(|path| fs::read(path).ok())
                .collect()
        };
        let before = read();
        let result = task.run(&self.engines, cancel, on_stage);
        assert!(read() == before, "{:?} were changed", task.inputs());
        self.assert_nothing_left();
        result
    }

    fn assert_nothing_left(&self) {
        let left: Vec<_> = fs::read_dir(self.scratch.path()).unwrap().collect();
        assert!(left.is_empty(), "{left:?}");
    }

    /// Every conversion in every test passes here, so the two rules are checked each time: the
    /// original has not changed, and the engine has left nothing behind.
    fn job(
        &self,
        input: &Path,
        to: Format,
        smallest: bool,
        cancel: &Cancel,
    ) -> Result<Done, Problem> {
        let request = Request {
            input: input.to_owned(),
            to,
            folder: self.folder().to_owned(),
            smallest,
        };
        let before = fs::read(input).ok();
        let result = convert(&self.engines, &request, cancel, &mut |_| {});
        assert!(fs::read(input).ok() == before, "{input:?} was changed");
        self.assert_nothing_left();
        result
    }
}

/// Asks ffprobe directly. One line for each stream, with the values split by commas.
pub fn ffprobe(what: &str, path: &Path) -> Vec<String> {
    let said = Command::new(engines().path(Engine::Ffprobe))
        .args(["-v", "error", "-show_entries", what, "-of", "csv=p=0:nk=1"])
        .arg(path)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&said.stdout).into_owned();
    let lines = text
        .lines()
        .map(|line| line.trim_end_matches(',').to_owned());
    lines.filter(|line| !line.is_empty()).collect()
}

/// Runs FFmpeg directly, to make a clip or to look at one.
pub fn ffmpeg(args: &[&str]) -> Vec<u8> {
    let said = Command::new(engines().path(Engine::Ffmpeg))
        .args(["-v", "error", "-nostdin", "-y"])
        .args(args)
        .output()
        .unwrap();
    let log = String::from_utf8_lossy(&said.stderr);
    assert!(said.status.success(), "{args:?}: {log}");
    said.stdout
}

/// Runs a list of jobs, a few at a time.
pub fn each<T: Sync>(jobs: &[T], work: impl Fn(&T) + Sync) {
    lanes(6, jobs, work);
}

/// The same with so many at a time, for work that can take a lot of memory.
pub fn lanes<T: Sync>(count: usize, jobs: &[T], work: impl Fn(&T) + Sync) {
    let next = Mutex::new(jobs.iter());
    thread::scope(|all| {
        for _ in 0..count {
            all.spawn(|| {
                loop {
                    let job = next.lock().unwrap().next();
                    let Some(job) = job else { return };
                    work(job);
                }
            });
        }
    });
}
