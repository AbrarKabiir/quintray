//! Text, Markdown and code: every line is found, and what is no text is left alone.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::library;
use quintray_core::find::index::{Index, Known, Place};
use quintray_core::find::read::{Answer, Found, Order, Skip, read};
use quintray_core::process::Cancel;
use tempfile::TempDir;

struct Desk(TempDir);

impl Desk {
    fn new() -> Self {
        Desk(tempfile::tempdir().unwrap())
    }

    fn file(&self, name: &str, bytes: impl AsRef<[u8]>) -> PathBuf {
        let path = self.0.path().join(name);
        fs::write(&path, bytes).unwrap();
        path
    }
}

fn all(paths: &[PathBuf]) -> Vec<Answer> {
    let orders: Vec<_> = paths.iter().map(|path| Order::new(path)).collect();
    let mut answers = Vec::new();
    let before: Vec<_> = paths.iter().map(|path| fs::read(path).ok()).collect();
    read(
        &common::engines(),
        &orders,
        &Cancel::default(),
        &mut |i, answer| {
            assert_eq!(i, answers.len());
            answers.push(answer);
        },
    )
    .unwrap();
    let after: Vec<_> = paths.iter().map(|path| fs::read(path).ok()).collect();
    assert!(before == after, "a file has changed");
    answers
}

fn one(path: &Path) -> Answer {
    all(&[path.to_owned()]).remove(0)
}

fn text(path: &Path) -> Found {
    match one(path) {
        Answer::Read(found) => found,
        other => panic!("{path:?}: {other:?}"),
    }
}

/// Where the first hit for these words is.
fn place(found: &Found, asked: &str) -> Place {
    let data = tempfile::tempdir().unwrap();
    let index = Index::open(data.path()).unwrap();
    let known = Known {
        root: 1,
        path: "C:/a".into(),
        bytes: 1,
        changed: 1,
        hash: found.hash,
    };
    index.put(&known, &found.pieces).unwrap();
    let mut hits = index.search(asked, 5).unwrap().hits;
    assert_eq!(hits.len(), 1, "{asked}");
    hits.remove(0).place
}

#[test]
fn every_line_has_its_number() {
    let desk = Desk::new();
    let mut code = String::new();
    for i in 1..=500 {
        code += &format!("    int value_{i} = {i};\r\n");
        if i % 13 == 0 {
            code += "\r\n";
        }
    }
    let line = |i: u32| i + (i - 1) / 13;
    let found = text(&desk.file("lab.c", &code));
    for i in [1, 2, 13, 14, 250, 499, 500] {
        assert_eq!(
            place(&found, &format!("\"value_{i}\"")),
            Place::Line(line(i))
        );
    }
}

#[test]
fn it_is_read_in_whatever_way_it_was_written() {
    let desk = Desk::new();
    let bangla = "আমার নোট: মেমোরি ব্যবস্থাপনা\nদ্বিতীয় লাইন\n";
    let wide = |text: &str, little: bool| -> Vec<u8> {
        let order = |unit: u16| {
            if little {
                unit.to_le_bytes()
            } else {
                unit.to_be_bytes()
            }
        };
        text.encode_utf16().flat_map(order).collect()
    };
    let one_byte = |text: &str| -> Vec<u8> { text.chars().map(|c| c as u8).collect() };
    let german = "Grüße aus Köln.\nDie Übung ist für Anfänger, die zu Hause üben möchten.\n";
    let mut damaged = bangla.repeat(20).into_bytes();
    damaged.insert(damaged.len() / 2 / 3 * 3, 0xff);
    for (name, bytes, asked) in [
        ("plain.txt", bangla.into(), "মেমোরি"),
        (
            "mark.txt",
            [b"\xef\xbb\xbf".to_vec(), bangla.into()].concat(),
            "আমার",
        ),
        (
            "notepad.txt",
            [vec![0xff, 0xfe], wide(bangla, true)].concat(),
            "মেমোরি",
        ),
        (
            "mac.txt",
            [vec![0xfe, 0xff], wide(bangla, false)].concat(),
            "মেমোরি",
        ),
        (
            "no mark.txt",
            wide("Only plain words in here\n", true),
            "plain",
        ),
        ("old.txt", one_byte(german), "übung"),
        ("one bad byte.txt", damaged, "মেমোরি"),
        ("no ending", b"all: main.c\n\tgcc main.c\n".to_vec(), "gcc"),
    ] {
        let found = text(&desk.file(name, bytes));
        let data = tempfile::tempdir().unwrap();
        let index = Index::open(data.path()).unwrap();
        let known = Known {
            root: 1,
            path: "C:/a".into(),
            bytes: 1,
            changed: 1,
            hash: found.hash,
        };
        index.put(&known, &found.pieces).unwrap();
        assert_eq!(
            index.search(asked, 5).unwrap().hits.len(),
            1,
            "{name}: {:?}",
            found.pieces
        );
    }
}

