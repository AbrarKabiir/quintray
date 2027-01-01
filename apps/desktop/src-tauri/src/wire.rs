//! What the page and the program say to each other. The page gets these types in TypeScript, see
//! `tests/same_types.rs`.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use base64::Engine as _;
use base64::prelude::BASE64_STANDARD;
use quintray_core::arrivals::{Arrival, Paper as Found, Trouble as Why};
use quintray_core::convert::{NextStep as Next, Problem};
use quintray_core::engines::{Chip, Engine};
use quintray_core::formats::Format;
use quintray_core::history::{Outcome, Record};
use quintray_core::languages::Language as Known;
use quintray_core::limits;
use quintray_core::office::to_word::{Report as Compared, Why as Reason};
use quintray_core::office::{App, Office};
use quintray_core::pack;
use quintray_core::pack_list::{PackList, Reason as Stays};
use quintray_core::pdf::Pdf;
use quintray_core::queue::State;
use quintray_core::scan::Reading;
use serde::{Deserialize, Serialize};
use ts_rs::{Config, TS};

use crate::settings::{Assignment, Season, Settings};
use crate::wire_find::{
    Added, Alone, Answer, FoundPicture, FoundText, Hit, IndexNews, NotSearched, Opened, Said,
    Searched, SearchedFolder, Sighting, Spot, Waits,
};
use crate::wire_study;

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
    /// A file for the office. A photo is none, but it can be a page all the same.
    paper: Option<Paper>,
    /// Why nothing can be done with it.
    trouble: Option<Trouble>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum Paper {
    Pdf,
    Word,
    Excel,
    PowerPoint,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum Trouble {
    Empty,
    Unknown,
    Folder,
    Gone,
    TooMany,
    /// An Office file with a password.
    Password,
    OldOffice,
}

impl From<Arrival> for FoundFile {
    fn from(found: Arrival) -> Self {
        FoundFile {
            path: text(&found.path),
            name: found.name,
            bytes: found.bytes,
            format: found.format,
            paper: found.paper.map(|paper| match paper {
                Found::Pdf => Paper::Pdf,
                Found::Office(App::Word) => Paper::Word,
                Found::Office(App::Excel) => Paper::Excel,
                Found::Office(App::PowerPoint) => Paper::PowerPoint,
            }),
            trouble: found.trouble.map(|why| match why {
                Why::Empty => Trouble::Empty,
                Why::Unknown => Trouble::Unknown,
                Why::Folder => Trouble::Folder,
                Why::Gone => Trouble::Gone,
                Why::TooMany => Trouble::TooMany,
                Why::Password => Trouble::Password,
                Why::OldOffice => Trouble::OldOffice,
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

/// A room that takes files.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum Room {
    Convert,
    Documents,
    Share,
    Find,
    Study,
}

/// What a file may be at most, in one place. It has a size, a width, or both.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct Limit {
    pub name: String,
    pub bytes: Option<u64>,
    /// In pixels, for photos and videos.
    pub width: Option<u32>,
}

impl From<limits::Limit> for Limit {
    fn from(limits::Limit { name, bytes, width }: limits::Limit) -> Self {
        Limit { name, bytes, width }
    }
}

impl From<Limit> for limits::Limit {
    fn from(Limit { name, bytes, width }: Limit) -> Self {
        limits::Limit { name, bytes, width }
    }
}

/// What an assignment would contain.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "is", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum PackSeen {
    Seen {
        /// So many files come along, with so many bytes.
        count: usize,
        bytes: u64,
        /// The first ones of them, inside the folder.
        files: Vec<String>,
        left_out: Vec<LeftOut>,
    },
    Refused {
        reason: String,
    },
}

/// A file, or a whole folder that stays at home.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct LeftOut {
    path: String,
    /// 1 for a file.
    files: usize,
    bytes: u64,
    why: String,
    /// The person can put it back. Something that leads elsewhere never comes along.
    may_return: bool,
}

/// The page shows the beginning of a long list.
const MOST_NAMES: usize = 300;

impl From<Result<PackList, Problem>> for PackSeen {
    fn from(found: Result<PackList, Problem>) -> Self {
        let list = match found {
            Ok(list) => list,
            Err(problem) => {
                return PackSeen::Refused {
                    reason: problem.to_string(),
                };
            }
        };
        let left_out = list.entries.iter().filter_map(|entry| {
            let why = entry.left_out.as_ref()?;
            Some(LeftOut {
                path: text(&entry.path),
                files: entry.files,
                bytes: entry.bytes,
                why: why.in_words(),
                may_return: *why != Stays::Link,
            })
        });
        PackSeen::Seen {
            count: list.packed().count(),
            bytes: list.bytes(),
            files: list
                .packed()
                .take(MOST_NAMES)
                .map(|entry| text(&entry.path))
                .collect(),
            left_out: left_out.collect(),
        }
    }
}

/// What the name of an assignment is made of.
#[derive(Debug, Clone, Deserialize, TS)]
pub struct PackWords {
    id: String,
    course: String,
    task: String,
    name: String,
    date: String,
}

/// The name of an assignment, or what is still missing.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct Named {
    name: Option<String>,
    problem: Option<String>,
}

impl Named {
    pub fn by(pattern: &str, words: &PackWords) -> Self {
        let word = |name: &str| {
            let word = match name {
                "id" => &words.id,
                "course" => &words.course,
                "task" => &words.task,
                "name" => &words.name,
                "date" => &words.date,
                _ => return None,
            };
            Some(word.clone())
        };
        match pack::fill(pattern, &word) {
            Ok(name) => Named {
                name: Some(name),
                problem: None,
            },
            Err(why) => Named {
                name: None,
                problem: Some(why.to_string()),
            },
        }
    }
}

/// For what a folder is chosen.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum FolderFor {
    Save,
    Pack,
    Search,
    /// For the text file with all cards.
    Cards,
}

