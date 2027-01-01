//! Word and PowerPoint files, with the place of every paragraph.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};

use super::chat;
use super::index::{Piece, Place};
use super::read::Skip;
use crate::office::file::{Archive, add_text, attribute, local, open, part};

/// The most letters of one piece, in bytes. A page has about half as many.
const BYTES: usize = 6_000;

type OnPiece<'a> = &'a mut dyn FnMut(Piece);

// ---- Word ----

pub fn word(path: &Path, on_piece: OnPiece) -> Result<(), Skip> {
    let mut archive = open(path)?;
    let headings = match archive.index_for_name("word/styles.xml") {
        Some(_) => headings(&part(&mut archive, "word/styles.xml")?)?,
        None => HashSet::new(),
    };
    let main = part(&mut archive, "word/document.xml")?;
    if let Some(done) = chat::teams(&every_line(&main)?, on_piece) {
        return done;
    }
    let mut book = Book {
        // Word writes this down when it shows a page. Other programs do not know it.
        has_pages: main.contains("lastRenderedPageBreak"),
        page: 1,
        paragraphs: 0,
        heading: None,
        first: 1,
        text: String::new(),
        from: 0,
        found: false,
        on_piece,
    };
    paragraphs(&main, &mut |part| match part {
        Part::Text(text) => book.text.push_str(text),
        Part::NewLine => book.text.push(' '),
        Part::NewPage if book.has_pages => {
            book.give();
            book.page += 1;
        }
        Part::NewPage => {}
        Part::Start => book.from = book.text.len(),
        Part::End(style) => book.end(&headings, style),
    })?;
    book.give();
    for name in ["word/footnotes.xml", "word/endnotes.xml"] {
        if archive.index_for_name(name).is_some() {
            book.say(Place::Whole, lines(&mut archive, name)?);
        }
    }
    if book.found {
        Ok(())
    } else {
        Err(Skip::NoWords)
    }
}

/// Collects paragraphs until a new page or a new heading begins.
struct Book<'a> {
    has_pages: bool,
    page: u32,
    /// How many have ended.
    paragraphs: u32,
    heading: Option<String>,
    /// The first paragraph of the piece.
    first: u32,
    text: String,
    /// Where the paragraph begins in it.
    from: usize,
    found: bool,
    on_piece: OnPiece<'a>,
}

impl Book<'_> {
    fn end(&mut self, headings: &HashSet<String>, style: Option<&str>) {
        let is_heading = style.is_some_and(|style| {
            headings.contains(style) || style.to_lowercase().starts_with("heading")
        });
        if is_heading && !self.has_pages && !self.text[self.from..].trim().is_empty() {
            let title = self.text.split_off(self.from);
            self.give();
            self.heading = Some(title.split_whitespace().collect::<Vec<_>>().join(" "));
            self.text = title;
        }
        self.text.push('\n');
        self.paragraphs += 1;
        if self.text.len() > BYTES {
            self.give();
        }
    }

    fn give(&mut self) {
        let text = std::mem::take(&mut self.text);
        let place = if self.has_pages {
            Place::Page(self.page)
        } else if let Some(heading) = &self.heading {
            Place::Heading(heading.clone())
        } else {
            Place::Paragraph(self.first)
        };
        self.say(place, text);
        self.first = self.paragraphs + 1;
        self.from = 0;
    }

    fn say(&mut self, place: Place, text: String) {
        if !text.trim().is_empty() {
            self.found = true;
            (self.on_piece)(Piece { place, text });
        }
    }
}

/// The styles that are headings. In Word they are called "heading 1" in every language, and only
/// their short names differ.
fn headings(styles: &str) -> Result<HashSet<String>, Skip> {
    let mut found = HashSet::new();
    let mut style = None;
    each_tag(styles, &mut |tag| {
        match local(tag.name().as_ref()) {
            "style" => style = attribute(tag, "styleId")?,
            "name" => {
                let name = attribute(tag, "val")?.unwrap_or_default().to_lowercase();
                if name.starts_with("heading") || name == "title" {
                    found.extend(style.take());
                }
            }
            _ => {}
        }
        Ok(())
    })?;
    Ok(found)
}

// ---- PowerPoint ----

pub fn slides(path: &Path, on_piece: OnPiece) -> Result<(), Skip> {
    let mut archive = open(path)?;
    let links = links(&mut archive, "ppt/presentation.xml")?;
    let mut order = Vec::new();
    each_tag(&part(&mut archive, "ppt/presentation.xml")?, &mut |tag| {
        if local(tag.name().as_ref()) == "sldId" {
            // There are two with this name, `id` and `r:id`. The one that leads somewhere counts.
            for attribute in tag.attributes().flatten() {
                order.extend(
                    links
                        .get(attribute.value.as_ref())
                        .map(|(_, to)| to.clone()),
                );
            }
        }
        Ok(())
    })?;
    let mut found = false;
    let mut say = |place: Place, text: String| {
        if !text.trim().is_empty() {
            found = true;
            on_piece(Piece { place, text });
        }
    };
    for (number, slide) in (1..).zip(order) {
        say(Place::Slide(number), lines(&mut archive, &slide)?);
        let links = self::links(&mut archive, &slide)?;
        let notes = links
            .values()
            .find(|(kind, _)| kind.ends_with("/notesSlide"));
        if let Some((_, notes)) = notes {
            say(Place::Notes(number), lines(&mut archive, notes)?);
        }
    }
    if found { Ok(()) } else { Err(Skip::NoWords) }
}

