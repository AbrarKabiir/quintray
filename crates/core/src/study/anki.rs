//! Cards as text that Anki accepts. The first lines, which begin with `#`, say how the file is built.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use super::cards::{Error, Result, Study, Typed, Words, insert};
use super::day::Now;
use crate::find::text::decode;
use crate::output::Output;

/// The name of a new file.
const NAME: &str = "Quintray cards";
/// Only we read this column. It says how the back is divided, and how an answer is compared.
const OURS: &str = "Quintray";
const HEAD: &str = "#separator:tab\n#html:false\n#tags column:3\n";
/// A hundred thousand cards are smaller.
const LARGEST: u64 = 50_000_000;
const MOST: usize = 100_000;

/// What a file says.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Read {
    pub cards: Vec<Words>,
    /// Lines without a question or without an answer.
    pub not_cards: u32,
    /// Cards that had pictures or sounds, which are left out.
    pub with_media: u32,
}

/// What has come of a file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Imported {
    pub added: u32,
    /// They were there before.
    pub already: u32,
    pub not_cards: u32,
    pub with_media: u32,
}

/// The whole file.
pub fn write(cards: &[Words]) -> String {
    let mut text = format!("{HEAD}#columns:Front\tBack\tTags\t{OURS}\n");
    for card in cards {
        // Anki shows the steps below the answer.
        let back = if card.working.is_empty() {
            card.back.clone()
        } else {
            format!("{}\n\n{}", card.back, card.working)
        };
        let mut ours = String::new();
        if card.typed.is_some() || !card.working.is_empty() {
            let typed = card.typed.map_or("turned", Typed::name);
            let _ = write!(ours, "{typed} {}", card.back.split('\n').count());
        }
        let fields = [&card.front, &back, &card.tags.join(" "), &ours].map(|field| quote(field));
        text += &fields.join("\t");
        text.push('\n');
    }
    text
}

/// A line that begins with `#` would be a comment, and spaces at the end may get lost.
fn quote(field: &str) -> String {
    let is_plain = !field.contains(['\t', '\n', '\r', '"']) && !field.starts_with('#');
    if is_plain {
        field.to_owned()
    } else {
        format!("\"{}\"", field.replace('"', "\"\""))
    }
}

/// What the lines at the top say.
#[derive(Default)]
struct Head {
    separator: Option<char>,
    html: Option<bool>,
    tags: Vec<String>,
    /// Counted from 0.
    tags_column: Option<usize>,
    /// Columns with things that we do not have: the deck, the kind of card, a number.
    others: Vec<usize>,
    ours: Option<usize>,
}

impl Head {
    /// Reads the top and gives back the rest.
    fn read(mut text: &str) -> (Head, &str) {
        let mut head = Head::default();
        let mut names = "";
        while let Some(line) = text.strip_prefix('#') {
            let (line, rest) = line.split_once('\n').unwrap_or((line, ""));
            text = rest;
            let Some((key, value)) = line.trim_end_matches('\r').split_once(':') else {
                continue;
            };
            let column = || value.trim().parse::<usize>().ok()?.checked_sub(1);
            match key.trim().to_ascii_lowercase().as_str() {
                "separator" => head.separator = separator(value),
                "html" => head.html = Some(value.trim().eq_ignore_ascii_case("true")),
                "tags" => head.tags = value.split_whitespace().map(str::to_owned).collect(),
                "tags column" => head.tags_column = column(),
                "deck column" | "notetype column" | "guid column" => head.others.extend(column()),
                "columns" => names = value,
                _ => {}
            }
        }
        if let Some(separator) = head.separator {
            head.ours = names.split(separator).position(|name| name == OURS);
        }
        (head, text)
    }
}

fn separator(value: &str) -> Option<char> {
    let named = match value.trim().to_ascii_lowercase().as_str() {
        "comma" => ',',
        "semicolon" => ';',
        "tab" => '\t',
        "space" => ' ',
        "pipe" => '|',
        "colon" => ':',
        _ => return value.chars().next(),
    };
    Some(named)
}

