//! One conversion from start to end: recognise, convert, check, and only then save.

use std::io;
use std::path::{Path, PathBuf};

use crate::engines::{Engine, Engines};
use crate::formats::{Format, Kind, Recognised, recognise};
use crate::office::App;
use crate::office::to_word::Report;
use crate::output::{Output, SaveError, check_space, in_words, size};
use crate::process::{Cancel, RunError};
use crate::queue::{Lane, Task};
use crate::scan::Reading;
use crate::{media, pictures};

#[derive(Debug, Clone)]
pub struct Request {
    pub input: PathBuf,
    pub to: Format,
    pub folder: PathBuf,
    /// Take more time to make a smaller video.
    pub smallest: bool,
}

impl Task for Request {
    fn inputs(&self) -> &[PathBuf] {
        std::slice::from_ref(&self.input)
    }

    /// A file that cannot be recognised fails at once, so it does not have to wait behind a video.
    fn lane(&self) -> Lane {
        match recognise(&self.input) {
            Ok(Recognised::Known { format, .. }) if format.kind() == Kind::Video => Lane::Videos,
            _ => Lane::Small,
        }
    }

    fn run(
        &self,
        engines: &Engines,
        cancel: &Cancel,
        on_stage: &mut dyn FnMut(Stage),
    ) -> Result<Done, Problem> {
        convert(engines, self, cancel, on_stage)
    }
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
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Done {
    /// The new file, or the folder with the new files.
    pub path: PathBuf,
    /// What the original was. Only `convert` says it.
    pub from: Option<Format>,
    /// What the check saw, in a full sentence.
    pub proof: String,
    /// What the person should know about the new file, in full sentences.
    pub notes: Vec<String>,
    /// How large it is, when the job was about that.
    pub bytes: Option<u64>,
    /// The words, if the job was to read a scan.
    pub reading: Option<Reading>,
    /// What became of a PDF that is a Word document now.
    pub report: Option<Report>,
}

/// What a check gives back when the new file is right. Only a check can say that a job is done.
#[derive(Debug)]
pub(crate) struct Passed {
    pub proof: String,
    pub notes: Vec<String>,
}

/// What helps after a failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NextStep {
    Again,
    OtherFormat,
    /// This copy of the file is broken. Another one may be fine.
    OtherCopy,
    OtherFolder,
    /// Ask the person whether Microsoft Office may be used.
    AskFirst,
    /// The pages are photos, so the words have to be read first.
    ReadScan,
    /// Save the smallest file that can be made, though it is above the limit.
    Smallest,
    /// An engine is missing.
    Engine,
    None,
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
    #[error("This PDF needs a password. Save a copy without one, and bring that.")]
    Password,
    #[error("The owner of this PDF does not allow that.")]
    Forbidden,
    #[error("This PDF is a scan: its pages are photos. Read the scan first, then there are words.")]
    IsScan,
    #[error(
        "Word mixed up the letters of this PDF, as it often does with Bangla. Read it like a scan instead."
    )]
    MixedUp,
    #[error("Choose at least one page.")]
    NoPages,
    #[error("This PDF does not have that page.")]
    NoSuchPage,
    #[error("This PDF is already as small as Quintray can make it.")]
    NotSmaller,
    #[error("Quintray cannot make this file any smaller.")]
    CannotShrink,
    #[error("This folder is not there any more.")]
    NoFolder,
    #[error("There are more than 20,000 files in it. Choose the folder with your work.")]
    TooManyFiles,
    #[error("There are more than 200,000 files in it. Choose a smaller folder.")]
    TooManyToSearch,
    #[error("Nothing is left to pack.")]
    NothingToPack,
    #[error("The ZIP is {}, and that is too large. The largest files are {largest}.", size(*bytes))]
    PackTooLarge { bytes: u64, largest: String },
    #[error("{0} was changed while it was packed. Try again.")]
    ChangedMeanwhile(String),
    #[error("There is no place, time or camera in this file.")]
    NothingToRemove,
    #[error("This fits already. Send it as it is.")]
    FitsAlready,
    #[error("It cannot get that small. The smallest Quintray can make is {}.", size(*smallest))]
    CannotFit { smallest: u64 },
    #[error("No printed words were found. Quintray cannot read handwriting.")]
    NoWords,
    #[error("The file for reading {0} is missing.")]
    NoLanguage(String),
    /// One of many files is at fault, and this is its name.
    #[error("{0}: {1}")]
    OneOfThem(String, Box<Problem>),
    #[error("This file has a password. Open it, save a copy without one, and bring that.")]
    OfficePassword,
    #[error(
        "This file is in the format from before 2007. Open it in Office, save it in the new one, and bring that."
    )]
    OldOffice,
    #[error("{}", needs_office(*app, *or_libre))]
    NeedsOffice { app: App, or_libre: bool },
    /// The person has not agreed yet that Office may go online by itself.
    #[error("Microsoft {} may connect to Microsoft by itself. Quintray asks you before it uses it.", .0.name())]
    AskFirst(App),
    #[error("{} is open. Close it first, so that Quintray does not touch your work.", .0.name())]
    InUse(App),
    #[error("This video has no sound.")]
    NoSound,
    #[error("There is no moving picture in this file.")]
    NoPicture,
    #[error("{0}")]
    Unsupported(&'static str),
    #[error("{} is missing or does not start.", .0.name())]
    EngineMissing(Engine),
    #[error("{} stopped working.", .0.name())]
    Stuck(Engine),
    #[error("{} could not make this file.", .0.name())]
    Refused(Engine, String),
    #[error("The new file did not pass the check.")]
    CheckFailed(String),
    #[error(transparent)]
    Save(#[from] SaveError),
    #[error("Cancelled.")]
    Cancelled,
    #[error("Something in Windows went wrong: {}", in_words(.0))]
    Windows(#[from] io::Error),
}

fn cannot_become(from: Format, to: Format) -> String {
    if from == to {
        format!("This file is {} already.", to.name())
    } else {
        format!("{} cannot become {}.", from.name(), to.name())
    }
}

fn needs_office(app: App, or_libre: bool) -> String {
    let app = app.name();
    if or_libre {
        format!("This needs Microsoft {app} or LibreOffice, and neither is on this PC.")
    } else {
        format!("This needs Microsoft {app}, and it is not on this PC.")
    }
}

fn cannot_open(error: &io::Error) -> &'static str {
    match error.kind() {
        io::ErrorKind::NotFound => "The file is not there any more.",
        _ => "The file cannot be opened. Another program may be using it.",
    }
}

impl Problem {
    /// Nothing is wrong: the file can be sent as it is.
    pub fn is_fine(&self) -> bool {
        matches!(self, Problem::FitsAlready | Problem::NothingToRemove)
    }

    /// The size it can have, when the limit is out of reach.
    pub fn smallest(&self) -> Option<u64> {
        match self {
            Problem::CannotFit { smallest } => Some(*smallest),
            _ => None,
        }
    }

    pub fn next(&self) -> NextStep {
        match self {
            Problem::Empty | Problem::Damaged(_) => NextStep::OtherCopy,
            Problem::Input(_)
            | Problem::ChangedMeanwhile(_)
            | Problem::InUse(_)
            | Problem::Stuck(_)
            | Problem::Windows(_) => NextStep::Again,
            Problem::Save(SaveError::Other(_)) => NextStep::Again,
            Problem::Save(_) => NextStep::OtherFolder,
            Problem::EngineMissing(_) => NextStep::Engine,
            Problem::Refused(..) | Problem::CheckFailed(_) => NextStep::OtherFormat,
            Problem::AskFirst(_) => NextStep::AskFirst,
            Problem::IsScan | Problem::MixedUp => NextStep::ReadScan,
            Problem::CannotFit { .. } => NextStep::Smallest,
            Problem::OneOfThem(_, problem) => problem.next(),
            Problem::Unknown
            | Problem::Folder
            | Problem::CannotBecome { .. }
            | Problem::Locked
            | Problem::Password
            | Problem::Forbidden
            | Problem::NoPages
            | Problem::NoSuchPage
            | Problem::NotSmaller
            | Problem::CannotShrink
            | Problem::NoFolder
            | Problem::TooManyFiles
            | Problem::TooManyToSearch
            | Problem::NothingToPack
            | Problem::PackTooLarge { .. }
            | Problem::NothingToRemove
            | Problem::FitsAlready
            | Problem::NoWords
            | Problem::NoLanguage(_)
            | Problem::OfficePassword
            | Problem::OldOffice
            | Problem::NeedsOffice { .. }
            | Problem::NoSound
            | Problem::NoPicture
            | Problem::Unsupported(_)
            | Problem::Cancelled => NextStep::None,
        }
    }

    /// What the engine or Windows said, for a person who wants to know more.
    pub fn log(&self) -> &str {
        match self {
            Problem::Damaged(log) | Problem::CheckFailed(log) | Problem::Refused(_, log) => log,
            Problem::OneOfThem(_, problem) => problem.log(),
            _ => "",
        }
    }

    /// The person can do something about it by looking at one of the files.
    fn is_about_a_file(&self) -> bool {
        matches!(
            self,
            Problem::Empty
                | Problem::Unknown
                | Problem::Folder
                | Problem::Input(_)
                | Problem::Damaged(_)
                | Problem::Password
                | Problem::OfficePassword
                | Problem::OldOffice
                | Problem::Forbidden
        )
    }

    /// Says which file is at fault when a job has `count` of them.
    pub(crate) fn about(self, file: &Path, count: usize) -> Self {
        if count > 1 && self.is_about_a_file() {
            Problem::OneOfThem(name_of(file), Box::new(self))
        } else {
            self
        }
    }

    /// When a job fails because its drive is full, the engine only says that something went wrong.
    pub(crate) fn or_full_drive(self, folder: &Path) -> Self {
        look_at_drive(self, check_space(folder, 1_000_000))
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
    let Passed { proof, notes } = result.map_err(|problem| problem.or_full_drive(folder))?;
    if cancel.is_cancelled() {
        return Err(Problem::Cancelled);
    }
    Ok(Done {
        path: output.finish()?,
        from: Some(from),
        proof,
        notes,
        ..Done::default()
    })
}

/// The name of a file for a sentence.
pub(crate) fn name_of(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

/// Each engine words a full drive in its own way, so Windows is asked instead. `room` is its answer
/// after a job has failed.
fn look_at_drive(problem: Problem, room: Result<(), SaveError>) -> Problem {
    use Problem::{CheckFailed, Damaged, Refused};
    let unsure = matches!(problem, Damaged(_) | CheckFailed(_) | Refused(..));
    match room {
        Err(SaveError::NoSpace { .. }) if unsure => SaveError::Full.into(),
        Err(gone) if unsure => gone.into(),
        _ => problem,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn refused() -> Problem {
        Problem::Refused(Engine::Ffmpeg, "No space left on device".to_owned())
    }

    #[test]
    fn a_drive_that_filled_up_is_to_blame_and_not_the_file() {
        // The size asked for here has nothing to do with the file, so it must not be shown.
        let full = Err(SaveError::NoSpace {
            needed: 1_000_000,
            free: 0,
        });
        let problem = look_at_drive(refused(), full);
        assert_eq!(problem.to_string(), "The drive is full.");
        assert_eq!(problem.next(), NextStep::OtherFolder);
    }

    #[test]
    fn with_room_on_the_drive_the_problem_stays() {
        assert!(matches!(
            look_at_drive(refused(), Ok(())),
            Problem::Refused(..)
        ));
    }

    #[test]
    fn a_full_drive_does_not_hide_that_the_person_cancelled() {
        let full = Err(SaveError::NoSpace { needed: 1, free: 0 });
        assert!(matches!(
            look_at_drive(Problem::Cancelled, full),
            Problem::Cancelled
        ));
    }
}
