//! Looks into the files of Word, Excel and PowerPoint. Since 2007 they are ZIP files with XML
//! inside, so Quintray can read the words itself and compare them with what an engine made.

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::path::Path;

use quick_xml::events::{BytesStart, Event};
use quick_xml::{Reader, XmlVersion};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use super::App;
use crate::convert::Problem;

/// How much one part of a file may hold after unpacking. A tiny ZIP can claim to be endless.
const LARGEST_PART: u64 = 200_000_000;
/// The same for all parts together.
const LARGEST_FILE: u64 = 2_000_000_000;

/// The first bytes of the format that Office used until 2003. Newer files look like this too when
/// they have a password.
pub(crate) const OLD: [u8; 8] = [0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1];

pub(crate) type Archive = ZipArchive<BufReader<File>>;

/// Which program a file belongs to. `None` when it is no Office file.
pub(crate) fn recognise(path: &Path, start: &[u8]) -> Result<Option<App>, Problem> {
    if start.starts_with(&OLD) {
        // The name of the part that holds the locked file, in the letters that Windows uses.
        let name: Vec<u8> = "EncryptedPackage"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        let bytes = std::fs::read(path).map_err(Problem::Input)?;
        let locked = bytes.windows(name.len()).any(|part| part == name);
        return Err(if locked {
            Problem::OfficePassword
        } else {
            Problem::OldOffice
        });
    }
    if !start.starts_with(b"PK") {
        return Ok(None);
    }
    let Ok(mut archive) = open(path) else {
        // Any other ZIP, or one that is cut off.
        return Ok(None);
    };
    let Ok(types) = part(&mut archive, "[Content_Types].xml") else {
        return Ok(None);
    };
    Ok(KINDS
        .iter()
        .find(|(_, kinds)| kinds.iter().any(|kind| types.contains(kind)))
        .map(|(app, _)| *app))
}

/// What the main part of a file is called in its list of types. The first of each program is the
/// plain one, and the others are files with macros, templates, and shows that start by themselves.
const KINDS: [(App, &[&str]); 3] = [
    (
        App::Word,
        &[
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml",
            "application/vnd.ms-word.document.macroEnabled.main+xml",
            "application/vnd.openxmlformats-officedocument.wordprocessingml.template.main+xml",
            "application/vnd.ms-word.template.macroEnabledTemplate.main+xml",
        ],
    ),
    (
        App::Excel,
        &[
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml",
            "application/vnd.ms-excel.sheet.macroEnabled.main+xml",
            "application/vnd.openxmlformats-officedocument.spreadsheetml.template.main+xml",
            "application/vnd.ms-excel.template.macroEnabled.main+xml",
        ],
    ),
    (
        App::PowerPoint,
        &[
            "application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml",
            "application/vnd.ms-powerpoint.presentation.macroEnabled.main+xml",
            "application/vnd.openxmlformats-officedocument.presentationml.slideshow.main+xml",
            "application/vnd.ms-powerpoint.slideshow.macroEnabled.main+xml",
            "application/vnd.openxmlformats-officedocument.presentationml.template.main+xml",
            "application/vnd.ms-powerpoint.template.macroEnabled.main+xml",
        ],
    ),
];

/// The list of types of the plain file. Office refuses a file whose name and type do not agree.
fn plain(types: &str) -> String {
    let mut types = types.to_owned();
    for (_, kinds) in KINDS {
        for other in &kinds[1..] {
            types = types.replace(other, kinds[0]);
        }
    }
    types
}

/// The parts that hold macros.
fn is_macro(name: &str) -> bool {
    let name = name.rsplit('/').next().unwrap_or(name);
    name.starts_with("vba")
}

/// What a person would see in the file.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Contents {
    pub text: String,
    pub pictures: usize,
    pub tables: usize,
    /// Of a presentation, without the hidden ones.
    pub slides: Option<usize>,
}