/// What a glance into a PDF tells.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "is", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum Glance {
    Opens {
        pages: u32,
        /// Its pages are photos.
        scan: bool,
        signed: bool,
        /// What its owner allows.
        may_change: bool,
        may_copy: bool,
    },
    Refused {
        reason: String,
    },
}

impl From<Result<Pdf, Problem>> for Glance {
    fn from(seen: Result<Pdf, Problem>) -> Self {
        match seen {
            Ok(pdf) => Glance::Opens {
                pages: pdf.count,
                scan: pdf.is_scan(),
                signed: pdf.signed,
                may_change: pdf.may_change,
                may_copy: pdf.may_copy,
            },
            Err(problem) => Glance::Refused {
                reason: problem.to_string(),
            },
        }
    }
}

/// One job of the office. Some take many files and make one.
#[derive(Debug, Clone, Deserialize, TS)]
pub struct PaperWish {
    pub job: u64,
    #[ts(type = "string[]")]
    pub paths: Vec<PathBuf>,
    pub work: Work,
    /// `null` means next to the first original.
    #[ts(type = "string | null")]
    pub folder: Option<PathBuf>,
}

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(tag = "does", rename_all = "kebab-case")]
pub enum Work {
    Join,
    /// A new PDF from these pages, in this order.
    Arrange {
        leaves: Vec<Leaf>,
    },
    /// Parts with so many pages each.
    SplitEvery {
        pages: u32,
    },
    /// First and last page of each part, from 0.
    SplitAt {
        parts: Vec<[u32; 2]>,
    },
    Shrink {
        smallest: bool,
    },
    Pictures {
        #[ts(type = "Format")]
        to: Format,
        dpi: u32,
    },
    /// One PDF from photos.
    Album,
    ToPdf {
        microsoft: bool,
    },
    /// Under a limit, and without place, time and camera.
    #[serde(rename_all = "camelCase")]
    Fit {
        /// `null` when any size is fine.
        limit: Option<Limit>,
        clean: bool,
        /// Save the smallest one when nothing fits.
        or_smallest: bool,
    },
    /// An assignment. Its folder is the only path.
    #[serde(rename_all = "camelCase")]
    Pack {
        /// Without ".zip".
        name: String,
        /// Inside the folder.
        #[ts(type = "string[]")]
        put_back: BTreeSet<PathBuf>,
        /// The ZIP may have so many bytes.
        most: Option<u64>,
    },
    ToWord {
        microsoft: bool,
    },
    Read {
        languages: Vec<String>,
        /// A PDF that looks like the scan, and not only the text.
        pdf: bool,
    },
}

