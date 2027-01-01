//! Exported chats and transcripts. A message is found on its day, and a sentence at its second.

use super::index::{Piece, Place};
use super::read::Skip;

/// The most letters of one piece, in bytes.
const BYTES: usize = 6_000;
/// So many seconds of a recording are one piece.
const SECONDS: u32 = 60;

type OnPiece<'a> = &'a mut dyn FnMut(Piece);

// ---- WhatsApp ----

/// WhatsApp sets this mark before everything that no person has typed.
const BY_THE_PROGRAM: char = '\u{200e}';

/// The start of a message: `12/03/2026, 14:05 - ` or `[12/03/2026, 14:05:33] `. Phones write it in
/// the way of their country, and there is no description of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Date {
    /// In the order in which they stand there.
    numbers: [u32; 3],
    /// When the year comes first or the numbers have dots, there is only one way to read them.
    order: Option<DayFirst>,
}

type DayFirst = bool;

impl Date {
    /// Year, month and day, when there can be such a day.
    fn read(self, day_first: DayFirst) -> Option<(u32, u32, u32)> {
        let [a, b, c] = self.numbers;
        let (year, month, day) = if a > 1000 {
            (a, b, c)
        } else if self.order.unwrap_or(day_first) {
            (c, b, a)
        } else {
            (c, a, b)
        };
        let year = if year < 100 { year + 2000 } else { year };
        // There was no WhatsApp before 2009.
        let is_day =
            (2009..2100).contains(&year) && (1..=12).contains(&month) && (1..=31).contains(&day);
        is_day.then_some((year, month, day))
    }
}

/// Is this a chat? Then all of it is said in pieces, and the answer is whether day and month could be
/// the other way round. `day_first` is what the person has said about that.
pub fn whatsapp(
    text: &str,
    day_first: Option<DayFirst>,
    on_piece: OnPiece,
) -> Option<Result<bool, Skip>> {
    let first = text.lines().find(|line| !line.trim().is_empty())?;
    let (date, _) = head(first)?;
    // There has to be such a day.
    date.read(true).or(date.read(false))?;
    let (order, is_open) = order(text);
    let day_first = order.or(day_first).unwrap_or(true);

    let mut found = false;
    let mut give = |(year, month, day): (u32, u32, u32), text: &mut String| {
        if !text.trim().is_empty() {
            found = true;
            on_piece(Piece {
                place: Place::Day(format!("{year}-{month:02}-{day:02}")),
                text: std::mem::take(text),
            });
        }
        text.clear();
    };
    let mut today = (0, 0, 0);
    let mut said = String::new();
    let mut is_message = false;
    for line in text.lines() {
        let head = head(line).and_then(|(date, rest)| Some((date.read(day_first)?, rest)));
        let line = if let Some((day, rest)) = head {
            if day != today || said.len() > BYTES {
                give(today, &mut said);
                today = day;
            }
            is_message = !is_by_the_program(rest);
            rest
        } else {
            line
        };
        if is_message {
            // These marks only turn the direction of writing around.
            said.extend(line.chars().filter(|c| !is_mark(*c)));
            said.push('\n');
        }
    }
    give(today, &mut said);
    Some(if found {
        Ok(is_open)
    } else {
        Err(Skip::NoWords)
    })
}

/// `Nadia: image omitted` with the mark, or `Nadia: <Media omitted>`.
fn is_by_the_program(message: &str) -> bool {
    let said = message.split_once(": ").map_or(message, |(_, said)| said);
    said.starts_with(BY_THE_PROGRAM) || (said.starts_with('<') && said.trim_end().ends_with('>'))
}

/// Looks at every date. Which reading gives days that exist, in the order of time? The second answer
/// says that both do, and that it makes a difference.
fn order(text: &str) -> (Option<DayFirst>, bool) {
    let mut wrong = [0_usize; 2];
    let mut before = [(0, 0, 0); 2];
    let mut differs = false;
    for (date, _) in text.lines().filter_map(head) {
        let both = [date.read(true), date.read(false)];
        differs |= both[0] != both[1];
        for ((wrong, before), day) in wrong.iter_mut().zip(&mut before).zip(both) {
            match day {
                Some(day) if day >= *before => *before = day,
                // Messages that were sent without a net can come a little late.
                Some(day) if is_the_day_before(day, *before) => {}
                _ => *wrong += 1,
            }
        }
    }
    let [day_first, month_first] = wrong;
    match day_first.cmp(&month_first) {
        std::cmp::Ordering::Less => (Some(true), false),
        std::cmp::Ordering::Greater => (Some(false), false),
        std::cmp::Ordering::Equal => (None, differs),
    }
}

/// Also over the end of a month, and there not very exactly.
fn is_the_day_before(day: (u32, u32, u32), before: (u32, u32, u32)) -> bool {
    let number = |(year, month, day): (u32, u32, u32)| (year * 12 + month) * 31 + day;
    number(before) - number(day) <= 4 && (day.2 >= 28 || before.2 - day.2.min(before.2) == 1)
}