pub fn read(path: &Path, app: App) -> Result<Contents, Problem> {
    let mut archive = open(path)?;
    let mut contents = Contents::default();
    match app {
        App::Word => {
            let main = part(&mut archive, "word/document.xml")?;
            words(&main, &mut contents)?;
            for name in ["word/footnotes.xml", "word/endnotes.xml"] {
                if archive.index_for_name(name).is_some() {
                    words(&part(&mut archive, name)?, &mut contents)?;
                }
            }
        }
        App::PowerPoint => {
            let names: Vec<_> = names(&archive)?;
            let slides = names.iter().filter(|name| {
                let number = name.strip_prefix("ppt/slides/slide");
                let number = number.and_then(|rest| rest.strip_suffix(".xml"));
                number.is_some_and(|n| n.chars().all(|c| c.is_ascii_digit()))
            });
            let mut shown = 0;
            for name in slides {
                let slide = part(&mut archive, name)?;
                if !is_hidden(&slide)? {
                    shown += 1;
                    words(&slide, &mut contents)?;
                }
            }
            contents.slides = Some(shown);
        }
        App::Excel => cells(&mut archive, &mut contents)?,
    }
    Ok(contents)
}

/// Copies an Office file for Office to open. Everything in it that would be fetched from somewhere
/// else, such as a linked picture or a template on a server, points to nothing in the copy. Returns
/// how many such things there were. Links that a person can click stay as they are.
///
/// Macros are left out, so the copy is always a plain file, such as `.docx` for a `.docm`.
///
/// The copy also loses the mark of files from the internet, which would make Office open it in a
/// window with a question. Quintray opens it with macros switched off instead.
pub fn safe_copy(from: &Path, to: &Path) -> Result<usize, Problem> {
    let mut archive = open(from)?;
    let mut copy = ZipWriter::new(BufWriter::new(File::create_new(to)?));
    let mut cut = 0;
    for i in 0..archive.len() {
        let file = archive.by_index_raw(i).map_err(damaged)?;
        let name = file.name().map_err(damaged)?.into_owned();
        if is_macro(&name) {
            continue;
        }
        if name == "[Content_Types].xml" {
            drop(file);
            let types = plain(&part(&mut archive, &name)?);
            copy.start_file(name, SimpleFileOptions::default())
                .map_err(saving)?;
            copy.write_all(types.as_bytes())?;
            continue;
        }
        if !name.ends_with(".rels") {
            copy.raw_copy_file(file).map_err(saving)?;
            continue;
        }
        drop(file);
        let (links, foreign) = without_foreign(&part(&mut archive, &name)?)?;
        cut += foreign;
        copy.start_file(name, SimpleFileOptions::default())
            .map_err(saving)?;
        copy.write_all(links.as_bytes())?;
    }
    copy.finish().map_err(saving)?.flush()?;
    Ok(cut)
}

/// A list of links without the ones that Office would follow by itself.
fn without_foreign(links: &str) -> Result<(String, usize), Problem> {
    let mut reader = Reader::from_str(links);
    let mut writer = quick_xml::Writer::new(Vec::new());
    let mut cut = 0;
    loop {
        let event = reader.read_event().map_err(damaged)?;
        let event = match event {
            Event::Eof => break,
            Event::Empty(link) if leads_to_macros(&link)? => continue,
            Event::Empty(link) => Event::Empty(tamed(link, &mut cut)?),
            Event::Start(link) => Event::Start(tamed(link, &mut cut)?),
            other => other,
        };
        writer
            .write_event(event)
            .map_err(|e| Problem::Windows(io::Error::other(e)))?;
    }
    let text = String::from_utf8(writer.into_inner()).map_err(damaged)?;
    Ok((text, cut))
}

fn leads_to_macros(link: &BytesStart) -> Result<bool, Problem> {
    Ok(attribute(link, "Type")?.is_some_and(|kind| kind.ends_with("/vbaProject")))
}

