//! A folder like that of a student: many files of all kinds. In each of them one word stands that is
//! nowhere else, and the place of it is known. Made when a test needs it, and always the same.

use std::fmt::Write as _;
use std::fs;
use std::io::{Cursor, Write as _};
use std::path::{Path, PathBuf};

use flate2::Compression;
use flate2::write::ZlibEncoder;
use quintray_core::find::index::Place;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use super::made::Pdf;

/// One file of the folder.
#[derive(Debug, Clone)]
pub struct Planted {
    pub path: PathBuf,
    /// Stands in this file alone, and where. `None` for a file that has no words to find.
    pub word: Option<(String, Place)>,
}

/// Numbers that look like chance and are the same every time.
pub struct Dice(u64);

impl Dice {
    pub fn new(start: u64) -> Self {
        Dice(start.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    /// From 0 up to, but not including, `end`.
    pub fn roll(&mut self, end: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % end as u64) as usize
    }

    fn pick<'a>(&mut self, from: &[&'a str]) -> &'a str {
        from[self.roll(from.len())]
    }
}

const TOPIC: [&str; 24] = [
    "process",
    "memory",
    "thread",
    "page",
    "deadlock",
    "banker",
    "semaphore",
    "queue",
    "schedule",
    "kernel",
    "cache",
    "segment",
    "the",
    "of",
    "and",
    "is",
    "in",
    "a",
    "to",
    "when",
    "which",
    "মেমোরি",
    "প্রসেস",
    "সিস্টেম",
];
const SYLLABLE: [&str; 20] = [
    "ba", "ke", "li", "mo", "nu", "ra", "se", "ti", "vo", "du", "fa", "ge", "hi", "jo", "ku",
    "pla", "stre", "tion", "ment", "er",
];

/// Often a common word, sometimes one of about eight thousand rare ones.
fn word(dice: &mut Dice) -> String {
    if dice.roll(3) > 0 {
        return dice.pick(&TOPIC).to_owned();
    }
    (0..3).map(|_| dice.pick(&SYLLABLE)).collect()
}

fn sentence(dice: &mut Dice, words: usize) -> String {
    let words: Vec<_> = (0..words).map(|_| word(dice)).collect();
    words.join(" ") + "."
}