fn lines(archive: &mut Archive, name: &str) -> Result<String, Skip> {
    let mut text = String::new();
    paragraphs(&part(archive, name)?, &mut |part| match part {
        Part::Text(more) => text.push_str(more),
        Part::NewLine => text.push(' '),
        Part::End(_) => text.push('\n'),
        Part::Start | Part::NewPage => {}
    })?;
    Ok(text)
}

/// Also the lines inside of a paragraph.
fn every_line(xml: &str) -> Result<Vec<String>, Skip> {
    let mut lines = vec![String::new()];
    paragraphs(xml, &mut |part| match part {
        Part::Text(more) => {
            if let Some(line) = lines.last_mut() {
                line.push_str(more);
            }
        }
        Part::NewLine | Part::End(_) => lines.push(String::new()),
        Part::Start | Part::NewPage => {}
    })?;
    lines.retain(|line| !line.trim().is_empty());
    Ok(lines)
}

/// Where a part of the file leads to: the kind and the name of the other part, by its short name.
fn links(archive: &mut Archive, name: &str) -> Result<HashMap<String, (String, String)>, Skip> {
    let (folder, file) = name.rsplit_once('/').unwrap_or(("", name));
    let list = format!("{folder}/_rels/{file}.rels");
    let mut links = HashMap::new();
    if archive.index_for_name(&list).is_none() {
        return Ok(links);
    }
    each_tag(&part(archive, &list)?, &mut |tag| {
        let get = |name| attribute(tag, name);
        if let (Some(id), Some(kind), Some(to)) = (get("Id")?, get("Type")?, get("Target")?)
            && get("TargetMode")?.is_none_or(|mode| mode != "External")
        {
            links.insert(id, (kind, target(folder, &to)));
        }
        Ok(())
    })?;
    Ok(links)
}

/// `../notesSlides/a.xml` seen from `ppt/slides` is `ppt/notesSlides/a.xml`.
fn target(folder: &str, to: &str) -> String {
    let from = if to.starts_with('/') { "" } else { folder };
    let mut path: Vec<&str> = Vec::new();
    for step in from.split('/').chain(to.split('/')) {
        match step {
            "" | "." => {}
            ".." => drop(path.pop()),
            step => path.push(step),
        }
    }
    path.join("/")
}

// ---- both ----

enum Part<'a> {
    /// A paragraph begins.
    Start,
    Text(&'a str),
    /// Inside of a paragraph.
    NewLine,
    NewPage,
    /// A paragraph has ended. It may have a style.
    End(Option<&'a str>),
}

/// Goes through the paragraphs. Word and PowerPoint use the same names for what is inside of them.
fn paragraphs(xml: &str, on_part: &mut dyn FnMut(Part)) -> Result<(), Skip> {
    let mut reader = Reader::from_str(xml);
    let mut in_text = false;
    // The same thing once more, for older programs, and numbers that a program fills in.
    let mut ignored = 0;
    let mut style: Option<String> = None;
    let mut depth = 0_usize;
    let is_ignored = |name: &str| matches!(name, "Fallback" | "fld");
    loop {
        let event = reader.read_event().map_err(damaged)?;
        match &event {
            Event::Start(tag) | Event::Empty(tag) => {
                let is_start = matches!(event, Event::Start(_));
                depth += usize::from(is_start);
                let name = tag.name();
                match local(name.as_ref()) {
                    name if is_ignored(name) => ignored += u32::from(is_start),
                    _ if ignored > 0 => {}
                    "t" => in_text = is_start,
                    "p" => {
                        style = None;
                        on_part(Part::Start);
                        if !is_start {
                            on_part(Part::End(None));
                        }
                    }
                    "pStyle" => style = attribute(tag, "val")?,
                    "tab" => on_part(Part::Text("\t")),
                    "br" | "cr" => on_part(Part::NewLine),
                    "lastRenderedPageBreak" => on_part(Part::NewPage),
                    _ => {}
                }
            }
            Event::End(tag) => {
                depth = depth.saturating_sub(1);
                match local(tag.name().as_ref()) {
                    name if is_ignored(name) => ignored = ignored.saturating_sub(1),
                    "t" => in_text = false,
                    "p" if ignored == 0 => on_part(Part::End(style.take().as_deref())),
                    _ => {}
                }
            }
            Event::Eof if depth > 0 => return Err(damaged("it is cut off")),
            Event::Eof => return Ok(()),
            _ if in_text && ignored == 0 => {
                let mut text = String::new();
                add_text(&event, &mut text)?;
                // Each paragraph is one line, so that lines can be counted.
                let text = text.replace(['\r', '\n'], " ");
                on_part(Part::Text(&text));
            }
            _ => {}
        }
    }
}

fn each_tag(
    xml: &str,
    on_tag: &mut dyn FnMut(&BytesStart) -> Result<(), Skip>,
) -> Result<(), Skip> {
    let mut reader = Reader::from_str(xml);
    loop {
        match reader.read_event().map_err(damaged)? {
            Event::Start(tag) | Event::Empty(tag) => on_tag(&tag)?,
            Event::Eof => return Ok(()),
            _ => {}
        }
    }
}

fn damaged(error: impl ToString) -> Skip {
    Skip::Damaged(error.to_string())
}
