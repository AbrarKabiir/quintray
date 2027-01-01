//! Everything that a stranger's file, an odd name or a strange question can do to the search.
//! Whatever happens, every good file is found, no file changes, and the index comes to an end.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::io::{Cursor, Write as _};
use std::os::windows::ffi::OsStringExt as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};

use common::library::{docx_of, paragraph, pdf_of, zip_of};
use common::{engines, fixture};
use quintray_core::engines::{Engine, Engines};
use quintray_core::find::index::Place;
use quintray_core::find::library::{CaughtUp, Library};
use quintray_core::find::photo::Eyes;
use quintray_core::find::read::Skip;
use quintray_core::process::Cancel;
use tempfile::TempDir;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

struct Desk {
    person: TempDir,
    _data: TempDir,
    library: Arc<Library>,
    engines: Engines,
}

impl Desk {
    fn new() -> Self {
        let data = tempfile::tempdir().unwrap();
        Desk {
            person: tempfile::tempdir().unwrap(),
            library: Arc::new(Library::open(data.path()).unwrap()),
            engines: engines(),
            _data: data,
        }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.person.path().join(name)
    }

    fn file(&self, name: &str, bytes: impl AsRef<[u8]>) {
        fs::write(self.path(name), bytes).unwrap();
    }

    fn catch_up(&self) -> CaughtUp {
        let eyes = Eyes {
            languages: vec!["eng".into()],
            own_languages: None,
        };
        let library = &self.library;
        library
            .catch_up(&self.engines, &eyes, &Cancel::default(), &mut |_| {})
            .unwrap()
    }

    /// Reads the whole folder. Nothing in it may change by that.
    fn read(&self) -> CaughtUp {
        let before = all_of(self.person.path());
        let folder = self.library.add(self.person.path()).unwrap();
        let caught = self.catch_up();
        assert!(before == all_of(self.person.path()), "a file has changed");
        // The next time there is nothing to do, whatever was in there.
        assert_eq!(self.catch_up().read, 0);
        let _ = folder;
        caught
    }