/// Only letters that every font has.
fn plain(dice: &mut Dice, words: usize) -> String {
    let mut text = sentence(dice, words);
    text.retain(|c| c.is_ascii());
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Fills the folder with so many files, in folders of forty.
pub fn fill(folder: &Path, count: usize) -> Vec<Planted> {
    let mut all = Vec::with_capacity(count);
    for i in 0..count {
        let dice = &mut Dice::new(i as u64 + 1);
        let inside = folder.join(format!("course {:02}", i / 40));
        fs::create_dir_all(&inside).unwrap();
        let mark = format!("anchor{i:05}");
        // Of a hundred files: 25 notes, 30 with code, 20 PDFs, 10 for Word, 5 for PowerPoint, 5
        // chats, 3 transcripts and 2 without words.
        let (name, bytes, place) = match i % 100 {
            0..25 => notes(dice, i, &mark),
            25..55 => code(dice, i, &mark),
            55..75 => pdf(dice, i, &mark),
            75..85 => docx(dice, i, &mark),
            85..90 => pptx(dice, i, &mark),
            90..95 => chat(dice, i, &mark),
            95..98 => transcript(dice, i, &mark),
            98 => (
                format!("program {i}.exe"),
                b"MZ\x90\0\x03\0\0\0".repeat(500),
                Place::Whole,
            ),
            _ => (format!("empty {i}.txt"), Vec::new(), Place::Whole),
        };
        let path = inside.join(name);
        fs::write(&path, bytes).unwrap();
        all.push(Planted {
            path,
            word: (i % 100 < 98).then_some((mark, place)),
        });
    }
    all
}

type Made = (String, Vec<u8>, Place);

fn notes(dice: &mut Dice, i: usize, mark: &str) -> Made {
    let count = 20 + dice.roll(400);
    let at = dice.roll(count);
    let mut text = String::new();
    for line in 0..count {
        match line % 9 {
            0 => writeln!(text, "# {}", sentence(dice, 3)).unwrap(),
            1 | 8 => text.push('\n'),
            _ => writeln!(text, "{}", sentence(dice, 12)).unwrap(),
        }
        if line == at {
            text.insert_str(text.len() - 1, &format!(" {mark}"));
        }
    }
    let ending = ["md", "txt"][i % 2];
    let name = format!("notes {i}.{ending}");
    (name, text.into_bytes(), Place::Line(at as u32 + 1))
}

fn code(dice: &mut Dice, i: usize, mark: &str) -> Made {
    let count = 30 + dice.roll(600);
    let at = dice.roll(count);
    let mut text = String::new();
    for line in 0..count {
        let (a, b) = (word(dice), plain(dice, 1).replace('.', ""));
        if line == at {
            writeln!(text, "    int {mark} = {line};").unwrap();
        } else if line % 7 == 0 {
            writeln!(text, "// {}", sentence(dice, 8)).unwrap();
        } else {
            writeln!(text, "    call_{b}(\"{a}\", {line});").unwrap();
        }
    }
    let ending = ["py", "java", "c", "cpp", "js", "sql"][i % 6];
    let name = format!("lab_{i}.{ending}");
    (name, text.into_bytes(), Place::Line(at as u32 + 1))
}

fn pdf(dice: &mut Dice, i: usize, mark: &str) -> Made {
    let count = 1 + dice.roll(20);
    let at = dice.roll(count);
    let pages: Vec<Vec<String>> = (0..count)
        .map(|page| {
            let mut lines: Vec<_> = (0..25).map(|_| plain(dice, 10)).collect();
            if page == at {
                lines[12] = format!("Here stands {mark} alone.");
            }
            lines
        })
        .collect();
    (
        format!("slides {i}.pdf"),
        pdf_of(&pages),
        Place::Page(at as u32 + 1),
    )
}

/// A PDF with these lines on each page.
pub fn pdf_of(pages: &[Vec<String>]) -> Vec<u8> {
    let mut pdf = Pdf(vec![Vec::new(), Vec::new()]);
    let font = pdf.add("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>");
    let mut kids = String::new();
    for lines in pages {
        let mut drawn = "BT /F 11 Tf 50 780 Td 16 TL".to_owned();
        for line in lines {
            write!(drawn, " ({line}) Tj T*").unwrap();
        }
        drawn += " ET";
        let mut packed = ZlibEncoder::new(Vec::new(), Compression::fast());
        packed.write_all(drawn.as_bytes()).unwrap();
        let content = pdf.stream("/Filter /FlateDecode", &packed.finish().unwrap());
        let page = pdf.add(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents {content} 0 R \
             /Resources << /Font << /F {font} 0 R >> >> >>"
        ));
        write!(kids, "{page} 0 R ").unwrap();
    }
    pdf.0[0] = b"<< /Type /Catalog /Pages 2 0 R >>".to_vec();
    pdf.0[1] = format!("<< /Type /Pages /Count {} /Kids [{kids}] >>", pages.len()).into();
    pdf.write()
}

