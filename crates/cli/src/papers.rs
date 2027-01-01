//! The commands for documents.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use clap::{Args, ValueEnum};
use quintray_core::convert::NextStep;
use quintray_core::documents::{Document, recognise};
use quintray_core::formats::Format;
use quintray_core::office::to_pdf::OfficePdf;
use quintray_core::office::to_word::{Report, ToWord, Why};
use quintray_core::pages::{Arrange, Leaf, Parts, Split};
use quintray_core::pdf_pictures::PagePictures;
use quintray_core::picture_pdf::Album;
use quintray_core::queue::Task;
use quintray_core::scan::{Scan, ScanTo};
use quintray_core::shrink::{Photos, Shrink};

use crate::{absolute, folder_of};

/// Where the new files go.
#[derive(Debug, Args)]
pub struct Place {
    /// Where to save. Without this, next to the first original
    #[arg(long)]
    folder: Option<PathBuf>,
}

impl Place {
    pub fn of(&self, first: &Path) -> PathBuf {
        let folder = self.folder.as_deref();
        folder.map_or_else(|| folder_of(first), absolute)
    }

    /// For a file that is made of no other file.
    pub fn or_here(&self) -> PathBuf {
        absolute(self.folder.as_deref().unwrap_or(Path::new(".")))
    }
}

/// Microsoft Office goes online by itself (ADR 17), so somebody has to say yes.
#[derive(Debug, Args)]
pub struct Microsoft {
    /// Yes, Microsoft Office may be used. It may connect to Microsoft by itself
    #[arg(long)]
    pub allow_microsoft: bool,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum Pictures {
    Png,
    Jpg,
}

/// A list of all pages up to a number that somebody mistyped would fill the memory.
const MOST: usize = 100_000;

/// A few pages, as people write them: "1-3,7". From 0 inside.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Range(usize, usize);

impl Range {
    pub fn parse(text: &str) -> Result<Self, String> {
        let wrong = || format!("{text} is not a page or a range such as 2-5");
        let number = |part: &str| -> Result<usize, String> {
            let number: usize = part.trim().parse().map_err(|_| wrong())?;
            if number > MOST {
                return Err(format!("No PDF here has a page {number}"));
            }
            number
                .checked_sub(1)
                .ok_or_else(|| "The first page is 1".into())
        };
        let (first, last) = text.split_once('-').unwrap_or((text, text));
        Ok(Range(number(first)?, number(last)?))
    }

