//! A place that was found is shown: its words around it, and the page itself with the words marked.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use common::library::pdf_of;
use common::{engines, fixture};
use image::{DynamicImage, GenericImage, Rgb, RgbImage};
use quintray_core::find::index::Place;
use quintray_core::find::library::Library;
use quintray_core::find::photo::{Eyes, read_photo};
use quintray_core::find::see::{Picture, Seen, picture};
use quintray_core::process::Cancel;
use tempfile::TempDir;

struct Desk {
    library: Arc<Library>,
    person: TempDir,
    _data: TempDir,
}

fn eyes() -> Eyes {
    Eyes {
        languages: vec!["eng".into(), "ben".into()],
        own_languages: None,
    }
}

impl Desk {
    fn new(files: &[(&str, &[u8])]) -> Self {
        let data = tempfile::tempdir().unwrap();
        let desk = Desk {
            library: Arc::new(Library::open(data.path()).unwrap()),
            person: tempfile::tempdir().unwrap(),
            _data: data,
        };
        for (name, bytes) in files {
            fs::write(desk.person.path().join(name), bytes).unwrap();
        }
        let folder = desk.library.add(desk.person.path()).unwrap();
        desk.library.read_photos(folder.id, true).unwrap();
        let cancel = Cancel::default();
        desk.library
            .catch_up(&engines(), &eyes(), &cancel, &mut |_| {})
            .unwrap();
        desk
    }

    /// The best place, and what is shown of it.
    fn see(&self, asked: &str) -> (PathBuf, Place, Seen) {
        let hit = self.library.search(asked, 1).unwrap().hits.remove(0);
        let seen = self.library.see(&hit.path, &hit.place, asked).unwrap();
        (hit.path, hit.place, seen.unwrap())
    }
}

fn marked(seen: &Seen) -> Vec<&str> {
    let marked = seen.parts.iter().filter(|part| part.marked);
    marked.map(|part| part.text.as_str()).collect()
}

fn whole(seen: &Seen) -> String {
    seen.parts.iter().map(|part| part.text.as_str()).collect()
}

#[test]
fn code_keeps_its_lines_and_shows_what_is_around() {
    let mut code: Vec<String> = (1..=300).map(|n| format!("    let a{n} = {n};")).collect();
    code[149] = "    // the lower fork first\t\u{202E}\u{7}".into();
    let desk = Desk::new(&[("forks.rs", code.join("\n").as_bytes())]);
    let (_, place, seen) = desk.see("lower fork");
    assert_eq!(place, Place::Line(150));
    assert_eq!(marked(&seen), ["lower", "fork"]);
    assert_eq!(seen.parts[seen.first.unwrap()].text, "lower");
    let text = whole(&seen);
    assert!(
        text.contains(
            "\n    let a149 = 149;\n    // the lower fork first\t\n    let a151 = 151;\n"
        )
    );
    // Not the whole file, and it says so.
    assert!(seen.starts_later && seen.goes_on);
    assert!(!text.contains("let a1 = 1;") && !text.contains("let a300 = 300;"));
}

#[test]
fn it_goes_to_the_place_that_was_found_and_not_to_the_first_mark() {
    let far = "word ".repeat(200);
    let text = format!("banker\n{far}\nthe banker and the deadlock\n");
    let desk = Desk::new(&[("a.txt", text.as_bytes())]);
    let (_, place, seen) = desk.see("banker deadlock");
    assert_eq!(place, Place::Line(3));
    let first = seen.first.unwrap();
    assert_eq!(seen.parts[first].text, "banker");
    assert_eq!(seen.parts[first + 2].text, "deadlock");
    assert_eq!(marked(&seen), ["banker", "banker", "deadlock"]);
}

#[test]
fn a_day_in_a_chat_has_the_days_around_it() {
    let chat = "11/03/2026, 14:05 - Nadia: before\n12/03/2026, 14:05 - Rafi: only deadlock?\n\
                13/03/2026, 14:05 - Nadia: after\n";
    let desk = Desk::new(&[("chat.txt", chat.as_bytes())]);
    let (_, place, seen) = desk.see("deadlock");
    assert_eq!(place, Place::Day("2026-03-12".into()));
    let text = whole(&seen);
    assert!(text.contains("before") && text.contains("after"), "{text}");
    assert!(!seen.starts_later && !seen.goes_on);
}

