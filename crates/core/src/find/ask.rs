//! What a person asks for, and where it stands in a text.

use std::ops::Range;

use super::words::{Word, words};

/// Nobody writes more by hand. A whole page that was pasted would search for ever.
const MOST_WORDS: usize = 32;
/// About three lines in the panel.
const SNIPPET: usize = 180;

/// One word, or several that stand next to each other in this order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Term {
    pub words: Vec<String>,
    /// The last word may go on.
    pub unfinished: bool,
}

/// All of the terms have to be on one page.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Question {
    pub terms: Vec<Term>,
}

impl Question {
    /// Quotation marks keep words together. The last word may be unfinished, because people see
    /// results while they are writing.
    pub fn read(asked: &str) -> Question {
        let mut terms = Vec::new();
        let mut left = MOST_WORDS;
        let mut add = |text: &str, unfinished: bool| {
            let words: Vec<_> = words(text).take(left).map(|word| word.folded).collect();
            left -= words.len();
            if !words.is_empty() {
                terms.push(Term { words, unfinished });
            }
        };
        let is_mark = |c| matches!(c, '"' | '“' | '”' | '„');
        let parts: Vec<&str> = asked.split(is_mark).collect();
        for (i, part) in parts.iter().enumerate() {
            let is_last = i + 1 == parts.len();
            // Every second part stands between two marks.
            if i % 2 == 1 {
                add(part, is_last);
                continue;
            }
            let mut single = part.split_whitespace().peekable();
            while let Some(word) = single.next() {
                add(word, is_last && single.peek().is_none());
            }
        }
        for term in &mut terms {
            // Too much begins with one letter.
            let last = term.words.last().map_or(0, |word| word.chars().count());
            term.unfinished &= last > 1;
        }
        Question { terms }
    }

    pub fn is_empty(&self) -> bool {
        self.terms.is_empty()
    }

    /// The same for SQLite. The words hold only letters and digits, so nothing in them can be an
    /// order.
    pub(super) fn for_sqlite(&self) -> String {
        let terms: Vec<_> = self.terms.iter().map(Term::for_sqlite).collect();
        terms.join(" AND ")
    }

    /// Where the words stand in a text, in order. No two of them overlap.
    pub fn marks(&self, text: &str) -> Vec<Range<usize>> {
        let all: Vec<Word> = words(text).collect();
        let mut marks = Vec::new();
        let mut at = 0;
        while at < all.len() {
            let longest = self
                .terms
                .iter()
                .filter(|term| term.is_at(&all[at..]))
                .map(|term| term.words.len())
                .max();
            if let Some(count) = longest {
                marks.extend(all[at..at + count].iter().map(|word| word.at.clone()));
                at += count;
            } else {
                at += 1;
            }
        }
        marks
    }
}

impl Term {
    pub(super) fn for_sqlite(&self) -> String {
        let star = if self.unfinished { "*" } else { "" };
        format!("\"{}\"{star}", self.words.join(" "))
    }

    fn is_at(&self, text: &[Word]) -> bool {
        let Some((last, others)) = self.words.split_last() else {
            return false;
        };
        let Some(there) = text.get(..self.words.len()) else {
            return false;
        };
        let last_fits = |word: &Word| {
            if self.unfinished {
                word.folded.starts_with(last.as_str())
            } else {
                word.folded == *last
            }
        };
        others.iter().zip(there).all(|(a, b)| *a == b.folded) && there.last().is_some_and(last_fits)
    }
}

/// A piece of a sentence. Some of them are what was asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    pub text: String,
    pub marked: bool,
}

/// The sentence around the words. Where they stand close together, if they are there often.
pub fn snippet(text: &str, question: &Question) -> Vec<Part> {
    cut_out(text, question).0
}

/// The same, and where the first of the words in it stands, in bytes.
pub(super) fn cut_out(text: &str, question: &Question) -> (Vec<Part>, usize) {
    let mut marks = question.marks(text);
    for mark in &mut marks {
        // A program can write a word of thousands of letters. Its beginning says enough.
        mark.end = floor(text, mark.end.min(mark.start + SNIPPET));
    }
    let window = best_window(text, &marks);
    let first = marks.iter().find(|mark| mark.start >= window.start);
    let first = first.map_or(window.start, |mark| mark.start);
    let mut parts = Vec::new();
    if !text[..window.start].trim().is_empty() {
        parts.push(Part {
            text: "…".into(),
            marked: false,
        });
    }
    let mut at = window.start;
    for mark in marks {
        if mark.start < window.start || mark.end > window.end {
            continue;
        }
        push(&mut parts, &text[at..mark.start], false);
        push(&mut parts, &text[mark.clone()], true);
        at = mark.end;
    }
    push(&mut parts, &text[at..window.end], false);
    if !text[window.end..].trim().is_empty() {
        push(&mut parts, "…", false);
    }
    (parts, first)
}