    /// "5-3" goes backwards.
    fn pages(&self) -> Vec<usize> {
        if self.0 <= self.1 {
            (self.0..=self.1).collect()
        } else {
            (self.1..=self.0).rev().collect()
        }
    }
}

pub fn join(files: Vec<PathBuf>, place: &Place) -> Arc<dyn Task> {
    Arc::new(Arrange {
        folder: place.of(&files[0]),
        inputs: files,
        leaves: None,
    })
}

/// `order` are the pages to keep, and `turn` such as "2:90".
pub fn arrange(
    file: PathBuf,
    order: &[Range],
    turn: &[(Range, u16)],
    place: &Place,
) -> Arc<dyn Task> {
    let turned = |page: usize| {
        let wanted = turn
            .iter()
            .filter(|(range, _)| range.pages().contains(&page));
        wanted.map(|(_, degrees)| degrees).sum::<u16>() % 360
    };
    let pages = order.iter().flat_map(Range::pages);
    let leaves = pages.map(|page| Leaf {
        file: 0,
        page,
        turn: turned(page),
    });
    Arc::new(Arrange {
        leaves: Some(leaves.collect()),
        folder: place.of(&file),
        inputs: vec![file],
    })
}

pub fn turn(text: &str) -> Result<(Range, u16), String> {
    let (pages, degrees) = text.split_once(':').ok_or("Write it as 2:90 or 1-3:180")?;
    match degrees {
        "90" => Ok((Range::parse(pages)?, 90)),
        "180" => Ok((Range::parse(pages)?, 180)),
        "270" => Ok((Range::parse(pages)?, 270)),
        _ => Err("Pages can be turned by 90, 180 or 270".into()),
    }
}

pub fn split(input: PathBuf, every: u32, at: &[Range], place: &Place) -> Arc<dyn Task> {
    let parts = if at.is_empty() {
        Parts::Every(every as usize)
    } else {
        Parts::Ranges(at.iter().map(|range| (range.0, range.1)).collect())
    };
    Arc::new(Split {
        folder: place.of(&input),
        input,
        parts,
    })
}

pub fn shrink(files: Vec<PathBuf>, small: bool, place: &Place) -> Vec<Arc<dyn Task>> {
    let task = |input: PathBuf| -> Arc<dyn Task> {
        Arc::new(Shrink {
            folder: place.of(&input),
            input,
            photos: if small { Photos::Small } else { Photos::Good },
        })
    };
    files.into_iter().map(task).collect()
}

pub fn pictures(
    input: PathBuf,
    to: Pictures,
    dpi: u32,
    pages: &[Range],
    place: &Place,
) -> Arc<dyn Task> {
    let pages: Vec<_> = pages.iter().flat_map(Range::pages).collect();
    Arc::new(PagePictures {
        folder: place.of(&input),
        input,
        pages: (!pages.is_empty()).then_some(pages),
        to: match to {
            Pictures::Png => Format::Png,
            Pictures::Jpg => Format::Jpg,
        },
        dpi,
    })
}

/// All pictures become one PDF. Every Office file becomes one of its own. What a file is, its content
/// decides. A file that is neither gets its error from the job.
pub fn to_pdf(files: Vec<PathBuf>, microsoft: bool, place: &Place) -> Vec<Arc<dyn Task>> {
    let is_picture = |file: &PathBuf| matches!(recognise(file), Ok(Document::Picture(_)));
    let (pictures, others): (Vec<_>, Vec<_>) = files.into_iter().partition(is_picture);
    let mut tasks: Vec<Arc<dyn Task>> = Vec::new();
    if let Some(first) = pictures.first() {
        tasks.push(Arc::new(Album {
            folder: place.of(first),
            inputs: pictures,
        }));
    }
    tasks.extend(others.into_iter().map(|input| -> Arc<dyn Task> {
        Arc::new(OfficePdf {
            folder: place.of(&input),
            input,
            microsoft,
        })
    }));
    tasks
}

pub fn to_word(files: Vec<PathBuf>, microsoft: bool, place: &Place) -> Vec<Arc<dyn Task>> {
    let task = |input: PathBuf| -> Arc<dyn Task> {
        Arc::new(ToWord {
            folder: place.of(&input),
            input,
            microsoft,
        })
    };
    files.into_iter().map(task).collect()
}

pub fn read(
    files: Vec<PathBuf>,
    languages: Vec<String>,
    own: PathBuf,
    pdf: bool,
    place: &Place,
) -> Arc<dyn Task> {
    Arc::new(Scan {
        folder: place.of(&files[0]),
        inputs: files,
        languages,
        own_languages: Some(own),
        to: if pdf { ScanTo::Pdf } else { ScanTo::Text },
    })
}

/// The words that are missing, page by page. The notes only say which pages.
pub fn missing(report: &Report) -> Vec<String> {
    let lines = report.look_at.iter().filter_map(|(page, why)| match why {
        Why::WordsMissing(all, first) => {
            let more = if first.len() < *all {
                " and others"
            } else {
                ""
            };
            Some(format!(
                "Page {page}, not found: {}{more}",
                first.join(", ")
            ))
        }
        Why::LooksDifferent => None,
    });
    lines.collect()
}

/// What helps, in the words of the command line.
pub fn advice(next: NextStep, file: &str) -> Option<String> {
    match next {
        NextStep::AskFirst => Some("If that is fine for you, add --allow-microsoft.".into()),
        NextStep::Smallest => Some("To save that one, add --or-smallest.".into()),
        NextStep::ReadScan => Some(format!("Try: quintray read \"{file}\"")),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_are_written_as_people_do() {
        let pages = |text| Range::parse(text).map(|range| range.pages());
        assert_eq!(pages("2-4"), Ok(vec![1, 2, 3]));
        assert_eq!(pages("4-2"), Ok(vec![3, 2, 1]));
        assert_eq!(pages("7"), Ok(vec![6]));
        for wrong in [
            "",
            "0",
            "1-999999999999",
            "99999999999999999999999",
            "x",
            "1-",
            "-3",
            "1-2-3",
            "1.5",
        ] {
            assert!(pages(wrong).is_err(), "{wrong}");
        }
        assert_eq!(turn("1-2:90"), Ok((Range(0, 1), 90)));
        assert!(turn("1:45").is_err() && turn("90").is_err());
    }
}
