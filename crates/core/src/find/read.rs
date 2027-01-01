//! Opens files to be searched. That happens in a small program of its own, `quintray-pages`, because
//! a file can come from anywhere (ADR 14). It gets a list of files, so it starts once for many.
//!
//! The first half of this file runs in Quintray, and the second half in the small program.

use std::fs::{self, File};
use std::io::{self, BufReader, Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use zip::ZipArchive;

use super::index::Piece;
use super::{chat, office, text};
use crate::convert::Problem;
use crate::engines::{Engine, Engines};
use crate::formats::{self, Kind, Recognised};
use crate::office::{App, file};
use crate::pdf::NO_LIBRARY;
use crate::process::{Cancel, RunError};
use crate::sys::Sha256;

/// A larger file is no lecture and no notes.
const LARGEST: u64 = 100_000_000;
/// A larger text was written by a program, and nobody searches in it for a sentence.
const LARGEST_TEXT: u64 = 20_000_000;
/// The small program says something after every page. If it is silent for so long, the file holds it.
const SILENCE: Duration = Duration::from_secs(60);

/// One file to read.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Order {
    pub path: PathBuf,
    /// The hash at the last time. If it is still the same, the file is not read.
    pub known: Option<[u8; 32]>,
    /// For a chat with dates such as 3/4: does the day come first? `None` when nobody has said it.
    pub day_first: Option<bool>,
}

impl Order {
    pub fn new(path: &Path) -> Self {
        Order {
            path: path.to_owned(),
            known: None,
            day_first: None,
        }
    }
}

/// What became of a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    Read(Found),
    /// It holds what it held the last time.
    Same,
    /// A picture with this hash. Reading its words takes long, so that is another step.
    Photo([u8; 32]),
    Skipped(Skip),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// SHA-256 of the file.
    pub hash: [u8; 32],
    pub pieces: Vec<Piece>,
    /// Pages of a PDF that have to be read like a photo, from 1.
    pub scans: Vec<u32>,
    /// A chat in which 3/4 can be in March or in April. The person has to say which.
    pub day_or_month: bool,
}

/// Why a file is not searched.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Skip {
    /// A video, a program, and so on. That is no surprise to anybody.
    OtherKind,
    NoWords,
    TooLarge,
    /// Only its name is on this PC. Quintray never starts a download.
    InCloud,
    /// Such as `notes.` or `NUL`, from Linux.
    OddName,
    Password,
    /// Word, Excel or PowerPoint before 2007.
    OldOffice,
    /// The text is for the log.
    Damaged(String),
    /// What Windows says.
    Unreadable(String),
}

impl Skip {
    /// For the person, after the name of the file.
    pub fn in_words(&self) -> &'static str {
        match self {
            Skip::OtherKind => "Quintray does not search in this kind of file.",
            Skip::NoWords => "There are no words in it.",
            Skip::TooLarge => "It is too large.",
            Skip::InCloud => "It is only in the cloud. Open it once, and it is on this PC.",
            Skip::OddName => "Windows cannot open this name.",
            Skip::Password => "It needs a password.",
            Skip::OldOffice => "It is in the format from before 2007.",
            Skip::Damaged(_) => "It is damaged or cut off.",
            Skip::Unreadable(_) => "It cannot be opened. Another program may be using it.",
        }
    }
}

