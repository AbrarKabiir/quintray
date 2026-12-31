//! Word and PowerPoint: pages when they are known, headings when not, slides and the speaker's notes.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::library::{self, NEW_PAGE, docx_of, heading, paragraph, pptx_of, zip_of};
use common::{fixture, places, read_all};
use quintray_core::find::index::Place;
use quintray_core::find::read::{Answer, Found, Skip};
use tempfile::TempDir;

struct Desk(TempDir);

impl Desk {
    fn new() -> Self {
        Desk(tempfile::tempdir().unwrap())
    }

    fn file(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.0.path().join(name);
        fs::write(&path, bytes).unwrap();
        path
    }

    fn word(&self, body: &str) -> Found {
        found(&self.file("report.docx", &docx_of(body)))
    }
}

fn found(path: &Path) -> Found {
    match read_all(&[path.to_owned()]).remove(0) {
        Answer::Read(found) => found,
        other => panic!("{path:?}: {other:?}"),
    }
}

#[test]
fn pages_are_named_when_word_has_written_them_down() {
    let desk = Desk::new();
    let split = "<w:p><w:r><w:t>end of two</w:t></w:r><w:r><w:lastRenderedPageBreak/>\
                 <w:t>start of three</w:t></w:r></w:p>";
    // Word writes both when a person has asked for a new page, and that is one page.
    let asked = "<w:p><w:r><w:br w:type=\"page\"/></w:r></w:p>\
                 <w:p><w:r><w:lastRenderedPageBreak/><w:t>four begins</w:t></w:r></w:p>";
    let body = [
        &heading("Paging"),
        &paragraph("on one"),
        NEW_PAGE,
        split,
        asked,
    ]
    .concat();
    let report = desk.word(&body);
    for (asked, page) in [
        ("on one", 1),
        ("end", 2),
        ("three", 3),
        ("four", 4),
        ("paging", 1),
    ] {
        assert_eq!(places(&report, asked), [Place::Page(page)], "{asked}");
    }
}

#[test]
fn without_pages_the_heading_is_named() {
    let desk = Desk::new();
    let body = [
        &paragraph("before"),
        &paragraph("still before"),
        &heading("Page tables"),
        &paragraph("The first level"),
        &heading("Banker's algorithm"),
        &paragraph("safe state"),
    ]
    .map(String::as_str)
    .concat();
    let report = desk.word(&body);
    assert_eq!(places(&report, "still"), [Place::Paragraph(2)]);
    assert_eq!(
        places(&report, "level"),
        [Place::Heading("Page tables".into())]
    );
    assert_eq!(
        places(&report, "safe"),
        [Place::Heading("Banker's algorithm".into())]
    );
    assert_eq!(
        places(&report, "tables"),
        [Place::Heading("Page tables".into())]
    );
}

#[test]
fn without_headings_the_paragraph_is_named() {
    let desk = Desk::new();
    let many: String = (1..=300)
        .map(|i| paragraph(&format!("number{i} is here")))
        .collect();
    let report = desk.word(&many);
    for i in [1, 2, 150, 300] {
        assert_eq!(
            places(&report, &format!("number{i}")),
            [Place::Paragraph(i)]
        );
    }
}

#[test]
fn headings_are_known_in_word_of_any_language() {
    let desk = Desk::new();
    let w = "xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"";
    let styles = format!(
        "<w:styles {w}><w:style w:type=\"paragraph\" w:styleId=\"berschrift1\">\
         <w:name w:val=\"heading 1\"/></w:style></w:styles>"
    );
    let main = format!(
        "<w:document {w}><w:body><w:p><w:pPr><w:pStyle w:val=\"berschrift1\"/></w:pPr>\
         <w:r><w:t>Speicher</w:t></w:r></w:p>{}</w:body></w:document>",
        paragraph("Seiten und Rahmen")
    );
    let plain = docx_of("");
    let types = {
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(plain)).unwrap();
        let part = zip.by_name("[Content_Types].xml").unwrap();
        std::io::read_to_string(part).unwrap()
    };
    let parts = [
        ("[Content_Types].xml", types.as_str()),
        ("word/document.xml", &main),
        ("word/styles.xml", &styles),
    ];
    let report = found(&desk.file("bericht.docx", &zip_of(&parts)));
    assert_eq!(
        places(&report, "rahmen"),
        [Place::Heading("Speicher".into())]
    );
}