#[test]
fn what_is_gone_or_was_never_there_shows_nothing() {
    let desk = Desk::new(&[("deadlock.txt", b"something else")]);
    let see = |name: &str, place: &Place| {
        let path = desk.person.path().join(name);
        desk.library.see(&path, place, "deadlock").unwrap()
    };
    assert_eq!(see("other.txt", &Place::Whole), None);
    assert_eq!(see("deadlock.txt", &Place::Page(9)), None);
    // It was found by its name. So its beginning is shown.
    let seen = see("deadlock.txt", &Place::Name).unwrap();
    assert_eq!(
        (whole(&seen).trim_end(), seen.first),
        ("something else", None)
    );
}

/// Cuts a mark out of the picture and lets Tesseract read it. It knows nothing of the PDF.
fn read_mark(shown: &Picture, at: usize) -> String {
    let page = image::load_from_memory(&shown.jpg).unwrap().into_rgb8();
    let (width, height) = (page.width() as f32, page.height() as f32);
    let [left, top, wide, high] = shown.marks[at];
    let part = DynamicImage::ImageRgb8(page).crop_imm(
        (left * width) as u32,
        (top * height) as u32,
        (wide * width).ceil() as u32,
        (high * height).ceil() as u32,
    );
    let part = part
        .resize(1200, 90, image::imageops::FilterType::CatmullRom)
        .into_rgb8();
    let mut paper = RgbImage::from_pixel(1400, 400, Rgb([255; 3]));
    paper.copy_from(&part, 100, 150).unwrap();
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("mark.png");
    paper.save(&path).unwrap();
    let pieces = read_photo(&engines(), &path, &eyes(), &Cancel::default()).unwrap();
    pieces.map_or_else(
        |skip| format!("{skip:?}"),
        |pieces| pieces.iter().map(|piece| piece.text.trim()).collect(),
    )
}

#[test]
fn the_marks_on_a_page_lie_on_the_words() {
    let lines = |text: &[&str]| {
        text.iter()
            .map(|line| (*line).to_owned())
            .collect::<Vec<_>>()
    };
    let pdf = pdf_of(&[
        lines(&["another page"]),
        lines(&["four conditions", "for a deadlock to happen", "end"]),
    ]);
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("lecture.pdf");
    fs::write(&path, pdf).unwrap();
    let shown = picture(&engines(), &path, &Place::Page(2), "deadlock").unwrap();
    assert_eq!(shown.marks.len(), 1);
    assert_eq!(read_mark(&shown, 0), "deadlock");
    let two = picture(&engines(), &path, &Place::Page(2), "\"four conditions\"").unwrap();
    assert_eq!(two.marks.len(), 2);
    assert_eq!(read_mark(&two, 1), "conditions");
    let none = picture(&engines(), &path, &Place::Page(1), "deadlock").unwrap();
    assert_eq!(none.marks, [] as [[f32; 4]; 0]);
    assert!(picture(&engines(), &path, &Place::Page(9), "deadlock").is_none());
}

#[test]
fn bangla_and_turned_pages_are_marked_too() {
    let bangla = picture(&engines(), &fixture("bangla.pdf"), &Place::Page(1), "সুন্দর").unwrap();
    assert_eq!(read_mark(&bangla, 0), "সুন্দর");
    // The page lies on its side in the file, and stands upright for the reader.
    let turned = picture(&engines(), &fixture("turned.pdf"), &Place::Page(1), "page").unwrap();
    assert!(!turned.marks.is_empty());
    assert_eq!(read_mark(&turned, 0).to_lowercase(), "page");
}

#[test]
fn photos_and_scans_are_shown_beside_their_words() {
    let photo = picture(&engines(), &fixture("page-photo.jpg"), &Place::Whole, "x").unwrap();
    let small = image::load_from_memory(&photo.jpg).unwrap();
    assert!(small.width().max(small.height()) <= 1400);
    assert_eq!(photo.marks, [] as [[f32; 4]; 0]);
    let scan = picture(&engines(), &fixture("scan.pdf"), &Place::Page(1), "x").unwrap();
    assert!(scan.marks.is_empty() && !scan.jpg.is_empty());
    for (name, place) in [
        ("notes.pdf", Place::Name),
        ("letter.docx", Place::Page(1)),
        ("slides.pptx", Place::Slide(1)),
        ("locked.pdf", Place::Page(1)),
        ("clip.mp4", Place::Whole),
    ] {
        let shown = picture(&engines(), &fixture(name), &place, "x");
        assert!(shown.is_none(), "{name}");
    }
    let gone = fixture("notes.pdf").with_file_name("gone.pdf");
    assert!(picture(&engines(), &gone, &Place::Page(1), "x").is_none());
}
