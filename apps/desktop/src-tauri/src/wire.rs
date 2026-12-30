//! What the page and the program say to each other. The page gets these types in TypeScript, see
//! `tests/same_types.rs`.

use std::path::{Path, PathBuf};

use quintray_core::arrivals::{Arrival, Trouble as Why};
use quintray_core::convert::NextStep as Next;
use quintray_core::engines::{Chip, Engine};
use quintray_core::formats::Format;
use quintray_core::history::{Outcome, Record};
use quintray_core::queue::State;
use serde::{Deserialize, Serialize};
use ts_rs::{Config, TS};

use crate::settings::{Season, Settings};

#[derive(Debug, Serialize, TS)]
pub struct Start {
    pub settings: Settings,
    /// The page before this one stopped working, and its jobs were stopped.
    pub crashed: bool,
}

#[derive(Debug, Serialize, TS)]
pub struct FoundFile {
    path: String,
    name: String,
    bytes: u64,
    /// By its content. The name may promise something else.
    #[ts(type = "Format | null")]
    format: Option<Format>,
    /// Why it cannot be converted.
    trouble: Option<Trouble>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum Trouble {
    Empty,
    Unknown,
    Folder,
    Gone,
    TooMany,
}

impl From<Arrival> for FoundFile {
    fn from(found: Arrival) -> Self {
        FoundFile {
            path: text(&found.path),
            name: found.name,
            bytes: found.bytes,
            format: found.format,
            trouble: found.trouble.map(|why| match why {
                Why::Empty => Trouble::Empty,
                Why::Unknown => Trouble::Unknown,
                Why::Folder => Trouble::Folder,
                Why::Gone => Trouble::Gone,
                Why::TooMany => Trouble::TooMany,
            }),
        }
    }
}

#[derive(Debug, Clone, Deserialize, TS)]
pub struct Wish {
    /// Chosen by the page, so that no news can arrive before it knows the number.
    pub job: u64,
    #[ts(type = "string")]
    pub path: PathBuf,
    #[ts(type = "Format")]
    pub to: Format,
    pub smallest: bool,
    /// `null` means next to the original.
    #[ts(type = "string | null")]
    pub folder: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct JobNews {
    pub job: u64,
    pub state: JobState,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "is", rename_all = "kebab-case")]
pub enum JobState {
    Queued,
    Running {
        /// Goes from 0 to 1, and stays 0 when the engine gives no number.
        share: f32,
    },
    Checking,
    Done {
        path: String,
        proof: String,
        notes: Vec<String>,
    },
    Failed {
        reason: String,
        next: NextStep,
        log: String,
    },
    Cancelled,
}

/// What the person can do after a failure.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum NextStep {
    Again,
    OtherFormat,
    OtherCopy,
    OtherFolder,
    /// Ask whether Microsoft Office may be used.
    AskFirst,
    /// The pages are photos. "Read a scan" finds the words.
    ReadScan,
    Engine,
    None,
}

impl From<&State> for JobState {
    fn from(state: &State) -> Self {
        match state {
            State::Queued => JobState::Queued,
            State::Running(share) => JobState::Running { share: *share },
            State::Verifying => JobState::Checking,
            State::Done(done) => JobState::Done {
                path: text(&done.path),
                proof: done.proof.clone(),
                notes: done.notes.clone(),
            },
            State::Failed { reason, next, log } => JobState::Failed {
                reason: reason.clone(),
                next: match next {
                    Next::Again => NextStep::Again,
                    Next::OtherFormat => NextStep::OtherFormat,
                    Next::OtherCopy => NextStep::OtherCopy,
                    Next::OtherFolder => NextStep::OtherFolder,
                    Next::AskFirst => NextStep::AskFirst,
                    Next::ReadScan => NextStep::ReadScan,
                    Next::Engine => NextStep::Engine,
                    Next::None => NextStep::None,
                },
                log: log.clone(),
            },
            State::Cancelled => JobState::Cancelled,
        }
    }
}

#[derive(Debug, Serialize, TS)]
pub struct Engines {
    pub list: Vec<EngineFound>,
    /// The graphics chip that makes videos, if there is one.
    pub chip: Option<&'static str>,
}

#[derive(Debug, Serialize, TS)]
pub struct EngineFound {
    pub id: EngineId,
    /// `null` when it is missing or does not start.
    pub version: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum EngineId {
    Ffmpeg,
    ImageMagick,
}

impl Engines {
    /// Starts every engine once. They are asked at the same time, because each takes a moment.
    pub fn ask(engines: &quintray_core::engines::Engines) -> Self {
        std::thread::scope(|all| {
            let version = |engine| all.spawn(move || engines.version(engine).ok());
            let [ffmpeg, ffprobe, magick] =
                [Engine::Ffmpeg, Engine::Ffprobe, Engine::ImageMagick].map(version);
            // FFmpeg is two programs, and nothing works without the one that reads.
            let ffprobe = ffprobe.join().ok().flatten();
            let ffmpeg = ffmpeg.join().ok().flatten().filter(|_| ffprobe.is_some());
            let chip = ffmpeg.as_ref().and_then(|_| engines.chip());
            let found = |id, version| EngineFound { id, version };
            Engines {
                list: vec![
                    found(EngineId::Ffmpeg, ffmpeg),
                    found(EngineId::ImageMagick, magick.join().ok().flatten()),
                ],
                chip: chip.map(Chip::name),
            }
        })
    }
}

/// A job that has ended.
#[derive(Debug, Serialize, TS)]
pub struct PastJob {
    id: i64,
    input: String,
    /// Seconds since 1970.
    ended: i64,
    end: PastEnd,
}

#[derive(Debug, PartialEq, Serialize, TS)]
#[serde(tag = "is", rename_all = "kebab-case")]
pub enum PastEnd {
    Done {
        path: String,
        /// False when the new file has been moved or deleted.
        there: bool,
    },
    Failed {
        reason: String,
    },
    Cancelled,
}

impl From<Record> for PastJob {
    fn from(record: Record) -> Self {
        PastJob {
            id: record.id,
            input: text(&record.input),
            ended: record.ended,
            end: match record.outcome {
                Outcome::Done(path) => PastEnd::Done {
                    there: path.exists(),
                    path: text(&path),
                },
                Outcome::Failed(reason) => PastEnd::Failed { reason },
                Outcome::Cancelled => PastEnd::Cancelled,
            },
        }
    }
}

/// Files over the window.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "is", rename_all = "kebab-case")]
pub enum Drag {
    Over,
    Gone,
    Dropped { paths: Vec<String> },
}

/// The few names that are no real text become question marks. Such a file "cannot be opened".
pub fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// All of the above in TypeScript.
pub fn declarations() -> Vec<String> {
    // The page counts in doubles. No size and no number here comes near 2^53.
    let config = Config::new().with_large_int("number");
    fn one<T: TS>(config: &Config) -> String {
        let docs = T::docs().unwrap_or_default();
        format!("{docs}export {}\n", T::decl(config))
    }
    vec![
        one::<Season>(&config),
        one::<Settings>(&config),
        one::<Start>(&config),
        one::<Trouble>(&config),
        one::<FoundFile>(&config),
        one::<Wish>(&config),
        one::<NextStep>(&config),
        one::<JobState>(&config),
        one::<JobNews>(&config),
        one::<EngineId>(&config),
        one::<EngineFound>(&config),
        one::<Engines>(&config),
        one::<PastEnd>(&config),
        one::<PastJob>(&config),
        one::<Drag>(&config),
    ]
}