#[test]
fn very_long_lines_are_cut_and_nothing_gets_lost() {
    let desk = Desk::new();
    let long: String = (0..60_000).map(|i| format!("w{i} ")).collect();
    let solid = "ক".repeat(200_000);
    let found = text(&desk.file(
        "app.min.js",
        format!("first\n{long}\nthird\n{solid}\nfifth"),
    ));
    assert!(found.pieces.iter().all(|piece| piece.text.len() <= 8_000));
    for (asked, line) in [
        ("first", 1),
        ("w0", 2),
        ("w59999", 2),
        ("third", 3),
        ("fifth", 5),
    ] {
        assert_eq!(
            place(&found, &format!("\"{asked}\"")),
            Place::Line(line),
            "{asked}"
        );
    }
}

#[test]
fn what_is_no_text_is_left_alone() {
    let desk = Desk::new();
    let noise: Vec<u8> = {
        let mut dice = library::Dice::new(7);
        (0..50_000).map(|_| dice.roll(256) as u8).collect()
    };
    let paths = [
        desk.file("empty.txt", b""),
        desk.file("only gaps.txt", b" \n\t\n"),
        desk.file("program.exe", b"MZ\x90\0\x03\0\0\0".repeat(100)),
        desk.file("noise.txt", noise),
        common::fixture("photo.jpg"),
        common::fixture("clip.mp4"),
        common::fixture("marks.xlsx"),
        desk.file("big.log", b"0123456 89\n".repeat(2_000_000)),
        desk.0.path().join("gone.txt"),
        desk.file("last.txt", b"still here"),
    ];
    let answers = all(&paths);
    let wanted = [
        Skip::NoWords,
        Skip::NoWords,
        Skip::OtherKind,
        Skip::OtherKind,
        Skip::OtherKind,
        Skip::OtherKind,
        Skip::OtherKind,
        Skip::TooLarge,
    ];
    for ((path, answer), wanted) in paths.iter().zip(&answers).zip(wanted) {
        assert_eq!(*answer, Answer::Skipped(wanted), "{path:?}");
    }
    assert!(
        matches!(&answers[8], Answer::Skipped(Skip::Unreadable(_))),
        "{:?}",
        answers[8]
    );
    assert!(matches!(&answers[9], Answer::Read(_)));
}

#[test]
fn a_file_that_has_not_changed_is_not_read_again() {
    let desk = Desk::new();
    let path = desk.file("notes.md", "# Paging\n");
    let known = text(&path).hash;
    // From another program that makes the same number.
    let said = std::process::Command::new("certutil")
        .args(["-hashfile", path.to_str().unwrap(), "SHA256"])
        .output()
        .unwrap();
    let hex: String = known.iter().map(|byte| format!("{byte:02x}")).collect();
    assert!(String::from_utf8_lossy(&said.stdout).contains(&hex));

    let mut order = Order::new(&path);
    order.known = Some(known);
    let ask = |order: &Order| {
        let mut said = None;
        let orders = std::slice::from_ref(order);
        read(
            &common::engines(),
            orders,
            &Cancel::default(),
            &mut |_, a| said = Some(a),
        )
        .unwrap();
        said.unwrap()
    };
    assert_eq!(ask(&order), Answer::Same);
    fs::write(&path, "# Paging!\n").unwrap();
    assert!(matches!(ask(&order), Answer::Read(_)));
}

#[test]
fn a_whole_folder_of_notes_and_code() {
    let folder = tempfile::tempdir().unwrap();
    let files = library::fill(folder.path(), 55);
    let paths: Vec<_> = files.iter().map(|file| file.path.clone()).collect();
    for (file, answer) in files.iter().zip(all(&paths)) {
        let Answer::Read(found) = answer else {
            panic!("{:?}: {answer:?}", file.path);
        };
        let (word, wanted) = file.word.as_ref().unwrap();
        assert_eq!(place(&found, word), *wanted, "{:?}", file.path);
    }
}

#[test]
fn it_can_be_stopped() {
    let folder = tempfile::tempdir().unwrap();
    let files = library::fill(folder.path(), 50);
    let orders: Vec<_> = files.iter().map(|file| Order::new(&file.path)).collect();
    let cancel = Cancel::default();
    let mut count = 0;
    let said = read(&common::engines(), &orders, &cancel, &mut |_, _| {
        count += 1;
        cancel.cancel();
    });
    assert!(
        matches!(said, Err(quintray_core::convert::Problem::Cancelled)),
        "{said:?}"
    );
    assert!(count < 50);
}
