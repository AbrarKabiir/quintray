//! One conversion from start to end: recognise, convert, check, and only then save.

use std::io;
use std::path::{Path, PathBuf};

use crate::engines::{Engine, Engines};
use crate::formats::{Format, Kind, Recognised, recognise};
use crate::output::{Output, SaveError, check_space};
use crate::process::{Cancel, RunError};
use crate::{media, pictures};

#[derive(Debug, Clone)]
pub struct Request {
    pub input: PathBuf,
    pub to: Format,
    pub folder: PathBuf,
    /// Take more time to make a smaller video.
    pub smallest: bool,
}

/// What a running job is doing.
#[derive(Debug, Clone, PartialEq)]
pub enum Stage {
    /// About to create this half-made file. Whoever wants to clean up after a crash notes it down.
    Naming(PathBuf),
    /// From 0 to 1.
    Converting(f32),
    Checking,
}

/// A file that was made and has passed its check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Done {
    pub path: PathBuf,
    pub from: Format,
    /// What the person should know about the new file, in full sentences.
    pub notes: Vec<String>,
}

/// Why there is no new file, in words for the person. The text in some of them is for the log.
#[derive(Debug, thiserror::Error)]
pub enum Problem {
    #[error("This file is empty.")]
    Empty,
    #[error("Quintray does not know this kind of file.")]
    Unknown,
    #[error("This is a folder. Choose the files inside it.")]
    Folder,
    #[error("{}", cannot_become(*from, *to))]
    CannotBecome { from: Format, to: Format },
    #[error("{}", cannot_open(.0))]
    Input(io::Error),
    #[error("This file is damaged or cut off.")]
    Damaged(String),
    #[error("This file is locked against copying, like a rented film.")]
    Locked,
    #[error("This video has no sound.")]
    NoSound,
    #[error("There is no moving picture in this file.")]
    NoPicture,
    #[error("{0}")]
    Unsupported(&'static str),
    #[error("{} is missing or does not start.", .0.name())]
    EngineMissing(Engine),
    #[error("{} stopped working. Try again.", .0.name())]
    Stuck(Engine),
    #[error("{} could not make this file.", .0.name())]
    Refused(Engine, String),
    #[error("The new file did not pass the check, so it was not saved.")]
    CheckFailed(String),
    #[error(transparent)]
    Save(#[from] SaveError),
    #[error("Cancelled.")]
    Cancelled,
    #[error("Something in Windows went wrong: {0}")]
    Windows(#[from] io::Error),
}

fn cannot_become(from: Format, to: Format) -> String {
    if from == to {
        format!("This file is {} already.", to.name())
    } else {
        format!("{} cannot become {}.", from.name(), to.name())
    }
}

fn cannot_open(error: &io::Error) -> &'static str {
    match error.kind() {
        io::ErrorKind::NotFound => "The file is not there any more.",
        _ => "The file cannot be opened. Another program may be using it.",
    }
}

impl Problem {
    /// What the engine or Windows said, for a person who wants to know more.
    pub fn log(&self) -> &str {
        match self {
            Problem::Damaged(log) | Problem::CheckFailed(log) | Problem::Refused(_, log) => log,
            _ => "",
        }
    }

    /// A failure to start or to finish. `Failed` is taken as damage to the file that was read.
    pub(crate) fn from_run(error: RunError, engine: Engine) -> Self {
        match error {
            RunError::Missing(_) => Problem::EngineMissing(engine),
            RunError::Input(e) => Problem::Input(e),
            RunError::Cancelled => Problem::Cancelled,
            RunError::Stuck => Problem::Stuck(engine),
            RunError::Failed { log, .. } => Problem::Damaged(log),
            RunError::Io(e) => Problem::Windows(e),
        }
    }
}

/// What every adapter needs to do its part of the work.
pub(crate) struct Job<'a> {
    pub engines: &'a Engines,
    pub input: &'a Path,
    pub from: Format,
    pub to: Format,
    pub smallest: bool,
    pub output: &'a Path,
    pub cancel: &'a Cancel,
    pub on_stage: &'a mut dyn FnMut(Stage),
}

/// Makes one new file, or none. The original is only ever read.
pub fn convert(
    engines: &Engines,
    request: &Request,
    cancel: &Cancel,
    on_stage: &mut dyn FnMut(Stage),
) -> Result<Done, Problem> {
    let Request {
        input, to, folder, ..
    } = request;
    if input.is_dir() {
        return Err(Problem::Folder);
    }
    let from = match recognise(input).map_err(Problem::Input)? {
        Recognised::Known { format, .. } => format,
        Recognised::Empty => return Err(Problem::Empty),
        Recognised::Unknown => return Err(Problem::Unknown),
    };
    if !from.targets().contains(to) {
        return Err(Problem::CannotBecome { from, to: *to });
    }
    let stem = input.file_stem().unwrap_or_default().to_string_lossy();
    // The engines work in a folder of their own, where a relative path would mean something else.
    let folder = &std::path::absolute(folder)?;
    let output = Output::announced(folder, &stem, to.extension(), &mut |partial| {
        on_stage(Stage::Naming(partial.to_owned()));
    })?;
    let mut job = Job {
        engines,
        input,
        from,
        to: *to,
        smallest: request.smallest,
        output: output.partial(),
        cancel,
        on_stage,
    };
    let result = match from.kind() {
        Kind::Picture => pictures::convert(&mut job),
        Kind::Video | Kind::Sound => media::convert(&mut job),
    };
    let notes = result.map_err(|problem| {
        // Each engine words a full drive in its own way, so Windows is asked instead.
        match (&problem, check_space(folder, 1_000_000)) {
            (Problem::Damaged(_) | Problem::CheckFailed(_) | Problem::Refused(..), Err(full)) => {
                full.into()
            }
            _ => problem,
        }
    })?;
    if cancel.is_cancelled() {
        return Err(Problem::Cancelled);
    }
    Ok(Done {
        path: output.finish()?,
        from,
        notes,
    })
}
