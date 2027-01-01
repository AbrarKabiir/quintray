//! Shows a place that was found, so that somebody can read on without opening the file: the words
//! around it, and the page itself with the words marked on it.

use std::ops::Range;
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::ask::{Part, Question, is_direction};
use super::index::Place;
use crate::convert::Problem;
use crate::documents::{Document, recognise};
use crate::engines::{Engine, Engines};
use crate::pdf::from_pdfium;
use crate::pdf_pictures;
use crate::pictures;
use crate::process::Cancel;

/// Large enough to read an A4 page when it is wider than the panel.
const DPI: u32 = 110;
/// The same for a photo, along its longer side.
const LONGEST_SIDE: u32 = 1400;

/// The words of a place, with their lines as they are in the file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Seen {
    pub parts: Vec<Part>,
    /// Which of the parts was found here. The others are only alike.
    pub first: Option<usize>,
    /// More of the file stands before it.
    pub starts_later: bool,
    /// And behind it.
    pub goes_on: bool,
}

/// A page or a photo as it looks.
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub jpg: Vec<u8>,
    /// Where the words are, as parts of its width and height: left, top, width, height.
    pub marks: Vec<[f32; 4]>,
}

/// The letters of a page and where each one is, from `quintray-pages`.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Letters {
    pub text: String,
    /// One for each letter: left, top, right, bottom. `None` for a space that nobody has drawn.
    pub places: Vec<Option<[f32; 4]>>,
}

/// Cuts a text at the marks. `found` is where the one stands that was asked for, in bytes.
pub(super) fn mark_up(text: &str, question: &Question, found: usize) -> (Vec<Part>, Option<usize>) {
    let mut parts = Vec::new();
    let mut first = None;
    let mut at = 0;
    let mut push = |text: &str, marked: bool| {
        // Signs that nobody sees could turn lines around or hide something.
        let is_good = |c: &char| matches!(c, '\n' | '\t') || !(c.is_control() || is_direction(*c));
        let text: String = text.chars().filter(is_good).collect();
        if !text.is_empty() {
            parts.push(Part { text, marked });
        }
        parts.len()
    };
    for mark in question.marks(text) {
        push(&text[at..mark.start], false);
        let count = push(&text[mark.clone()], true);
        if first.is_none() && mark.start >= found {
            first = count.checked_sub(1);
        }
        at = mark.end;
    }
    push(&text[at..], false);
    (parts, first)
}

/// The page or the photo itself. `None` when there is no picture of it, such as for code, or when the
/// file is not as it was. The words are there anyway.
pub fn picture(engines: &Engines, path: &Path, place: &Place, asked: &str) -> Option<Picture> {
    let cancel = Cancel::default();
    match (recognise(path).ok()?, place) {
        (Document::Pdf, Place::Page(number)) => {
            let page = number.checked_sub(1)?;
            let mut drawn = pdf_pictures::small(engines, path, page as usize, 1, DPI).ok()?;
            let jpg = drawn.pop()?;
            // A page whose letters cannot be placed is still worth a look.
            let letters = letters(engines, path, page, &cancel).unwrap_or_default();
            let marks = marks(&letters, &Question::read(asked));
            Some(Picture { jpg, marks })
        }
        (Document::Picture(format), Place::Whole) => {
            let jpg = pictures::small(engines, path, format, LONGEST_SIDE, &cancel).ok()?;
            let marks = Vec::new();
            Some(Picture { jpg, marks })
        }
        _ => None,
    }
}

fn letters(engines: &Engines, pdf: &Path, page: u32, cancel: &Cancel) -> Result<Letters, Problem> {
    let mut said = None;
    engines
        .run(Engine::Pdfium)
        .args(["where", &page.to_string()])
        .args([std::path::absolute(pdf)?])
        .lines(cancel, |line| said = serde_json::from_str(line).ok())
        .map_err(from_pdfium)?;
    said.ok_or_else(|| Problem::Damaged("the page has no letters".into()))
}

/// One box for each word, and two for a word that goes on in the next line.
fn marks(letters: &Letters, question: &Question) -> Vec<[f32; 4]> {
    let mut starts = letters.text.char_indices().map(|(at, _)| at);
    let mut places = letters.places.iter();
    let mut next = || Some((starts.next()?, *places.next()?));
    let mut now = next();
    let mut boxes = Vec::new();
    // The marks come in order, so one walk through the letters is enough.
    for Range { start, end } in question.marks(&letters.text) {
        let mut whole: Option<[f32; 4]> = None;
        while let Some((at, place)) = now {
            if at >= end {
                break;
            }
            if let Some(place) = place.filter(|_| at >= start) {
                whole = Some(match whole {
                    Some(so_far) if is_same_line(&so_far, &place) => around(so_far, place),
                    Some(so_far) => {
                        boxes.push(so_far);
                        place
                    }
                    None => place,
                });
            }
            now = next();
        }
        boxes.extend(whole);
    }
    boxes
        .into_iter()
        .map(|[left, top, right, bottom]| [left, top, right - left, bottom - top])
        .collect()
}

fn is_same_line([_, top, _, bottom]: &[f32; 4], next: &[f32; 4]) -> bool {
    let middle = f32::midpoint(next[1], next[3]);
    (*top..=*bottom).contains(&middle)
}

fn around(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    [
        a[0].min(b[0]),
        a[1].min(b[1]),
        a[2].max(b[2]),
        a[3].max(b[3]),
    ]
}