/// Adds text with every gap as one space. Parts of the same kind become one.
fn push(parts: &mut Vec<Part>, text: &str, marked: bool) {
    let mut tidy = String::with_capacity(text.len());
    let ends_with_gap = |parts: &[Part]| {
        parts
            .last()
            .is_none_or(|part| part.text.ends_with([' ', '…']) && part.text != " …")
    };
    for c in text.chars() {
        // Signs that would turn the direction of the whole line around are left out too.
        if c.is_whitespace() || c.is_control() || is_direction(c) {
            if !tidy.ends_with(' ') && !(tidy.is_empty() && ends_with_gap(parts)) {
                tidy.push(' ');
            }
        } else {
            tidy.push(c);
        }
    }
    if tidy.is_empty() {
        return;
    }
    match parts.last_mut() {
        Some(last) if last.marked == marked => last.text.push_str(&tidy),
        _ => parts.push(Part { text: tidy, marked }),
    }
}

pub(crate) fn is_direction(c: char) -> bool {
    matches!(c, '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
}

fn best_window(text: &str, marks: &[Range<usize>]) -> Range<usize> {
    // The stretch with the most marks in it. The first one, when several are alike.
    let mut best = (0, 0..0);
    for (i, first) in marks.iter().enumerate() {
        let inside = marks[i..]
            .iter()
            .take_while(|mark| mark.end - first.start <= SNIPPET)
            .count();
        if inside > best.0 {
            best = (inside, first.start..marks[i + inside - 1].end);
        }
    }
    let core = best.1;
    let room = SNIPPET.saturating_sub(core.len());
    // A third before and the rest behind, because people read on.
    let start = floor(text, core.start.saturating_sub(room / 3));
    let end = floor(
        text,
        (core.end + room - (core.start - start)).min(text.len()),
    );
    let start = if start == 0 {
        text.len() - text.trim_start().len()
    } else {
        // Never in the middle of a word.
        text[start..core.start]
            .char_indices()
            .find(|(_, c)| c.is_whitespace())
            .map_or(core.start, |(gap, c)| start + gap + c.len_utf8())
    };
    let end = if end == text.len() {
        text.trim_end().len().max(core.end)
    } else {
        text[core.end..end]
            .rfind(char::is_whitespace)
            .map_or(core.end, |gap| core.end + gap)
    };
    start.min(end)..end
}

/// The nearest border between two letters at or before `at`.
fn floor(text: &str, at: usize) -> usize {
    (0..=at.min(text.len()))
        .rev()
        .find(|&at| text.is_char_boundary(at))
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn whole(text: &str, asked: &str) -> String {
        snippet(text, &Question::read(asked))
            .into_iter()
            .map(|part| {
                if part.marked {
                    format!("[{}]", part.text)
                } else {
                    part.text
                }
            })
            .collect()
    }

    #[test]
    fn a_question_is_read_as_people_mean_it() {
        let read = |asked: &str| Question::read(asked).for_sqlite();
        assert_eq!(read("banker algorithm"), r#""banker" AND "algorithm"*"#);
        assert_eq!(read("banker "), r#""banker"*"#);
        assert_eq!(
            read(r#""round robin" time"#),
            r#""round robin" AND "time"*"#
        );
        assert_eq!(read(r#""round robin""#), r#""round robin""#);
        assert_eq!(read("next_fit x"), r#""next fit" AND "x""#);
        assert_eq!(read(r#"" OR 1=1 "#), r#""or 1 1""#);
        assert!(Question::read(" ,.- ").is_empty());
    }

    #[test]
    fn short_texts_are_shown_whole() {
        assert_eq!(
            whole("  a \n round\t\trobin b ", "\"round robin\""),
            "a [round] [robin] b"
        );
        assert_eq!(whole("সিস্টেম কল", "সিস্টে"), "[সিস্টেম] কল");
        assert_eq!(whole("nothing here", "elephant"), "nothing here");
        assert_eq!(whole("", "elephant"), "");
    }

    #[test]
    fn it_shows_where_the_words_stand_together() {
        let gap = "word ".repeat(100);
        let text = format!("deadlock {gap} banker and deadlock {gap}");
        let shown = whole(&text, "banker deadlock");
        assert!(shown.contains("[banker] and [deadlock]"), "{shown}");
    }

    #[test]
    fn a_wide_space_is_cut_at_its_edge() {
        for space in ["\u{A0}", "\u{3000}", "\u{2009}"] {
            let gap = format!("word{space}").repeat(100);
            let shown = whole(&format!("{gap}banker{space}{gap}"), "\"banker\"");
            assert!(
                shown.starts_with("…word ") && shown.contains("[banker] word"),
                "{shown}"
            );
        }
    }

    proptest! {
        #[test]
        fn every_text_has_a_snippet(text in "(\\PC|\\s){0,400}", asked in any::<String>()) {
            let question = Question::read(&asked);
            let parts = snippet(&text, &question);
            prop_assert!(parts.iter().all(|part| !part.text.is_empty()));
            question.marks(&text);
        }

        #[test]
        fn a_word_of_the_text_is_marked_in_it(text in "[a-zআ-হ ]{0,400}", at in 0_usize..40) {
            let Some(word) = words(&text).nth(at) else { return Ok(()) };
            let question = Question::read(&format!("\"{}\"", word.folded));
            prop_assert!(question.marks(&text).contains(&word.at));
            prop_assert!(snippet(&text, &question).iter().any(|part| part.marked));
        }
    }
}