#[derive(Debug, Clone, Copy, Deserialize, TS)]
pub struct Leaf {
    /// From 0.
    pub page: u32,
    /// To the right: 0, 90, 180 or 270.
    pub turn: u16,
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
        /// How large it is, when the job was about that.
        #[serde(skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        bytes: Option<u64>,
        /// What became of a PDF that is a Word file now.
        #[serde(skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        report: Option<Report>,
        /// The words of a scan, page by page.
        #[serde(skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        reading: Option<Vec<ReadPage>>,
    },
    Failed {
        reason: String,
        next: NextStep,
        /// Nothing is wrong: the original can be sent as it is.
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        #[ts(optional, as = "Option<bool>")]
        fine: bool,
        /// The size it can have, when the limit is out of reach.
        #[serde(skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        smallest: Option<u64>,
        log: String,
    },
    Cancelled,
}

/// A pair is always: in the PDF, and in the Word file.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pages: [usize; 2],
    words: [usize; 2],
    pictures: [usize; 2],
    /// Only in the Word file. In a PDF a table is just lines and letters.
    tables: usize,
    look_at: Vec<PageToCheck>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct PageToCheck {
    /// From 1.
    page: usize,
    /// So many words are not in the Word file. With 0, the page only looks different.
    missing: usize,
    /// The first few of them.
    words: Vec<String>,
}