/// Reads the files in their order. `on_answer` hears the place in the list and what became of it.
pub fn read(
    engines: &Engines,
    orders: &[Order],
    cancel: &Cancel,
    on_answer: &mut dyn FnMut(usize, Answer),
) -> Result<(), Problem> {
    let mut next = 0;
    while next < orders.len() {
        let mut list = tempfile::Builder::new()
            .prefix("quintray-list-")
            .tempfile_in(engines.scratch())?;
        for order in &orders[next..] {
            serde_json::to_writer(&mut list, order).map_err(io::Error::other)?;
            list.write_all(b"\n")?;
        }
        let run = engines
            .run(Engine::Pdfium)
            .args(["read"])
            .input(list.path())
            .longest_silence(SILENCE);
        let mut pieces = Vec::new();
        let mut trouble = None;
        let said = run.lines(cancel, |line| match serde_json::from_str(line) {
            Ok(Reply::Piece(piece)) => pieces.push(piece),
            Ok(Reply::End(end)) => {
                let pieces = std::mem::take(&mut pieces);
                let answer = match end {
                    End::Read {
                        hash,
                        scans,
                        day_or_month,
                    } => Answer::Read(Found {
                        hash,
                        pieces,
                        scans,
                        day_or_month,
                    }),
                    End::Same => Answer::Same,
                    End::Photo { hash } => Answer::Photo(hash),
                    End::Skipped(skip) => Answer::Skipped(skip),
                };
                // Never more answers than there were questions.
                if next < orders.len() {
                    on_answer(next, answer);
                    next += 1;
                }
            }
            Err(error) => trouble = Some(error.to_string()),
        });
        let why = match said {
            Ok(_) if next == orders.len() => break,
            Ok(_) => trouble.unwrap_or_else(|| "no answer".into()),
            Err(RunError::Failed { code, .. }) if code == Some(NO_LIBRARY.into()) => {
                return Err(Problem::EngineMissing(Engine::Pdfium));
            }
            Err(RunError::Failed { log, .. }) => log,
            Err(RunError::Stuck) => "it takes for ever".into(),
            Err(other) => return Err(Problem::from_run(other, Engine::Pdfium)),
        };
        // The file that it was reading has ended it. The others get a new start.
        if next < orders.len() {
            on_answer(next, Answer::Skipped(Skip::Damaged(why)));
            next += 1;
        }
    }
    Ok(())
}

// ---- in the small program ----

/// One line from the small program.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Reply {
    Piece(Piece),
    /// The file is done.
    End(End),
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum End {
    Read {
        hash: [u8; 32],
        scans: Vec<u32>,
        day_or_month: bool,
    },
    Same,
    Photo {
        hash: [u8; 32],
    },
    Skipped(Skip),
}

/// Reads one PDF. It says each piece, and returns the pages that have to
/// be read like a photo.
pub type ReadPdf<'a> = &'a dyn Fn(&Path, &mut dyn FnMut(Piece)) -> Result<Vec<u32>, Skip>;

/// Reads one file and says each piece of it at once.
pub fn answer(order: &Order, read_pdf: ReadPdf, on_piece: &mut dyn FnMut(Piece)) -> End {
    match open(order, read_pdf, on_piece) {
        Ok(end) => end,
        Err(skip) => End::Skipped(skip),
    }
}

fn open(order: &Order, read_pdf: ReadPdf, on_piece: &mut dyn FnMut(Piece)) -> Result<End, Skip> {
    let path = &order.path;
    let size = fs::metadata(path).map_err(unreadable)?.len();
    if size == 0 {
        return Err(Skip::NoWords);
    }
    if is_named(path, &["zip"]) {
        // With photos and films it is often very large, but the chat in it is small.
        return zip(order, on_piece);
    }
    if size > LARGEST {
        return Err(Skip::TooLarge);
    }
    let bytes = fs::read(path).map_err(unreadable)?;
    let hash = hash(&bytes).map_err(unreadable)?;
    if order.known == Some(hash) {
        return Ok(End::Same);
    }
    let read = |scans| End::Read {
        hash,
        scans,
        day_or_month: false,
    };
    let start = &bytes[..bytes.len().min(1024)];
    // Readers accept a little rubbish before the first line.
    if start.windows(5).any(|part| part == b"%PDF-") {
        drop(bytes);
        let mut found = false;
        let scans = read_pdf(path, &mut |piece| {
            if !piece.text.trim().is_empty() {
                found = true;
                on_piece(piece);
            }
        })?;
        return if found || !scans.is_empty() {
            Ok(read(scans))
        } else {
            Err(Skip::NoWords)
        };
    }
    if start.starts_with(b"PK\x03\x04") || start.starts_with(&file::OLD) {
        let app = match file::recognise(path, start) {
            // Installers and other programs use the same kind of file.
            Err(Problem::OldOffice) if !is_named(path, &OLD_OFFICE) => return Err(Skip::OtherKind),
            other => other?,
        };
        drop(bytes);
        match app {
            Some(App::Word) => office::word(path, on_piece)?,
            Some(App::PowerPoint) => office::slides(path, on_piece)?,
            None if is_named(path, &["docx", "pptx"]) => {
                return Err(Skip::Damaged("it is no ZIP file".into()));
            }
            Some(App::Excel) | None => return Err(Skip::OtherKind),
        }
        return Ok(read(Vec::new()));
    }
    if start.starts_with(b"{\\rtf") {
        return Err(Skip::OtherKind);
    }
    if matches!(formats::recognise(path), Ok(Recognised::Known { format, .. }) if format.kind() == Kind::Picture)
    {
        return Ok(End::Photo { hash });
    }
    let is_large = size > LARGEST_TEXT;
    let text = text::decode(bytes).ok_or(Skip::OtherKind)?;
    if is_large {
        return Err(Skip::TooLarge);
    }
    if let Some(done) = chat::vtt(&text, on_piece) {
        done?;
        return Ok(read(Vec::new()));
    }
    if is_named(path, &["txt"])
        && let Some(day_or_month) = chat::whatsapp(&text, order.day_first, on_piece)
    {
        return Ok(End::Read {
            hash,
            scans: Vec::new(),
            day_or_month: day_or_month?,
        });
    }
    text::pieces(&text, on_piece)?;
    Ok(read(Vec::new()))
}