fn is_mark(c: char) -> bool {
    matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}')
}

/// Numbers in the letters of the languages that phones use.
fn digit(c: char) -> Option<u32> {
    const ZEROS: [char; 5] = ['0', '\u{660}', '\u{6f0}', '\u{966}', '\u{9e6}'];
    let value = |zero: &char| (c as u32).checked_sub(*zero as u32).filter(|n| *n < 10);
    ZEROS.iter().find_map(value)
}

/// Goes through the start of a line, letter by letter, and does not see the marks.
struct Letters<'a>(&'a str);

impl Letters<'_> {
    fn peek(&mut self) -> Option<char> {
        self.0 = self.0.trim_start_matches(is_mark);
        self.0.chars().next()
    }

    fn take(&mut self, wanted: impl Fn(char) -> bool) -> Option<char> {
        let c = self.peek().filter(|c| wanted(*c))?;
        self.0 = &self.0[c.len_utf8()..];
        Some(c)
    }

    fn number(&mut self, longest: usize) -> Option<u32> {
        let mut number = None;
        for _ in 0..longest {
            let Some(next) = self.peek().and_then(digit) else {
                break;
            };
            self.take(|_| true);
            number = Some(number.unwrap_or(0) * 10 + next);
        }
        number
    }

    fn gap(&mut self) -> bool {
        let mut any = false;
        while self.take(char::is_whitespace).is_some() {
            any = true;
        }
        any
    }
}

/// Splits a line into its date and the message. `None` when no message begins here.
fn head(line: &str) -> Option<(Date, &str)> {
    let mut letters = Letters(line);
    let in_brackets = letters.take(|c| c == '[').is_some();
    let first = letters.number(4)?;
    let sign = letters.take(|c| matches!(c, '/' | '.' | '-'))?;
    letters.gap();
    let second = letters.number(2)?;
    letters.take(|c| c == sign)?;
    letters.gap();
    let third = letters.number(4)?;
    letters.take(|c| c == '.');
    // A comma, a space, or a word such as "at". In some languages also "in the afternoon".
    let mut between = 0;
    while letters.peek().and_then(digit).is_none() {
        letters.take(|c| !matches!(c, ':' | ']' | '-'))?;
        between += 1;
        if between > 8 {
            return None;
        }
    }
    if between == 0 {
        return None;
    }
    letters.number(2)?;
    letters.take(|c| matches!(c, ':' | '.'))?;
    letters.number(2)?;
    let has_seconds = letters.take(|c| matches!(c, ':' | '.')).is_some();
    if has_seconds {
        letters.number(2)?;
        // Only iPhones write seconds. Without the brackets it is the log of a program.
        if !in_brackets {
            return None;
        }
    }
    // "PM", "p. m." and what other languages have for it.
    for _ in 0..16 {
        let is_end = |c| {
            if in_brackets {
                c == ']'
            } else {
                matches!(c, '-' | '–')
            }
        };
        if letters.take(is_end).is_some() {
            let rest = letters.0.strip_prefix(' ')?;
            let is_clear = first > 1000 || sign != '/';
            let date = Date {
                numbers: [first, second, third],
                order: is_clear.then_some(true),
            };
            return Some((date, rest));
        }
        letters.take(|c| digit(c).is_none() && !matches!(c, ':' | ','))?;
    }
    None
}

// ---- transcripts ----

/// Collects what was said, a minute at a time. Each line is one sentence with its own second.
struct Talk<'a> {
    starts: Vec<u32>,
    text: String,
    who: String,
    found: bool,
    on_piece: OnPiece<'a>,
}

impl<'a> Talk<'a> {
    fn new(on_piece: OnPiece<'a>) -> Self {
        Talk {
            starts: Vec::new(),
            text: String::new(),
            who: String::new(),
            found: false,
            on_piece,
        }
    }

    fn say(&mut self, second: u32, who: &str, said: &str) {
        let said = said.split_whitespace().collect::<Vec<_>>().join(" ");
        if said.is_empty() {
            return;
        }
        let is_long = |first: &u32| second.saturating_sub(*first) >= SECONDS;
        if self.starts.first().is_some_and(is_long) || self.text.len() > BYTES {
            self.give();
        }
        // Once in each piece is enough, or a search for a name would find every line.
        if self.text.is_empty() || who != self.who {
            who.clone_into(&mut self.who);
            if !who.is_empty() {
                self.text += who;
                self.text += ": ";
            }
        }
        self.text += &said;
        self.text.push('\n');
        self.starts.push(second);
    }

    fn give(&mut self) {
        if !self.starts.is_empty() {
            self.found = true;
            (self.on_piece)(Piece {
                place: Place::Seconds(std::mem::take(&mut self.starts)),
                text: std::mem::take(&mut self.text),
            });
        }
    }