fn tamed<'a>(link: BytesStart<'a>, cut: &mut usize) -> Result<BytesStart<'a>, Problem> {
    let outside = attribute(&link, "TargetMode")?.is_some_and(|mode| mode == "External");
    let kind = attribute(&link, "Type")?.unwrap_or_default();
    if !outside || kind.ends_with("/hyperlink") {
        return Ok(link);
    }
    *cut += 1;
    let id = attribute(&link, "Id")?.unwrap_or_default();
    let mut nothing = BytesStart::new("Relationship");
    nothing.push_attribute(("Id", id.as_str()));
    nothing.push_attribute(("Type", kind.as_str()));
    // NUL is a name that Windows keeps for "nothing". No file can have it.
    nothing.push_attribute(("Target", "file:///NUL"));
    nothing.push_attribute(("TargetMode", "External"));
    Ok(nothing)
}

pub(crate) fn open(path: &Path) -> Result<Archive, Problem> {
    let file = File::open(path).map_err(Problem::Input)?;
    ZipArchive::new(BufReader::new(file)).map_err(damaged)
}

fn names(archive: &Archive) -> Result<Vec<String>, Problem> {
    let names = archive.file_names();
    names
        .map(|name| Ok(name.map_err(damaged)?.into_owned()))
        .collect()
}

pub(crate) fn part(archive: &mut Archive, name: &str) -> Result<String, Problem> {
    let file = archive.by_name(name).map_err(damaged)?;
    let mut text = String::new();
    file.take(LARGEST_PART + 1)
        .read_to_string(&mut text)
        .map_err(damaged)?;
    if text.len() as u64 > LARGEST_PART {
        return Err(Problem::Damaged(format!("{name} is too large")));
    }
    Ok(text)
}

/// Whether all parts together are of a sane size. Office itself would unpack whatever comes.
pub(crate) fn check_size(path: &Path) -> Result<(), Problem> {
    let mut archive = open(path)?;
    let mut all = 0;
    for i in 0..archive.len() {
        // The size in the list can be a lie, but then unpacking stops with an error.
        all += archive.by_index_raw(i).map_err(damaged)?.size();
    }
    if all > LARGEST_FILE {
        return Err(Problem::Damaged("it unpacks to too much".into()));
    }
    Ok(())
}

fn damaged(error: impl ToString) -> Problem {
    Problem::Damaged(error.to_string())
}

fn saving(error: zip::result::ZipError) -> Problem {
    match error {
        zip::result::ZipError::Io(error) => Problem::Windows(error),
        other => damaged(other),
    }
}

pub(crate) fn attribute(tag: &BytesStart, name: &str) -> Result<Option<String>, Problem> {
    for attribute in tag.attributes() {
        let attribute = attribute.map_err(damaged)?;
        if local(attribute.key.as_ref()) == name {
            let value = attribute
                .normalized_value(XmlVersion::Implicit1_0)
                .map_err(damaged)?;
            return Ok(Some(value.into_owned()));
        }
    }
    Ok(None)
}

/// "t" of "w:t". The part in front is only a nickname that each program may choose.
pub(crate) fn local(name: &str) -> &str {
    name.rsplit(':').next().unwrap_or(name)
}

fn is_hidden(slide: &str) -> Result<bool, Problem> {
    let mut reader = Reader::from_str(slide);
    loop {
        match reader.read_event().map_err(damaged)? {
            Event::Start(tag) if local(tag.name().as_ref()) == "sld" => {
                let show = attribute(&tag, "show")?;
                return Ok(show.is_some_and(|show| show == "0" || show == "false"));
            }
            Event::Eof => return Ok(false),
            _ => {}
        }
    }
}