impl From<&Compared> for Report {
    fn from(report: &Compared) -> Self {
        let look_at = report.look_at.iter().map(|(page, why)| {
            let (missing, words) = match why {
                Reason::WordsMissing(missing, words) => (*missing, words.clone()),
                Reason::LooksDifferent => (0, Vec::new()),
            };
            PageToCheck {
                page: *page,
                missing,
                words,
            }
        });
        Report {
            pages: report.pages.into(),
            words: report.words.into(),
            pictures: report.pictures.into(),
            tables: report.tables,
            look_at: look_at.collect(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct ReadPage {
    lines: Vec<ReadLine>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct ReadLine {
    /// Something separates it from the line above.
    starts: bool,
    /// Every second piece is unclear, and the first one is not. Most lines have only one.
    pieces: Vec<String>,
}

/// Word by word this would be ten times as much to send and to draw.
fn pages_of(reading: &Reading) -> Vec<ReadPage> {
    let line = |line: &quintray_core::scan::ReadLine| {
        let mut pieces = vec![String::new()];
        for (i, word) in line.words.iter().enumerate() {
            let is_unclear = pieces.len() % 2 == 0;
            if i > 0
                && let Some(last) = pieces.last_mut()
            {
                last.push(' ');
            }
            if word.unclear() != is_unclear {
                pieces.push(String::new());
            }
            if let Some(last) = pieces.last_mut() {
                last.push_str(&word.text);
            }
        }
        ReadLine {
            starts: line.starts_paragraph,
            pieces,
        }
    };
    let pages = reading.pages.iter();
    pages
        .map(|page| ReadPage {
            lines: page.lines.iter().map(line).collect(),
        })
        .collect()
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
    /// Save the smallest file that can be made, though it is above the limit.
    Smallest,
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
                bytes: done.bytes,
                report: done.report.as_ref().map(Report::from),
                reading: done.reading.as_ref().map(pages_of),
            },
            State::Failed {
                reason,
                next,
                fine,
                smallest,
                log,
            } => JobState::Failed {
                reason: reason.clone(),
                next: match next {
                    Next::Again => NextStep::Again,
                    Next::OtherFormat => NextStep::OtherFormat,
                    Next::OtherCopy => NextStep::OtherCopy,
                    Next::OtherFolder => NextStep::OtherFolder,
                    Next::AskFirst => NextStep::AskFirst,
                    Next::ReadScan => NextStep::ReadScan,
                    Next::Smallest => NextStep::Smallest,
                    Next::Engine => NextStep::Engine,
                    Next::None => NextStep::None,
                },
                fine: *fine,
                smallest: *smallest,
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
    pub office: OfficeFound,
}

/// Which programs for Office files are on this PC. They do not come with Quintray.
#[derive(Debug, Clone, Copy, Serialize, TS)]
pub struct OfficeFound {
    word: bool,
    excel: bool,
    powerpoint: bool,
    libre: bool,
}

impl From<Office> for OfficeFound {
    fn from(office: Office) -> Self {
        OfficeFound {
            word: office.word.is_some(),
            excel: office.excel.is_some(),
            powerpoint: office.powerpoint.is_some(),
            libre: office.libre.is_some(),
        }
    }
}

/// Something that a scan can be written in.
#[derive(Debug, Serialize, TS)]
pub struct Language {
    /// Such as "eng".
    code: String,
    name: String,
}

impl From<Known> for Language {
    fn from(Known { code, name }: Known) -> Self {
        Language { code, name }
    }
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
    Qpdf,
    Pdfium,
    Tesseract,
}

impl Engines {
    /// Starts every engine once. They are asked at the same time, because each takes a moment.
    pub fn ask(engines: &quintray_core::engines::Engines) -> Self {
        std::thread::scope(|all| {
            let version = |engine| all.spawn(move || engines.version(engine).ok());
            let asked = Engine::ALL.map(version);
            let [ffmpeg, ffprobe, magick, qpdf, pdfium, tesseract] =
                asked.map(|answer| answer.join().ok().flatten());
            // FFmpeg is two programs, and nothing works without the one that reads.
            let ffmpeg = ffmpeg.filter(|_| ffprobe.is_some());
            let chip = ffmpeg.as_ref().and_then(|_| engines.chip());
            let found = |id, version| EngineFound { id, version };
            Engines {
                list: vec![
                    found(EngineId::Ffmpeg, ffmpeg),
                    found(EngineId::ImageMagick, magick),
                    found(EngineId::Qpdf, qpdf),
                    found(EngineId::Pdfium, pdfium),
                    found(EngineId::Tesseract, tesseract),
                ],
                chip: chip.map(Chip::name),
                office: engines.office().into(),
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

/// A JPG as the address of a picture, so the page needs no way to the drive.
pub fn as_src(jpg: &[u8]) -> String {
    format!("data:image/jpeg;base64,{}", BASE64_STANDARD.encode(jpg))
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
        one::<Assignment>(&config),
        one::<Settings>(&config),
        one::<Start>(&config),
        one::<Trouble>(&config),
        one::<Paper>(&config),
        one::<FoundFile>(&config),
        one::<Room>(&config),
        one::<FolderFor>(&config),
        one::<LeftOut>(&config),
        one::<PackSeen>(&config),
        one::<PackWords>(&config),
        one::<Named>(&config),
        one::<Glance>(&config),
        one::<Wish>(&config),
        one::<Leaf>(&config),
        one::<Limit>(&config),
        one::<Work>(&config),
        one::<PaperWish>(&config),
        one::<NextStep>(&config),
        one::<PageToCheck>(&config),
        one::<Report>(&config),
        one::<ReadLine>(&config),
        one::<ReadPage>(&config),
        one::<JobState>(&config),
        one::<JobNews>(&config),
        one::<EngineId>(&config),
        one::<EngineFound>(&config),
        one::<OfficeFound>(&config),
        one::<Language>(&config),
        one::<Engines>(&config),
        one::<PastEnd>(&config),
        one::<PastJob>(&config),
        one::<Drag>(&config),
        one::<SearchedFolder>(&config),
        one::<Searched>(&config),
        one::<NotSearched>(&config),
        one::<Added>(&config),
        one::<Waits>(&config),
        one::<IndexNews>(&config),
        one::<Spot>(&config),
        one::<Said>(&config),
        one::<Sighting>(&config),
        one::<Hit>(&config),
        one::<Alone>(&config),
        one::<Answer>(&config),
        one::<FoundText>(&config),
        one::<FoundPicture>(&config),
        one::<Opened>(&config),
        one::<wire_study::Typed>(&config),
        one::<wire_study::CardWords>(&config),
        one::<wire_study::CardFrom>(&config),
        one::<wire_study::Card>(&config),
        one::<wire_study::CardPlace>(&config),
        one::<wire_study::Cards>(&config),
        one::<wire_study::NewCards>(&config),
        one::<wire_study::Aim>(&config),
        one::<wire_study::Asked>(&config),
        one::<wire_study::StudyDay>(&config),
        one::<wire_study::PageIs>(&config),
        one::<wire_study::CardPage>(&config),
        one::<wire_study::Topic>(&config),
        one::<wire_study::Exercise>(&config),
        one::<wire_study::Checked>(&config),
        one::<wire_study::Deadline>(&config),
        one::<wire_study::NewDates>(&config),
    ]
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use quintray_core::{pack_list, scan};

    #[test]
    fn unclear_words_stand_in_every_second_piece() {
        let word = |text: &str, score| scan::Word {
            text: text.into(),
            score,
            place: [0; 4],
        };
        let line = |words: Vec<scan::Word>| scan::ReadLine {
            starts_paragraph: true,
            words,
        };
        let mut page = scan::ReadPage::default();
        page.lines = vec![
            line(vec![word("all", 95), word("is", 91), word("clear", 90)]),
            line(vec![
                word("Qz", 20),
                word("one", 95),
                word("tw0", 30),
                word("thr3e", 31),
            ]),
        ];
        let pages = pages_of(&Reading { pages: vec![page] });
        let pieces: Vec<_> = pages[0].lines.iter().map(|line| &line.pieces).collect();
        assert_eq!(pieces[0], &["all is clear"]);
        assert_eq!(pieces[1], &["", "Qz ", "one ", "tw0 thr3e"]);
    }

    #[test]
    fn a_name_is_filled_or_says_what_is_missing() {
        let mut words = PackWords {
            id: "2211043".into(),
            course: "CSE321".into(),
            task: "Lab 3/4".into(),
            name: String::new(),
            date: "2026-12-31".into(),
        };
        let named = |words: &PackWords| Named::by("{id}_{course}_{task}", words);
        assert_eq!(named(&words).name.unwrap(), "2211043_CSE321_Lab 3-4");
        words.course = " ".into();
        let missing = named(&words);
        assert_eq!(missing.name, None);
        assert_eq!(
            missing.problem.unwrap(),
            "The name still needs your course."
        );
    }

    #[test]
    fn the_page_hears_what_stays_at_home_and_why() {
        let entry = |path: &str, left_out| pack_list::Entry {
            path: path.into(),
            bytes: 5,
            files: 1,
            left_out,
        };
        let list = PackList {
            entries: vec![
                entry(".env", Some(Stays::SecretName("passwords"))),
                entry("elsewhere", Some(Stays::Link)),
                entry("main.rs", None),
            ],
        };
        let PackSeen::Seen {
            count,
            bytes,
            files,
            left_out,
        } = PackSeen::from(Ok(list))
        else {
            panic!("it was refused");
        };
        assert_eq!((count, bytes, files), (1, 5, vec!["main.rs".to_owned()]));
        let may_return: Vec<_> = left_out.iter().map(|out| out.may_return).collect();
        assert_eq!(
            may_return,
            [true, false],
            "nobody can put back what leads elsewhere"
        );
        let refused = PackSeen::from(Err(Problem::NoFolder));
        assert!(matches!(refused, PackSeen::Refused { reason } if reason.contains("not there")));
    }

    #[test]
    fn the_page_asks_for_work_in_its_own_words() {
        let asked = r#"{"job":7,"paths":["D:\\a.pdf"],"folder":null,
            "work":{"does":"arrange","leaves":[{"page":2,"turn":90}]}}"#;
        let wish: PaperWish = serde_json::from_str(asked).unwrap();
        let Work::Arrange { leaves } = wish.work else {
            panic!("another work");
        };
        assert_eq!((leaves[0].page, leaves[0].turn), (2, 90));
        let split: Work = serde_json::from_str(r#"{"does":"split-at","parts":[[0,2]]}"#).unwrap();
        assert!(matches!(split, Work::SplitAt { parts } if parts == [[0, 2]]));
    }
}
