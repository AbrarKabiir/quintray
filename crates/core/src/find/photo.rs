//! The words on photos and scans. That takes a second or more for each page, so it only happens in
//! folders where somebody has asked for it.

use std::path::{Path, PathBuf};

use super::index::{Piece, Place};
use super::read::Skip;
use crate::convert::Problem;
use crate::engines::Engines;
use crate::process::Cancel;
use crate::scan::{ReadPage, Word, read_page};

/// How sure Tesseract has to be of the word in the middle, of 100. It also sees letters in leaves and
/// waves. One word says little: on a photo of a page it was right about "circle", with a score of 19.
const SURE_ENOUGH: u8 = 50;
/// A picture with fewer points is an icon.
const SMALLEST: u64 = 50_000;

/// What is needed to read.
#[derive(Debug, Clone)]
pub struct Eyes {
    /// Such as "eng" and "ben".
    pub languages: Vec<String>,
    /// Where a person puts more languages.
    pub own_languages: Option<PathBuf>,
}

/// Reads a photo. The outer error stops everything, and the inner one is only about this file.
pub fn read_photo(
    engines: &Engines,
    photo: &Path,
    eyes: &Eyes,
    cancel: &Cancel,
) -> Result<Result<Vec<Piece>, Skip>, Problem> {
    if let Ok((width, height)) = image::image_dimensions(photo)
        && u64::from(width) * u64::from(height) < SMALLEST
    {
        return Ok(Err(Skip::NoWords));
    }
    let Eyes {
        languages,
        own_languages,
    } = eyes;
    let read = read_page(
        engines,
        photo,
        None,
        languages,
        own_languages.as_deref(),
        cancel,
    );
    Ok(match only_this_file(read)? {
        Ok(page) => piece(Place::Whole, &page)
            .map(|piece| vec![piece])
            .ok_or(Skip::NoWords),
        Err(skip) => Err(skip),
    })
}

/// Reads some pages of a PDF, counted from 1. A page that cannot be read is left out.
pub fn read_scans(
    engines: &Engines,
    pdf: &Path,
    pages: &[u32],
    eyes: &Eyes,
    cancel: &Cancel,
    on_piece: &mut dyn FnMut(Piece),
) -> Result<(), Problem> {
    let Eyes {
        languages,
        own_languages,
    } = eyes;
    for &number in pages {
        let page = Some(number.saturating_sub(1) as usize);
        let read = read_page(
            engines,
            pdf,
            page,
            languages,
            own_languages.as_deref(),
            cancel,
        );
        if let Ok(page) = only_this_file(read)? {
            piece(Place::Page(number), &page)
                .into_iter()
                .for_each(&mut *on_piece);
        }
    }
    Ok(())
}

/// Tells what is wrong with one file from what is wrong with everything.
fn only_this_file(read: Result<ReadPage, Problem>) -> Result<Result<ReadPage, Skip>, Problem> {
    match read {
        Ok(page) => Ok(Ok(page)),
        Err(
            problem @ (Problem::Cancelled
            | Problem::EngineMissing(_)
            | Problem::NoLanguage(_)
            | Problem::Windows(_)),
        ) => Err(problem),
        Err(problem) => Ok(Err(problem.into())),
    }
}

fn piece(place: Place, page: &ReadPage) -> Option<Piece> {
    let is_word = |word: &Word| word.text.chars().filter(|c| c.is_alphanumeric()).count() > 1;
    if page.score() < SURE_ENOUGH || !page.words().any(is_word) {
        return None;
    }
    let lines = page.lines.iter().map(|line| {
        let words: Vec<_> = line.words.iter().map(|word| word.text.as_str()).collect();
        words.join(" ") + "\n"
    });
    let text = lines.collect();
    Some(Piece { place, text })
}