/// Reads what we have written, what Anki writes, and tables of other programs. `None` when there is
/// no card in it.
pub fn read(text: &str) -> Option<Read> {
    let (head, rows) = Head::read(text.trim_start_matches('\u{feff}'));
    let separator = head.separator.unwrap_or_else(|| guess(rows));
    let html = head.html.unwrap_or_else(|| {
        ["<br", "<div", "&nbsp;"]
            .iter()
            .any(|sign| rows.contains(sign))
    });
    let mut read = Read::default();
    split(rows, separator, &mut |row| {
        if read.cards.len() >= MOST || row.iter().all(|field| field.trim().is_empty()) {
            return;
        }
        let mut tags = head.tags.clone();
        let mut ours = None;
        let mut sides = Vec::new();
        let mut has_media = false;
        for (i, field) in row.into_iter().enumerate() {
            if head.tags_column == Some(i) {
                tags.push(field);
            } else if head.ours == Some(i) {
                ours = Some(field);
            } else if !head.others.contains(&i) {
                let (text, media) = if html { plain(&field) } else { (field, false) };
                let (text, sound) = without_sounds(text);
                has_media |= media || sound;
                sides.push(text);
            }
        }
        let mut sides = sides.into_iter();
        let mut card = Words {
            front: sides.next().unwrap_or_default(),
            back: sides.next().unwrap_or_default(),
            // More fields of a card in Anki are mostly explanations.
            working: sides
                .filter(|side| !side.trim().is_empty())
                .collect::<Vec<_>>()
                .join("\n"),
            tags,
            typed: None,
        };
        if let Some(ours) = ours {
            divide(&mut card, &ours);
        }
        read.with_media += u32::from(has_media);
        match card.checked() {
            Ok(card) => read.cards.push(card),
            Err(_) => read.not_cards += 1,
        }
    });
    (!read.cards.is_empty()).then_some(read)
}

/// Puts the steps back to where they were: "digits 1" is an answer of one line, and the rest of the
/// back are the steps.
fn divide(card: &mut Words, ours: &str) {
    let Some((typed, lines)) = ours.split_once(' ') else {
        return;
    };
    card.typed = Typed::from_name(typed);
    let Ok(lines) = lines.parse::<usize>() else {
        return;
    };
    let end = card.back.match_indices('\n').nth(lines.saturating_sub(1));
    // Somebody may have changed the answer in Anki. Then all of it stays together.
    if let Some((at, _)) = end
        && let Some(working) = card.back[at..].strip_prefix("\n\n")
    {
        card.working = working.to_owned();
        card.back.truncate(at);
    }
}

/// The sign that stands in the first lines most evenly.
fn guess(rows: &str) -> char {
    ['\t', ';', ',', '|']
        .into_iter()
        .find(|sign| {
            let mut lines = rows.lines().filter(|line| !line.trim().is_empty()).take(5);
            lines.all(|line| line.contains(*sign))
        })
        .unwrap_or('\t')
}

