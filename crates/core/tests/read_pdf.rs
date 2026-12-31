//! PDFs: every word has its page, and a scan is noticed.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::library::{self, pdf_of};
use common::{fixture, read_all};
use quintray_core::find::ask::Question;
use quintray_core::find::index::Place;
use quintray_core::find::read::{Answer, Found, Skip};

fn found(path: &Path) -> Found {
    match read_all(&[path.to_owned()]).remove(0) {
        Answer::Read(found) => found,
        other => panic!("{path:?}: {other:?}"),
    }
}

/// The pages on which all of these words stand.
fn pages(found: &Found, asked: &str) -> Vec<u32> {
    let question = Question::read(&format!("\"{asked}\""));
    let with = found
        .pieces
        .iter()
        .filter(|p| !question.marks(&p.text).is_empty());
    with.map(|piece| match piece.place {
        Place::Page(page) => page,
        ref other => panic!("{other:?}"),
    })
    .collect()
}

#[test]
fn words_have_their_page() {
    let lines = |text: &str| vec![text.to_owned()];
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("lecture.pdf");
    let of = [
        lines("first round robin"),
        vec![],
        lines("deadlock"),
        lines("round trip"),
    ];
    fs::write(&path, pdf_of(&of)).unwrap();
    let found = found(&path);
    assert_eq!(pages(&found, "round"), [1, 4]);
    assert_eq!(pages(&found, "round robin"), [1]);
    assert_eq!(pages(&found, "deadlock"), [3]);
    assert_eq!(found.scans, [] as [u32; 0]);
}

#[test]
fn real_pdfs_are_read_in_both_languages_and_on_their_side() {
    let bangla = found(&fixture("bangla.pdf"));
    let all: String = bangla
        .pieces
        .iter()
        .map(|piece| piece.text.as_str())
        .collect();
    for asked in [
        "আমার খাতা",
        "প্রতিদিন সকালে বই",
        "আকাশ খুব পরিষ্কার",
        "বাংলাদেশ একটি সুন্দর দেশ",
    ] {
        assert_eq!(pages(&bangla, asked), [1], "{asked}: {all}");
    }
    let turned = found(&fixture("turned.pdf"));
    let places: Vec<_> = turned
        .pieces
        .iter()
        .map(|piece| piece.place.clone())
        .collect();
    assert_eq!(places, [1, 2, 3].map(Place::Page));
    // Its owner does not allow copies. Finding a word is none.
    assert!(!found(&fixture("guarded.pdf")).pieces.is_empty());
    assert_eq!(found(&fixture("repairable.pdf")).pieces.len(), 3);
}

#[test]
fn a_word_that_was_split_at_the_end_of_a_line_is_whole_again() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("split.pdf");
    let lines = ["about sche-", "duling and next-", "Fit and a-", "b"].map(str::to_owned);
    fs::write(&path, pdf_of(&[lines.to_vec()])).unwrap();
    let found = found(&path);
    assert_eq!(pages(&found, "scheduling"), [1]);
    assert_eq!(pages(&found, "next fit"), [1]);
}

#[test]
fn photos_of_pages_are_noticed() {
    let scan = found(&fixture("scan.pdf"));
    assert_eq!(scan.scans, [1, 2]);
    assert_eq!(scan.pieces, []);
}

#[test]
fn what_cannot_be_opened_says_why() {
    let folder = tempfile::tempdir().unwrap();
    let file = |name: &str, bytes: &[u8]| -> PathBuf {
        let path = folder.path().join(name);
        fs::write(&path, bytes).unwrap();
        path
    };
    let whole = fs::read(fixture("notes.pdf")).unwrap();
    let answers = read_all(&[
        fixture("locked.pdf"),
        file("half.pdf", &whole[..whole.len() / 3]),
        file("nothing.pdf", b"%PDF-1.7\nnothing"),
        file("empty page.pdf", &pdf_of(&[vec![]])),
        fixture("notes.pdf"),
    ]);
    assert_eq!(answers[0], Answer::Skipped(Skip::Password));
    for answer in &answers[1..3] {
        assert!(
            matches!(answer, Answer::Skipped(Skip::Damaged(_))),
            "{answer:?}"
        );
    }
    assert_eq!(answers[3], Answer::Skipped(Skip::NoWords));
    assert!(matches!(&answers[4], Answer::Read(found) if found.pieces.len() == 3));
}

#[test]
fn a_whole_folder_of_slides() {
    let folder = tempfile::tempdir().unwrap();
    let files: Vec<_> = library::fill(folder.path(), 75).split_off(55);
    let paths: Vec<_> = files.iter().map(|file| file.path.clone()).collect();
    for (file, answer) in files.iter().zip(read_all(&paths)) {
        let Answer::Read(found) = answer else {
            panic!("{:?}: {answer:?}", file.path);
        };
        let Some((word, Place::Page(page))) = &file.word else {
            panic!("{file:?}");
        };
        assert_eq!(pages(&found, word), [*page], "{:?}", file.path);
    }
}