    fn end(mut self) -> Result<(), Skip> {
        self.give();
        if self.found {
            Ok(())
        } else {
            Err(Skip::NoWords)
        }
    }
}

/// `1:02:03.450`, or without the hours and without the part behind the dot.
fn second(clock: &str) -> Option<u32> {
    let whole = clock.trim().split(['.', ',']).next()?;
    let parts: Vec<&str> = whole.split(':').collect();
    if !(2..=3).contains(&parts.len()) {
        return None;
    }
    let mut seconds = 0_u32;
    for part in parts {
        if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        // Nobody records for a hundred years, but a damaged file may say so.
        let part = part.parse().unwrap_or(u32::MAX);
        seconds = seconds.saturating_mul(60).saturating_add(part);
    }
    Some(seconds)
}

/// Where a sentence begins, from a line such as `00:00:05.480 --> 00:00:09.120 align:start`.
fn start(line: &str) -> Option<u32> {
    second(line.split_once("-->")?.0)
}

/// Subtitles for the web, the first of the two kinds that Teams gives.
pub fn vtt(text: &str, on_piece: OnPiece) -> Option<Result<(), Skip>> {
    if !text.starts_with("WEBVTT") {
        return None;
    }
    let mut talk = Talk::new(on_piece);
    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        // Titles, notes and numbers stand outside of a sentence.
        let Some(second) = start(line) else {
            continue;
        };
        let mut said = String::new();
        for line in lines.by_ref().take_while(|line| !line.trim().is_empty()) {
            said += line;
            said.push(' ');
        }
        for (who, said) in voices(&said) {
            talk.say(second, &who, &said);
        }
    }
    Some(talk.end())
}

/// Splits `<v Nadia Islam>Hello.</v>` into the name and what was said.
fn voices(text: &str) -> Vec<(String, String)> {
    let mut all = vec![(String::new(), String::new())];
    let mut rest = text;
    while let Some(at) = rest.find('<') {
        let (before, tag) = rest.split_at(at);
        let Some((tag, after)) = tag.split_once('>') else {
            // What is open at the end was cut off.
            rest = before;
            break;
        };
        if let Some(last) = all.last_mut() {
            last.1 += before;
        }
        // Also `<v.loud Nadia Islam>`.
        if let Some(name) = tag.strip_prefix("<v")
            && let Some((_, name)) = name.split_once(' ')
        {
            all.push((plain(name.trim()), String::new()));
        }
        rest = after;
    }
    if let Some(last) = all.last_mut() {
        last.1 += rest;
    }
    all.into_iter()
        .map(|(who, said)| (who, plain(&said)))
        .collect()
}

fn plain(text: &str) -> String {
    [
        ("&lt;", "<"),
        ("&gt;", ">"),
        ("&nbsp;", " "),
        ("&lrm;", ""),
        ("&rlm;", ""),
        // The last one, or "&amp;lt;" would turn into a sign that nobody has written.
        ("&amp;", "&"),
    ]
    .iter()
    .fold(text.to_owned(), |text, (from, to)| text.replace(from, to))
}

/// The other kind: a Word file. Its lines are `0:0:4.10 --> 0:0:9.0` and then the name, or both in
/// one as in `Nadia Islam   0:04`. `None` when the file is something else.
pub fn teams(lines: &[String], on_piece: OnPiece) -> Option<Result<(), Skip>> {
    /// A real one begins to talk soon. That tells it from a timetable.
    const SOON: u32 = 10 * 60;
    let mut heads: Vec<(usize, usize, u32, &str)> = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        if let Some(second) = start(line) {
            let who = lines.get(at + 1).map_or("", |who| who.trim());
            heads.push((at, at + 2, second, who));
        } else if let Some((who, second)) = name_and_time(line) {
            heads.push((at, at + 1, second, who));
        }
    }
    let is_talk = heads.len() >= 2
        && heads[0].2 < SOON
        && heads.iter().zip(&heads[1..]).all(|(a, b)| a.2 <= b.2);
    if !is_talk {
        return None;
    }
    let mut talk = Talk::new(on_piece);
    // The title and the date stand before the first sentence.
    talk.say(0, "", &lines[..heads[0].0].join(" "));
    for (i, &(_, from, second, who)) in heads.iter().enumerate() {
        let to = heads.get(i + 1).map_or(lines.len(), |next| next.0);
        talk.say(
            second,
            who,
            &lines.get(from..to).unwrap_or_default().join(" "),
        );
    }
    Some(talk.end())
}

fn name_and_time(line: &str) -> Option<(&str, u32)> {
    let line = line.trim();
    let (before, clock) = line.rsplit_once(char::is_whitespace)?;
    let who = before.trim_end();
    // One space alone stands in any sentence that ends with a time.
    let is_wide = before.len() > who.len() || line[before.len()..].starts_with('\t');
    let is_name = !who.is_empty() && who.chars().count() <= 100;
    (is_wide && is_name).then_some((who, second(clock)?))
}