/// A ZIP file with these parts.
pub fn zip_of(parts: &[(&str, &str)]) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, text) in parts {
        zip.start_file(*name, SimpleFileOptions::default()).unwrap();
        zip.write_all(text.as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

const W: &str = "xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"";
const OFFICE: &str = "application/vnd.openxmlformats-officedocument";
const LINKS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const KIND: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

/// A Word file with this inside of its body.
pub fn docx_of(body: &str) -> Vec<u8> {
    let types = format!(
        "<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
         <Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
         <Default Extension=\"xml\" ContentType=\"application/xml\"/>\
         <Override PartName=\"/word/document.xml\" ContentType=\"{OFFICE}.wordprocessingml.document.main+xml\"/>\
         </Types>"
    );
    let rels = format!(
        "<Relationships xmlns=\"{LINKS}\"><Relationship Id=\"rId1\" \
         Type=\"{KIND}/officeDocument\" Target=\"word/document.xml\"/></Relationships>"
    );
    zip_of(&[
        ("[Content_Types].xml", &types),
        ("_rels/.rels", &rels),
        (
            "word/document.xml",
            &format!("<w:document {W}><w:body>{body}</w:body></w:document>"),
        ),
    ])
}

pub fn paragraph(text: &str) -> String {
    format!("<w:p><w:r><w:t>{text}</w:t></w:r></w:p>")
}

pub fn heading(text: &str) -> String {
    format!("<w:p><w:pPr><w:pStyle w:val=\"Heading1\"/></w:pPr><w:r><w:t>{text}</w:t></w:r></w:p>")
}

/// What Word writes down where a new page began when it was last shown.
pub const NEW_PAGE: &str = "<w:p><w:r><w:lastRenderedPageBreak/><w:t>.</w:t></w:r></w:p>";

fn docx(dice: &mut Dice, i: usize, mark: &str) -> Made {
    // Word knows its pages. Other programs do not write them down.
    let with_pages = i.is_multiple_of(2);
    let count = 1 + dice.roll(10);
    let at = dice.roll(count);
    let mut body = String::new();
    let mut place = Place::Page(at as u32 + 1);
    for part in 0..count {
        if with_pages && part > 0 {
            body += NEW_PAGE;
        }
        let title = format!("Chapter {} {}", part + 1, word(dice));
        body += &heading(&title);
        for line in 0..6 {
            body += &paragraph(&sentence(dice, 40));
            if part == at && line == 3 {
                body += &paragraph(&format!("Here stands {mark} alone."));
            }
        }
        if part == at && !with_pages {
            place = Place::Heading(title);
        }
    }
    (format!("report {i}.docx"), docx_of(&body), place)
}

/// The words of a slide, and what the speaker wants to say about it.
pub type Slide = (Vec<String>, Option<String>);

/// A presentation. The files in it are numbered from the last slide to the first, because their
/// numbers do not have to say anything about the order.
pub fn pptx_of(slides: &[Slide]) -> Vec<u8> {
    const A: &str = "xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" \
                     xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\" \
                     xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"";
    let shape = |lines: &[String]| -> String {
        let lines = lines
            .iter()
            .map(|line| format!("<a:p><a:r><a:t>{line}</a:t></a:r></a:p>"));
        format!(
            "<p:cSld><p:spTree><p:sp><p:txBody>{}</p:txBody></p:sp></p:spTree></p:cSld>",
            lines.collect::<String>()
        )
    };
    let link = |id: &str, kind: &str, to: &str| {
        format!("<Relationship Id=\"{id}\" Type=\"{KIND}/{kind}\" Target=\"{to}\"/>")
    };
    let links = |inside: &str| format!("<Relationships xmlns=\"{LINKS}\">{inside}</Relationships>");
    let mut parts = vec![
        (
            "[Content_Types].xml".to_owned(),
            format!(
                "<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
                 <Default Extension=\"xml\" ContentType=\"application/xml\"/>\
                 <Override PartName=\"/ppt/presentation.xml\" ContentType=\"{OFFICE}.presentationml.presentation.main+xml\"/>\
                 </Types>"
            ),
        ),
        (
            "_rels/.rels".to_owned(),
            links(&link("rId1", "officeDocument", "ppt/presentation.xml")),
        ),
    ];
    let (mut order, mut all) = (String::new(), String::new());
    for (i, (lines, notes)) in slides.iter().enumerate() {
        let number = slides.len() - i;
        write!(order, "<p:sldId id=\"{}\" r:id=\"rId{number}\"/>", 256 + i).unwrap();
        all += &link(
            &format!("rId{number}"),
            "slide",
            &format!("slides/slide{number}.xml"),
        );
        let slide = format!("<p:sld {A}>{}</p:sld>", shape(lines));
        parts.push((format!("ppt/slides/slide{number}.xml"), slide));
        if let Some(notes) = notes {
            let notes = format!(
                "<p:notes {A}>{}</p:notes>",
                shape(std::slice::from_ref(notes))
            );
            parts.push((format!("ppt/notesSlides/notesSlide{number}.xml"), notes));
            let to = link(
                "rId1",
                "notesSlide",
                &format!("../notesSlides/notesSlide{number}.xml"),
            );
            parts.push((
                format!("ppt/slides/_rels/slide{number}.xml.rels"),
                links(&to),
            ));
        }
    }
    parts.push(("ppt/_rels/presentation.xml.rels".to_owned(), links(&all)));
    let main = format!("<p:presentation {A}><p:sldIdLst>{order}</p:sldIdLst></p:presentation>");
    parts.push(("ppt/presentation.xml".to_owned(), main));
    let parts: Vec<_> = parts
        .iter()
        .map(|(name, text)| (name.as_str(), text.as_str()))
        .collect();
    zip_of(&parts)
}

fn pptx(dice: &mut Dice, i: usize, mark: &str) -> Made {
    let count = 5 + dice.roll(30);
    let at = dice.roll(count);
    let in_notes = dice.roll(2) == 0;
    let slides: Vec<Slide> = (0..count)
        .map(|slide| {
            let mut lines: Vec<_> = (0..5).map(|_| sentence(dice, 8)).collect();
            let mut notes = sentence(dice, 20);
            if slide == at {
                let to = if in_notes { &mut notes } else { &mut lines[2] };
                to.push_str(&format!(" {mark}"));
            }
            (lines, (slide % 2 == 0 || slide == at).then_some(notes))
        })
        .collect();
    let number = at as u32 + 1;
    let place = if in_notes {
        Place::Notes(number)
    } else {
        Place::Slide(number)
    };
    (format!("lecture {i}.pptx"), pptx_of(&slides), place)
}

fn chat(dice: &mut Dice, i: usize, mark: &str) -> Made {
    let count = 200 + dice.roll(2000);
    let at = dice.roll(count);
    let mut text = "01/03/2026, 08:00 - Messages and calls are end-to-end encrypted.\n".to_owned();
    let mut place = Place::Whole;
    for line in 0..count {
        // Forty messages a day, and never past the end of the year.
        let day = (line / 40) as u32;
        let (month, day) = (3 + day / 28, 1 + day % 28);
        let who = dice.pick(&["Nadia", "Rafi", "Sam Miller"]);
        let minutes = 8 * 60 + (line % 40) * 15;
        let clock = format!("{:02}:{:02}", minutes / 60, minutes % 60);
        let mut said = sentence(dice, 7);
        if line == at {
            said += &format!(" {mark}");
            place = Place::Day(format!("2026-{month:02}-{day:02}"));
        }
        writeln!(text, "{day:02}/{month:02}/2026, {clock} - {who}: {said}").unwrap();
    }
    (
        format!("WhatsApp Chat with Group {i}.txt"),
        text.into_bytes(),
        place,
    )
}

fn transcript(dice: &mut Dice, i: usize, mark: &str) -> Made {
    let count = 50 + dice.roll(300);
    let at = dice.roll(count);
    let mut text = "WEBVTT\n\n".to_owned();
    let clock = |s: usize| format!("{:02}:{:02}:{:02}.000", s / 3600, s / 60 % 60, s % 60);
    for cue in 0..count {
        let who = dice.pick(&["Nadia Islam", "Sam Miller"]);
        let mut said = sentence(dice, 9);
        if cue == at {
            said += &format!(" {mark}");
        }
        writeln!(
            text,
            "{} --> {}\n<v {who}>{said}</v>\n",
            clock(cue * 5),
            clock(cue * 5 + 4)
        )
        .unwrap();
    }
    (
        format!("meeting {i}.vtt"),
        text.into_bytes(),
        Place::Second(at as u32 * 5),
    )
}
