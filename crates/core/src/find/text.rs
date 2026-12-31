//! Text files: which letters the bytes stand for, and pieces of some lines each.

use chardetng::{EncodingDetector, Iso2022JpDetection, Utf8Detection};
use encoding_rs::{Encoding, UTF_8, UTF_16LE};

use super::index::{Piece, Place};
use super::read::Skip;

/// So many lines are one piece. Several words are found when they stand in the same one.
const LINES: usize = 40;
/// From here on, a piece ends at an empty line.
const ENOUGH: usize = 20;
/// The most letters of one piece, in bytes.
const BYTES: usize = 4_000;
/// Enough to see what a file is.
const START: usize = 8_000;

/// The text of a file, whatever it was written with. `None` when it is no text.
pub fn decode(bytes: Vec<u8>) -> Option<String> {
    if let Some((encoding, _)) = Encoding::for_bom(&bytes) {
        // `decode` also takes the mark away.
        return is_text(encoding.decode(&bytes).0.into_owned());
    }
    let start = &bytes[..bytes.len().min(START)];
    if start.contains(&0) {
        // Plain letters with two bytes each: every second one is 0, and the others are not.
        let zeros = |from: usize| {
            start
                .iter()
                .skip(from)
                .step_by(2)
                .filter(|b| **b == 0)
                .count()
        };
        let is_wide = zeros(0) == 0 && zeros(1) * 10 > start.len() / 2 * 7;
        let text = is_wide.then(|| UTF_16LE.decode(&bytes).0.into_owned());
        return text.and_then(is_text);
    }
    let bytes = match String::from_utf8(bytes) {
        Ok(text) => return is_text(text),
        Err(error) => error.into_bytes(),
    };
    // One broken letter does not make it another language.
    let text = UTF_8.decode(&bytes).0;
    let broken = text
        .chars()
        .filter(|c| *c == char::REPLACEMENT_CHARACTER)
        .count();
    let special = text.chars().filter(|c| !c.is_ascii()).count();
    if broken * 10 < special {
        return is_text(text.into_owned());
    }
    let mut detector = EncodingDetector::new(Iso2022JpDetection::Deny);
    detector.feed(&bytes, true);
    let encoding = detector.guess(None, Utf8Detection::Deny);
    is_text(encoding.decode(&bytes).0.into_owned())
}

/// Bytes that are no text turn into signs that nobody writes.
fn is_text(text: String) -> Option<String> {
    let mut all = 0;
    let mut odd = 0;
    for c in text.chars().take(START) {
        all += 1;
        let is_usual = matches!(c, '\t' | '\n' | '\r' | '\u{c}' | '\u{1b}');
        if (c.is_control() && !is_usual) || c == char::REPLACEMENT_CHARACTER {
            odd += 1;
        }
    }
    (odd * 50 <= all).then_some(text)
}

/// Cuts a text into pieces and gives each the number of its first line.
pub fn pieces(text: &str, on_piece: &mut dyn FnMut(Piece)) -> Result<(), Skip> {
    let mut found = false;
    let mut give = |first: usize, text: &str| {
        if !text.trim().is_empty() {
            found = true;
            on_piece(Piece {
                place: Place::Line(u32::try_from(first).unwrap_or(u32::MAX)),
                text: text.to_owned(),
            });
        }
    };
    let mut piece = String::new();
    let mut lines = 0;
    let mut first = 1;
    for (number, line) in (1..).zip(text.lines()) {
        let is_full = lines >= LINES || piece.len() + line.len() > BYTES;
        if lines > 0 && (is_full || (lines >= ENOUGH && line.trim().is_empty())) {
            give(first, &piece);
            piece.clear();
            lines = 0;
        }
        if lines == 0 {
            first = number;
        }
        let mut rest = line;
        while rest.len() > BYTES {
            let (head, tail) = split(rest);
            give(number, head);
            rest = tail;
        }
        piece += rest;
        piece.push('\n');
        lines += 1;
    }
    give(first, &piece);
    if found { Ok(()) } else { Err(Skip::NoWords) }
}

/// Splits a long line at its last gap, or anywhere when it has none.
fn split(line: &str) -> (&str, &str) {
    let mut end = BYTES;
    while !line.is_char_boundary(end) {
        end -= 1;
    }
    let gap = line[..end].rfind(char::is_whitespace).filter(|at| *at > 0);
    line.split_at(gap.unwrap_or(end))
}