/// Adds the words, pictures and tables of a page or a slide. Word and PowerPoint use the same names
/// for them.
fn words(xml: &str, contents: &mut Contents) -> Result<(), Problem> {
    let mut reader = Reader::from_str(xml);
    let mut in_text = false;
    // The same thing once more, for programs that are older than the first one.
    let mut in_fallback = 0;
    loop {
        match reader.read_event().map_err(damaged)? {
            Event::Start(tag) => match local(tag.name().as_ref()) {
                "Fallback" => in_fallback += 1,
                _ if in_fallback > 0 => {}
                "t" => in_text = true,
                "tbl" => contents.tables += 1,
                "blip" | "imagedata" => contents.pictures += 1,
                _ => {}
            },
            Event::Empty(tag) if in_fallback == 0 => match local(tag.name().as_ref()) {
                "blip" | "imagedata" => contents.pictures += 1,
                "tab" | "br" | "cr" => contents.text.push(' '),
                _ => {}
            },
            Event::End(tag) => match local(tag.name().as_ref()) {
                "Fallback" => in_fallback -= 1,
                "t" => in_text = false,
                "p" if in_fallback == 0 => contents.text.push('\n'),
                _ => {}
            },
            event => {
                if in_text && in_fallback == 0 {
                    add_text(&event, &mut contents.text)?;
                }
                if matches!(event, Event::Eof) {
                    return Ok(());
                }
            }
        }
    }
}

/// XML writes "&" as "&amp;", and quick-xml hands such pieces over one by one.
pub(crate) fn add_text(event: &Event, text: &mut String) -> Result<(), Problem> {
    match event {
        Event::Text(words) => text.push_str(words),
        Event::CData(words) => text.push_str(words),
        Event::GeneralRef(name) => {
            if let Some(letter) = name.resolve_char_ref().map_err(damaged)? {
                text.push(letter);
            } else {
                text.push_str(match name.as_ref() {
                    "amp" => "&",
                    "lt" => "<",
                    "gt" => ">",
                    "quot" => "\"",
                    "apos" => "'",
                    _ => return Err(Problem::Damaged("an unknown sign".into())),
                });
            }
        }
        _ => {}
    }
    Ok(())
}

/// Adds the words in the cells of every sheet that is not hidden. Excel keeps each text once, in a
/// list, and the cells have its number. Numbers are left out: Excel decides how many digits it shows.
fn cells(archive: &mut Archive, contents: &mut Contents) -> Result<(), Problem> {
    let texts = if archive.index_for_name("xl/sharedStrings.xml").is_some() {
        shared_texts(&part(archive, "xl/sharedStrings.xml")?)?
    } else {
        Vec::new()
    };
    let links = targets(&part(archive, "xl/_rels/workbook.xml.rels")?)?;
    for id in visible_sheets(&part(archive, "xl/workbook.xml")?)? {
        let Some(target) = links.get(&id) else {
            continue;
        };
        let name = match target.strip_prefix('/') {
            Some(whole) => whole.to_owned(),
            None => format!("xl/{target}"),
        };
        // A sheet can also be only a chart.
        if !name.contains("worksheets/") {
            continue;
        }
        let sheet = part(archive, &name)?;
        let mut reader = Reader::from_str(&sheet);
        let (mut kind, mut inside, mut value) = (String::new(), false, String::new());
        loop {
            match reader.read_event().map_err(damaged)? {
                Event::Eof => break,
                Event::Start(tag) => match local(tag.name().as_ref()) {
                    "c" => kind = attribute(&tag, "t")?.unwrap_or_default(),
                    "v" | "t" => inside = true,
                    _ => {}
                },
                Event::End(tag) => match local(tag.name().as_ref()) {
                    "v" | "t" => inside = false,
                    "c" => {
                        let value = std::mem::take(&mut value);
                        let text = match kind.as_str() {
                            "s" => value.trim().parse().ok().and_then(|i: usize| texts.get(i)),
                            "inlineStr" | "str" => Some(&value),
                            _ => None,
                        };
                        if let Some(text) = text {
                            contents.text.push_str(text);
                            contents.text.push('\n');
                        }
                    }
                    _ => {}
                },
                event if inside => add_text(&event, &mut value)?,
                _ => {}
            }
        }
    }
    Ok(())
}