#[test]
fn words_are_whole_although_word_cuts_them() {
    let desk = Desk::new();
    let body = "<w:p><w:r><w:t>dead</w:t></w:r><w:r><w:rPr><w:b/></w:rPr><w:t>lock</w:t></w:r>\
                <w:r><w:tab/></w:r><w:r><w:t>free</w:t><w:br/><w:t>state</w:t></w:r></w:p>\
                <w:p><w:del><w:r><w:delText>secret</w:delText></w:r></w:del>\
                <w:r><w:instrText>HYPERLINK</w:instrText></w:r></w:p>\
                <w:tbl><w:tr><w:tc><w:p><w:r><w:t>left</w:t></w:r></w:p></w:tc>\
                <w:tc><w:p><w:r><w:t>right</w:t></w:r></w:p></w:tc></w:tr></w:tbl>";
    let report = desk.word(body);
    for asked in ["deadlock", "free", "state", "left", "right"] {
        assert_eq!(places(&report, asked).len(), 1, "{asked}");
    }
    for asked in ["secret", "hyperlink", "leftright", "lockfree"] {
        assert_eq!(places(&report, asked), [], "{asked}");
    }
}

#[test]
fn slides_have_the_number_that_powerpoint_shows() {
    let desk = Desk::new();
    let slide = |text: &str, notes: Option<&str>| {
        (
            vec!["Title".to_owned(), text.to_owned()],
            notes.map(str::to_owned),
        )
    };
    let bytes = pptx_of(&[
        slide("alpha", None),
        slide("beta", Some("say this slowly")),
        slide("gamma", Some("alpha again")),
    ]);
    let show = found(&desk.file("lecture.pptx", &bytes));
    assert_eq!(places(&show, "beta"), [Place::Slide(2)]);
    assert_eq!(places(&show, "slowly"), [Place::Notes(2)]);
    assert_eq!(places(&show, "alpha"), [Place::Slide(1), Place::Notes(3)]);
    assert_eq!(places(&show, "title").len(), 3);
}

#[test]
fn real_files_are_read() {
    let letter = found(&fixture("letter.docx"));
    let slides = found(&fixture("slides.pptx"));
    assert!(!letter.pieces.is_empty() && !slides.pieces.is_empty());
    let numbers = slides
        .pieces
        .iter()
        .filter(|p| matches!(p.place, Place::Slide(_)));
    assert!(numbers.count() >= 2, "{:?}", slides.pieces);
}

#[test]
fn what_cannot_be_read_says_why() {
    let desk = Desk::new();
    let old = [0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1];
    let wide: Vec<u8> = "EncryptedPackage"
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    let whole = docx_of(&paragraph("words"));
    let broken = zip_of(&[
        (
            "[Content_Types].xml",
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml",
        ),
        ("word/document.xml", "<w:document><w:p>"),
    ]);
    let answers = read_all(&[
        desk.file("old.doc", &[&old[..], &[0; 600]].concat()),
        desk.file("setup.msi", &[&old[..], &[0; 600]].concat()),
        desk.file("locked.docx", &[&old[..], &[0; 600], &wide].concat()),
        desk.file("half.docx", &whole[..whole.len() / 2]),
        desk.file("broken.docx", &broken),
        desk.file("empty.docx", &docx_of("")),
        desk.file("photos.zip", &zip_of(&[("a.txt", "words in a ZIP file")])),
        fixture("marks.xlsx"),
    ]);
    assert_eq!(answers[0], Answer::Skipped(Skip::OldOffice));
    assert_eq!(answers[1], Answer::Skipped(Skip::OtherKind));
    assert_eq!(answers[2], Answer::Skipped(Skip::Password));
    for answer in &answers[3..5] {
        assert!(
            matches!(answer, Answer::Skipped(Skip::Damaged(_))),
            "{answer:?}"
        );
    }
    assert_eq!(answers[5], Answer::Skipped(Skip::NoWords));
    assert_eq!(answers[6], Answer::Skipped(Skip::OtherKind));
    assert_eq!(answers[7], Answer::Skipped(Skip::OtherKind));
}

#[test]
fn a_whole_folder_of_reports_and_lectures() {
    let folder = tempfile::tempdir().unwrap();
    let files: Vec<_> = library::fill(folder.path(), 90).split_off(75);
    let paths: Vec<_> = files.iter().map(|file| file.path.clone()).collect();
    for (file, answer) in files.iter().zip(read_all(&paths)) {
        let Answer::Read(found) = answer else {
            panic!("{:?}: {answer:?}", file.path);
        };
        let (word, place) = file.word.as_ref().unwrap();
        assert_eq!(
            places(&found, word),
            std::slice::from_ref(place),
            "{:?}",
            file.path
        );
    }
}