    fn names(&self, asked: &str) -> Vec<String> {
        let hits = self.library.search(asked, 100).unwrap().hits;
        let mut names: Vec<_> = hits
            .iter()
            .filter(|hit| hit.place != Place::Name)
            .map(|hit| hit.path.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    fn why(&self, name: &str) -> Option<Skip> {
        let folder = &self.library.folders().all[0];
        let skipped = self.library.skipped(folder.id).unwrap();
        let mut all = skipped.into_iter();
        all.find(|(path, _)| path.ends_with(name))
            .map(|(_, why)| why)
    }
}

/// With this in front, Windows changes no name on its way to the drive.
fn as_written(path: &Path) -> PathBuf {
    let mut long = OsString::from(r"\\?\");
    long.push(path);
    long.into()
}

fn all_of(folder: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut all = BTreeMap::new();
    for entry in fs::read_dir(as_written(folder)).unwrap() {
        let entry = entry.unwrap();
        if entry.file_type().unwrap().is_file() {
            let bytes = fs::read(entry.path()).unwrap();
            all.insert(entry.path(), bytes);
        }
    }
    all
}

/// Numbers that look random and are the same in each run.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % sides as u64) as usize
    }
}

fn damaged(mut bytes: Vec<u8>, seed: u64) -> Vec<u8> {
    let mut dice = Dice(seed * 7_919 + bytes.len() as u64);
    for _ in 0..=dice.roll(20) {
        if bytes.len() < 2 {
            break;
        }
        let at = dice.roll(bytes.len());
        match dice.roll(3) {
            0 => bytes[at] = dice.roll(256) as u8,
            1 => {
                let end = (at + dice.roll(400)).min(bytes.len());
                bytes.drain(at..end);
            }
            _ => bytes.truncate(at.max(16)),
        }
    }
    bytes
}

// ---- files that do harm ----

#[test]
fn damaged_files_hide_no_good_one() {
    let desk = Desk::new();
    let chat = "12/03/2026, 14:05 - Nadia: anchor\n".repeat(50);
    let mut kinds: Vec<(String, Vec<u8>)> = [
        "notes.pdf",
        "bangla.pdf",
        "letter.docx",
        "slides.pptx",
        "photo.jpg",
    ]
    .iter()
    .map(|name| ((*name).to_owned(), fs::read(fixture(name)).unwrap()))
    .collect();
    kinds.push(("chat.txt".into(), chat.clone().into_bytes()));
    kinds.push(("chat.zip".into(), zip_of(&[("_chat.txt", &chat)])));
    kinds.push((
        "talk.vtt".into(),
        b"WEBVTT\n\n00:00:01.000 --> 00:00:02.000\n<v Sami>anchor</v>\n".repeat(20),
    ));
    for seed in 1..=30_u64 {
        for (name, bytes) in &kinds {
            desk.file(&format!("{seed:02} {name}"), damaged(bytes.clone(), seed));
        }
        desk.file(&format!("{seed:02} good.txt"), "lighthouse");
    }
    let caught = desk.read();
    assert_eq!(caught.read, 30 * 9);
    assert_eq!(desk.names("lighthouse").len(), 30);
}

#[test]
fn small_files_that_unpack_to_large_ones_are_left_out() {
    let desk = Desk::new();
    let zip = |name: &str, unpacked: usize| {
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        for (part, text) in [
            ("[Content_Types].xml", String::from(TYPES)),
            ("_rels/.rels", String::from(RELS)),
        ] {
            zip.start_file(part, SimpleFileOptions::default()).unwrap();
            zip.write_all(text.as_bytes()).unwrap();
        }
        zip.start_file(name, SimpleFileOptions::default()).unwrap();
        let piece = vec![b' '; 1 << 20];
        for _ in 0..unpacked >> 20 {
            zip.write_all(&piece).unwrap();
        }
        zip.finish().unwrap().into_inner()
    };
    desk.file("bomb.docx", zip("word/document.xml", 3 << 30));
    desk.file("bomb.pptx", zip("ppt/presentation.xml", 3 << 30));
    desk.file("bomb.zip", zip("WhatsApp Chat with Nadia.txt", 3 << 30));
    // Boxes in boxes in boxes: whoever opens each by calling itself runs out of room.
    let deep = format!(
        "{}anchor{}",
        "<w:sdt><w:sdtContent>".repeat(200_000),
        "</w:sdtContent></w:sdt>".repeat(200_000)
    );
    desk.file("deep.docx", docx_of(&deep));
    desk.file("deep.pdf", pdf_in_boxes(50_000));
    desk.file("good.docx", docx_of(&paragraph("lighthouse")));
    let start = Instant::now();
    desk.read();
    assert!(
        start.elapsed() < Duration::from_secs(60),
        "{:?}",
        start.elapsed()
    );
    assert_eq!(desk.names("lighthouse"), ["good.docx"]);
    // The ZIP is no chat, and so it is of no interest.
    for (name, is_named) in [
        ("bomb.docx", true),
        ("bomb.pptx", true),
        ("bomb.zip", false),
    ] {
        assert_eq!(desk.why(name).is_some(), is_named, "{name}");
    }
}

const TYPES: &str = r#"<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="xml" ContentType="application/xml"/><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/ppt/presentation.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml"/></Types>"#;
const RELS: &str = r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="r1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#;

/// A PDF whose list of pages is a list in a list in a list.
fn pdf_in_boxes(deep: usize) -> Vec<u8> {
    let good = pdf_of(&[vec!["anchor".into()]]);
    let boxes = format!(
        "99 0 obj\n{}{}\nendobj\n",
        "[".repeat(deep),
        "]".repeat(deep)
    );
    let mut bytes = good;
    bytes.extend_from_slice(boxes.as_bytes());
    bytes.extend_from_slice(b"trailer\n<< /Root 99 0 R >>\n%%EOF\n");
    bytes
}

#[test]
fn strange_texts_are_read_or_left_out() {
    let desk = Desk::new();
    desk.file("one line.txt", "anchor ".repeat(2_000_000));
    desk.file("only marks.md", "\u{301}".repeat(100_000) + " anchor");
    desk.file("turned.txt", "\u{202e}rohcna\u{202c} anchor \u{0}\u{7}");
    desk.file("no spaces.txt", "a".repeat(1_000_000) + " anchor");
    desk.file("one word.txt", format!("anchor{}", "x".repeat(20_000)));
    desk.file(
        "page.html",
        "<script>alert(1)</script> anchor <img src=x onerror=alert(1)>",
    );
    desk.file("half.txt", b"\xff\xfeanchor and half a letter\xd8");
    desk.read();
    let found = desk.names("anchor");
    for name in [
        "one line.txt",
        "only marks.md",
        "no spaces.txt",
        "one word.txt",
        "page.html",
    ] {
        assert!(
            found.iter().any(|one| one == name),
            "{name} is not in {found:?}"
        );
    }
    for hit in desk.library.search("anchor", 100).unwrap().hits {
        let said: String = hit.snippet.iter().map(|part| part.text.as_str()).collect();
        assert!(said.contains("anchor"), "{:?}: {said}", hit.path);
        assert!(said.chars().count() < 400, "{:?}: {}", hit.path, said.len());
        assert!(
            !said.chars().any(|c| c.is_control() || c == '\u{202e}'),
            "{said:?}"
        );
        let seen = desk.library.see(&hit.path, &hit.place, "anchor").unwrap();
        let shown: usize = seen.unwrap().parts.iter().map(|part| part.text.len()).sum();
        assert!(shown < 200_000, "{:?} shows {shown}", hit.path);
    }
}

// ---- names and folders ----

#[test]
fn odd_names_stop_nobody() {
    let desk = Desk::new();
    let half = OsString::from_wide(&[u16::from(b'x'), 0xd800, u16::from(b'.'), 116, 120, 116]);
    let names = [
        OsString::from("notes."),
        "notes ".into(),
        "NUL".into(),
        "con.txt".into(),
        "photo\u{202e}txt.exe.txt".into(),
        "100% #1 & 'more'; DROP TABLE files.txt".into(),
        "ছবি 📷.txt".into(),
        format!("{}.txt", "long ".repeat(48)).into(),
        half.clone(),
    ];
    for name in &names {
        fs::write(as_written(desk.person.path()).join(name), "anchor").unwrap();
    }
    desk.file("good.txt", "anchor lighthouse");
    desk.read();
    let found = desk.names("anchor");
    for name in [
        "good.txt",
        "ছবি 📷.txt",
        "100% #1 & 'more'; DROP TABLE files.txt",
    ] {
        assert!(
            found.iter().any(|one| one == name),
            "{name} is not in {found:?}"
        );
    }
    // What was found can be opened under this name, and is no other file.
    for hit in desk.library.search("anchor", 100).unwrap().hits {
        assert_eq!(
            &fs::read(&hit.path).unwrap()[..6],
            b"anchor",
            "{:?}",
            hit.path
        );
    }
    for name in ["notes.", "notes ", "NUL"] {
        assert_eq!(desk.why(name), Some(Skip::OddName), "{name}");
    }
    // A folder with such a name does not hide the others either.
    let odd = as_written(desk.person.path()).join(half).with_extension("");
    fs::create_dir(&odd).unwrap();
    fs::write(odd.join("inside.txt"), "anchor").unwrap();
    desk.file("later.txt", "harbour");
    desk.catch_up();
    assert_eq!(desk.names("harbour"), ["later.txt"]);
}

#[test]
fn a_folder_that_leads_to_itself_ends() {
    let desk = Desk::new();
    desk.file("a.txt", "anchor");
    for (link, to) in [
        ("loop", desk.person.path()),
        ("windows", Path::new(r"C:\Windows")),
    ] {
        let made = Command::new("cmd")
            .args(["/d", "/c", "mklink", "/J"])
            .args([desk.path(link).as_path(), to])
            .output()
            .unwrap();
        assert!(made.status.success(), "{made:?}");
    }
    let caught = desk.read();
    assert_eq!((caught.read, caught.too_large.len()), (1, 0));
    assert_eq!(desk.names("anchor"), ["a.txt"]);
    // The links go, and what they lead to stays.
    for link in ["loop", "windows"] {
        fs::remove_dir(desk.path(link)).unwrap();
    }
}

#[test]
fn a_very_deep_folder_is_read() {
    let desk = Desk::new();
    let mut folder = as_written(desk.person.path());
    for _ in 0..60 {
        folder.push("one more folder");
    }
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("a.txt"), "anchor").unwrap();
    desk.library.add(desk.person.path()).unwrap();
    desk.catch_up();
    assert_eq!(desk.names("anchor"), ["a.txt"]);
    assert_eq!(desk.catch_up().read, 0);
}