fn shared_texts(xml: &str) -> Result<Vec<String>, Problem> {
    let mut reader = Reader::from_str(xml);
    let mut texts = Vec::new();
    // "rPh" says how to pronounce a Japanese word, and is not shown.
    let (mut inside, mut sound) = (false, false);
    loop {
        match reader.read_event().map_err(damaged)? {
            Event::Eof => return Ok(texts),
            Event::Empty(tag) if local(tag.name().as_ref()) == "si" => texts.push(String::new()),
            Event::Start(tag) => match local(tag.name().as_ref()) {
                "si" => texts.push(String::new()),
                "t" => inside = true,
                "rPh" => sound = true,
                _ => {}
            },
            Event::End(tag) => match local(tag.name().as_ref()) {
                "t" => inside = false,
                "rPh" => sound = false,
                _ => {}
            },
            event if inside && !sound => {
                if let Some(text) = texts.last_mut() {
                    add_text(&event, text)?;
                }
            }
            _ => {}
        }
    }
}

/// Where each link of a list goes, by its name.
fn targets(xml: &str) -> Result<HashMap<String, String>, Problem> {
    let mut reader = Reader::from_str(xml);
    let mut targets = HashMap::new();
    loop {
        match reader.read_event().map_err(damaged)? {
            Event::Eof => return Ok(targets),
            Event::Empty(tag) | Event::Start(tag) => {
                if let (Some(id), Some(target)) =
                    (attribute(&tag, "Id")?, attribute(&tag, "Target")?)
                {
                    targets.insert(id, target);
                }
            }
            _ => {}
        }
    }
}

fn visible_sheets(xml: &str) -> Result<Vec<String>, Problem> {
    let mut reader = Reader::from_str(xml);
    let mut sheets = Vec::new();
    loop {
        match reader.read_event().map_err(damaged)? {
            Event::Eof => return Ok(sheets),
            Event::Empty(tag) | Event::Start(tag) if local(tag.name().as_ref()) == "sheet" => {
                let state = attribute(&tag, "state")?.unwrap_or_default();
                if let Some(id) = attribute(&tag, "id")?
                    && !state.to_lowercase().contains("hidden")
                {
                    sheets.push(id);
                }
            }
            _ => {}
        }
    }
}

/// How many words of one text are in another one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Found {
    pub words: usize,
    pub found: usize,
    /// Words in scripts such as Bangla. A PDF stores their shapes and not always their letters, so
    /// they cannot be looked up.
    pub other_scripts: usize,
    /// The first few that are missing, each once.
    pub missing: Vec<String>,
}

/// So many missing words are named. More than that nobody looks up.
const NAMED: usize = 12;

impl Found {
    /// Counts the words of `original` that stand in `new`, a PDF.
    pub fn count(original: &str, new: &str) -> Self {
        Found::look_up(original, new, false)
    }

    /// The same for an `original` that is a PDF. Its words in other scripts may be stored wrongly,
    /// but then both sides got them from the same place.
    pub fn count_all(original: &str, new: &str) -> Self {
        Found::look_up(original, new, true)
    }