fn is_named(path: &Path, names: &[&str]) -> bool {
    let end = path.extension().unwrap_or_default();
    names.iter().any(|name| end.eq_ignore_ascii_case(name))
}

/// Looks for an exported chat in a ZIP. Every other ZIP is left alone.
fn zip(order: &Order, on_piece: &mut dyn FnMut(Piece)) -> Result<End, Skip> {
    /// The chat lies beside the photos. More texts than this are something else.
    const TEXTS: usize = 10;
    let other = |_| Skip::OtherKind;
    let file = File::open(&order.path).map_err(unreadable)?;
    let mut archive = ZipArchive::new(BufReader::new(file)).map_err(other)?;
    let texts: Vec<usize> = (0..archive.len())
        .filter(|i| {
            let name = archive.name_for_index(*i).and_then(Result::ok);
            name.is_some_and(|name| {
                !name.contains(['/', '\\']) && name.to_lowercase().ends_with(".txt")
            })
        })
        .take(TEXTS)
        .collect();
    for text in texts {
        let mut bytes = Vec::new();
        let part = archive.by_index(text).map_err(other)?;
        // What the ZIP says about the size does not have to be true.
        part.take(LARGEST_TEXT + 1)
            .read_to_end(&mut bytes)
            .map_err(|error| Skip::Damaged(error.to_string()))?;
        if bytes.len() as u64 > LARGEST_TEXT {
            continue;
        }
        let hash = hash(&bytes).map_err(unreadable)?;
        if order.known == Some(hash) {
            return Ok(End::Same);
        }
        let Some(text) = text::decode(bytes) else {
            continue;
        };
        if let Some(day_or_month) = chat::whatsapp(&text, order.day_first, on_piece) {
            return Ok(End::Read {
                hash,
                scans: Vec::new(),
                day_or_month: day_or_month?,
            });
        }
    }
    Err(Skip::OtherKind)
}

/// What the files of Office were called until 2003.
const OLD_OFFICE: [&str; 6] = ["doc", "dot", "ppt", "pps", "pot", "xls"];

impl From<Problem> for Skip {
    fn from(problem: Problem) -> Self {
        match problem {
            Problem::OfficePassword | Problem::Password => Skip::Password,
            Problem::OldOffice => Skip::OldOffice,
            Problem::Input(error) => unreadable(error),
            Problem::Damaged(why) => Skip::Damaged(why),
            other => Skip::Damaged(other.to_string()),
        }
    }
}

fn hash(bytes: &[u8]) -> io::Result<[u8; 32]> {
    let mut hash = Sha256::new()?;
    for part in bytes.chunks(1 << 20) {
        hash.add(part)?;
    }
    hash.finish()
}

#[expect(clippy::needless_pass_by_value, reason = "for map_err")]
fn unreadable(error: io::Error) -> Skip {
    Skip::Unreadable(error.to_string())
}