// ---- questions ----

#[test]
fn no_question_is_an_order() {
    let desk = Desk::new();
    desk.file("a.txt", "anchor lighthouse NEAR harbour");
    desk.library.add(desk.person.path()).unwrap();
    desk.catch_up();
    let asked = [
        "'; DROP TABLE files; --",
        "\" OR 1=1",
        "anchor\" NEAR/2 \"harbour",
        "text:anchor",
        "{text} : anchor",
        "^anchor",
        "anchor*",
        "- + ( ) : ^ * { } [ ]",
        "\"\"\"",
        "NOT",
        "\0",
        "\u{202e}rohcna",
        "%_%",
        &"anchor ".repeat(5_000),
        &"x".repeat(100_000),
        &"\"a b\" ".repeat(3_000),
    ];
    for asked in asked {
        let start = Instant::now();
        let answer = desk.library.search(asked, usize::MAX);
        let short: String = asked.chars().take(40).collect();
        assert!(answer.is_ok(), "{short:?}: {answer:?}");
        assert!(
            start.elapsed() < Duration::from_secs(1),
            "{short:?} took {:?}",
            start.elapsed()
        );
    }
    let mut dice = Dice(7);
    let signs: Vec<char> = "\"'*():^-+{}[]\\/.,;%_ \t\nabপ্র\u{200d}é東\u{301}NEARORNOT"
        .chars()
        .collect();
    for _ in 0..3_000 {
        let asked: String = (0..dice.roll(24))
            .map(|_| signs[dice.roll(signs.len())])
            .collect();
        let answer = desk.library.search(&asked, 5);
        assert!(answer.is_ok(), "{asked:?}: {answer:?}");
    }
    assert_eq!(desk.names("anchor"), ["a.txt"]);
}

// ---- helpers that fail ----

#[test]
fn a_small_program_that_is_missing_or_wrong_loses_nothing() {
    let mut desk = Desk::new();
    desk.file("a.txt", "anchor");
    desk.library.add(desk.person.path()).unwrap();
    desk.catch_up();
    desk.file("b.txt", "harbour");
    let eyes = Eyes {
        languages: vec!["eng".into()],
        own_languages: None,
    };
    let good = desk.engines.clone();
    for program in [
        r"C:\nothing\here.exe",
        r"C:\Windows\System32\whoami.exe",
        env!("CARGO_BIN_EXE_fake-engine"),
    ] {
        desk.engines = good.clone().with_stand_in(Engine::Pdfium, program);
        let start = Instant::now();
        let result = desk
            .library
            .catch_up(&desk.engines, &eyes, &Cancel::default(), &mut |_| {});
        assert!(result.is_err(), "{program}: {result:?}");
        assert!(start.elapsed() < Duration::from_secs(20), "{program}");
        assert_eq!(desk.names("anchor"), ["a.txt"], "{program}");
    }
    // As soon as it is right again, everything is.
    desk.engines = good;
    desk.catch_up();
    assert_eq!(desk.names("harbour"), ["b.txt"]);
}