    fn look_up(original: &str, new: &str, all_scripts: bool) -> Self {
        let clean = |text: &str| -> Vec<String> {
            let words = text.split(|c: char| !c.is_alphanumeric() && !is_mark(c));
            words
                .filter(|word| !word.is_empty())
                .map(str::to_lowercase)
                .collect()
        };
        let new = clean(new);
        // For words that the PDF cuts at the end of a line, or where it has no space.
        let whole = new.concat();
        let new: HashSet<_> = new.into_iter().collect();
        let mut known: HashMap<String, bool> = HashMap::new();
        let mut count = Found::default();
        for word in clean(original) {
            if !all_scripts && !word.chars().all(is_simple) {
                count.other_scripts += 1;
                continue;
            }
            count.words += 1;
            let there = known.entry(word).or_insert_with_key(|word| {
                let there = new.contains(word)
                    || (word.chars().count() > 2 && whole.contains(word.as_str()));
                if !there && count.missing.len() < NAMED {
                    count.missing.push(word.clone());
                }
                there
            });
            count.found += usize::from(*there);
        }
        count
    }

    /// From 0 to 1.
    pub fn share(&self) -> f64 {
        if self.words == 0 {
            return 1.0;
        }
        self.found as f64 / self.words as f64
    }
}

/// Latin, Greek and Cyrillic letters and all digits up to there: one letter is one shape.
pub(crate) fn is_simple(c: char) -> bool {
    u32::from(c) < 0x530
}

/// The vowel signs of Indian scripts are no letters for Unicode, but they belong to the word.
fn is_mark(c: char) -> bool {
    // Without the two signs that end a sentence.
    matches!(u32::from(c), 0x300..=0x36f | 0x900..=0x963 | 0x966..=0xdff)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_are_found_even_when_a_line_cuts_them() {
        let found = Found::count(
            "The planner decides, 3 times. আমার খাতা",
            "the plan\nner decides",
        );
        assert_eq!(
            found,
            Found {
                words: 5,
                found: 3,
                other_scripts: 2,
                missing: vec!["3".into(), "times".into()],
            }
        );
        assert!((found.share() - 0.6).abs() < 0.001);
        assert!((Found::count("", "x").share() - 1.0).abs() < 0.001);
    }

    #[test]
    fn text_is_read_as_a_person_sees_it() {
        let xml = "<w:body><w:p><w:r><w:t>Fish &amp; chi</w:t></w:r><w:r><w:t>ps</w:t></w:r></w:p>\
            <w:tbl><w:p><w:t>&#65;</w:t><w:tab/><w:t>2</w:t></w:p></w:tbl>\
            <mc:AlternateContent><mc:Choice><a:blip r:embed='x'/></mc:Choice>\
            <mc:Fallback><w:p><w:t>again</w:t><v:imagedata/></w:p></mc:Fallback></mc:AlternateContent>\
            <w:p><w:instrText>PAGE</w:instrText><w:delText>gone</w:delText></w:p></w:body>";
        let mut contents = Contents::default();
        words(xml, &mut contents).unwrap();
        assert_eq!(contents.text.trim(), "Fish & chips\nA 2");
        assert_eq!((contents.pictures, contents.tables), (1, 1));
    }

    #[test]
    fn only_what_office_fetches_by_itself_is_cut() {
        let link = |id: &str, kind: &str, more: &str| {
            format!("<Relationship Id=\"{id}\" Type=\"http://x/{kind}\" {more}/>")
        };
        let links = [
            link("a", "image", "Target=\"media/a.png\""),
            link(
                "b",
                "hyperlink",
                "Target=\"https://example.org\" TargetMode=\"External\"",
            ),
            link(
                "c",
                "image",
                "Target=\"https://example.org/p.png\" TargetMode=\"External\"",
            ),
            link(
                "d",
                "attachedTemplate",
                "Target=\"\\\\server\\t.dotm\" TargetMode=\"External\"",
            ),
            link("e", "vbaProject", "Target=\"vbaProject.bin\""),
        ];
        let links = format!("<Relationships>{}</Relationships>", links.concat());
        let (new, cut) = without_foreign(&links).unwrap();
        assert_eq!(cut, 2);
        assert!(new.contains("media/a.png") && new.contains("https://example.org\""));
        assert!(!new.contains("p.png") && !new.contains("server"), "{new}");
        assert!(!new.contains("vbaProject"), "{new}");
    }
}