/// Cuts a table into rows. A field in quotation marks can have several lines.
fn split(text: &str, separator: char, on_row: &mut dyn FnMut(Vec<String>)) {
    let mut row = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut letters = text.chars().peekable();
    while let Some(c) = letters.next() {
        let is_start = field.is_empty();
        match c {
            '"' if quoted => {
                if letters.next_if_eq(&'"').is_some() {
                    field.push('"');
                } else {
                    quoted = false;
                }
            }
            _ if quoted => field.push(c),
            '"' if is_start => quoted = true,
            '#' if is_start && row.is_empty() => {
                while letters.next_if(|c| *c != '\n').is_some() {}
                letters.next();
            }
            '\r' if letters.peek() == Some(&'\n') => {}
            '\n' => {
                row.push(std::mem::take(&mut field));
                on_row(std::mem::take(&mut row));
            }
            c if c == separator => row.push(std::mem::take(&mut field)),
            c => field.push(c),
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        on_row(row);
    }
}

/// The text of a little HTML, and whether there was a picture or a sound in it.
fn plain(html: &str) -> (String, bool) {
    let mut text = String::new();
    let mut media = false;
    let mut rest = html;
    while let Some(at) = rest.find(['<', '&']) {
        text += &rest[..at];
        rest = &rest[at..];
        let end = if rest.starts_with('<') { '>' } else { ';' };
        let Some(length) = rest.find(end) else {
            break;
        };
        let inside = &rest[1..length];
        if end == '>' {
            let name = inside.trim_start_matches('/').to_ascii_lowercase();
            let is = |tag: &str| {
                name.strip_prefix(tag)
                    .is_some_and(|rest| !rest.starts_with(|c: char| c.is_ascii_alphanumeric()))
            };
            media |= ["img", "audio", "video", "object"].into_iter().any(is);
            let is_line = ["br", "div", "p", "li", "tr"].into_iter().any(is);
            // A block begins on a new line and ends one. That is one break and not two.
            if is("br") || (is_line && !text.is_empty() && !text.ends_with('\n')) {
                text.push('\n');
            }
        } else if let Some(c) = entity(inside) {
            text.push(c);
        } else {
            // Only a "&" that somebody has written.
            text.push('&');
            rest = &rest[1..];
            continue;
        }
        rest = &rest[length + 1..];
    }
    text += rest;
    (text, media)
}

fn entity(name: &str) -> Option<char> {
    let number = |digits: &str, base| char::from_u32(u32::from_str_radix(digits, base).ok()?);
    match name {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        "nbsp" => Some(' '),
        _ => {
            let digits = name.strip_prefix('#')?;
            match digits.strip_prefix(['x', 'X']) {
                Some(digits) => number(digits, 16),
                None => number(digits, 10),
            }
        }
    }
}

/// Anki writes a sound as `[sound:name.mp3]`.
fn without_sounds(mut text: String) -> (String, bool) {
    let mut found = false;
    while let Some(start) = text.find("[sound:")
        && let Some(length) = text[start..].find(']')
    {
        text.replace_range(start..=start + length, "");
        found = true;
    }
    (text, found)
}

impl Study {
    /// Adds the cards of a file. Those that are there already stay as they are.
    pub fn import(&self, file: &Path, now: Now) -> Result<Imported> {
        let about = fs::metadata(file).map_err(Error::NotRead)?;
        if !about.is_file() || about.len() > LARGEST {
            return Err(Error::NoCards);
        }
        let bytes = fs::read(file).map_err(Error::NotRead)?;
        let read = decode(bytes)
            .as_deref()
            .and_then(read)
            .ok_or(Error::NoCards)?;
        let mut imported = Imported {
            not_cards: read.not_cards,
            with_media: read.with_media,
            ..Imported::default()
        };
        self.change_db(|db| {
            for card in &read.cards {
                let is_there: bool = db
                    .prepare_cached(
                        "SELECT EXISTS (SELECT 1 FROM cards
                             WHERE front = ?1 AND back = ?2 AND deleted IS NULL)",
                    )?
                    .query_row([&card.front, &card.back], |row| row.get(0))?;
                if is_there {
                    imported.already += 1;
                } else {
                    insert(db, card, None, now)?;
                    imported.added += 1;
                }
            }
            Ok(())
        })?;
        Ok(imported)
    }

    /// Writes all cards into a new file in this folder. It only gets its name when reading it gives
    /// the same cards again.
    pub fn export(&self, folder: &Path) -> Result<PathBuf> {
        let mut cards = self.list("", 0, u32::MAX)?.cards;
        if cards.is_empty() {
            return Err(Error::Nothing);
        }
        cards.reverse();
        let cards: Vec<Words> = cards.into_iter().map(|card| card.words).collect();
        let output = Output::new(folder, NAME, "txt")?;
        fs::write(output.partial(), write(&cards))?;
        let written = fs::read_to_string(output.partial())?;
        if read(&written).is_none_or(|read| read.cards != cards) {
            return Err(Error::NotTheSame);
        }
        Ok(output.finish()?)
    }
}
