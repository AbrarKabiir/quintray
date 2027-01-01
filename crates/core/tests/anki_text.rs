//! Cards go to Anki and come from there.
#![allow(clippy::unwrap_used, reason = "test code")]

mod common;

use std::fs;
use std::path::Path;
use std::process::Command;

use chrono::{DateTime, FixedOffset};
use common::engines;
use proptest::prelude::*;
use quintray_core::study::anki::{self, Imported};
use quintray_core::study::cards::{Study, Typed, Words};

fn now() -> DateTime<FixedOffset> {
    "2027-01-11T18:00:00+01:00".parse().unwrap()
}

fn card(front: &str, back: &str, working: &str, tags: &[&str], typed: Option<Typed>) -> Words {
    Words {
        front: front.into(),
        back: back.into(),
        working: working.into(),
        tags: tags.iter().map(|tag| (*tag).into()).collect(),
        typed,
    }
}

/// Everything that could be mistaken for a part of the file itself.
fn difficult() -> Vec<Words> {
    vec![
        card("What is a deadlock?", "A circle of waiting", "", &[], None),
        card(
            "ডেডলক কী?",
            "অপেক্ষার একটি চক্র\nদুই লাইন",
            "",
            &["ওএস", "exam::week-5"],
            None,
        ),
        card(
            "#include does what?",
            "Copies a file\there",
            "",
            &["c"],
            None,
        ),
        card("\"To be\", or not?", "\"", "", &[], None),
        card("a\tb\nc\n\nd", "<b>not bold</b> &amp; &lt;", "", &[], None),
        card("#separator:comma", "; , | :", "", &[], None),
        card(
            "−18 in 8 bits?",
            "11101110",
            "18 is 00010010.\n\nFlip, then add 1.",
            &["ca"],
            Some(Typed::Digits),
        ),
        card("How many hosts?", "62", "", &[], Some(Typed::Number)),
        card(
            "Say it in\ntwo lines",
            "one\ntwo",
            "because\nof this",
            &[],
            None,
        ),
        card("C:\\notes\\new", "\\t is not a tab", "", &[], None),
        card(":-) 🎓", "x", "", &[], None),
    ]
}

fn with(cards: &[Words]) -> (tempfile::TempDir, Study) {
    let data = tempfile::tempdir().unwrap();
    let study = Study::open(data.path(), now()).unwrap();
    for card in cards {
        study.add(card, None, now()).unwrap();
    }
    (data, study)
}

fn all(study: &Study) -> Vec<Words> {
    let mut all = study.list("", 0, 1000).unwrap().cards;
    all.reverse();
    all.into_iter().map(|card| card.words).collect()
}

fn import(study: &Study, text: &str) -> Imported {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("cards.txt");
    fs::write(&path, text).unwrap();
    let imported = study.import(&path, now()).unwrap();
    assert_eq!(fs::read(&path).unwrap(), text.as_bytes());
    imported
}

#[test]
fn out_and_in_again_gives_the_same_cards() {
    let (_data, study) = with(&difficult());
    let folder = tempfile::tempdir().unwrap();
    let file = study.export(folder.path()).unwrap();
    assert_eq!(file.file_name().unwrap(), "Quintray cards.txt");
    let (_other, other) = with(&[]);
    let imported = other.import(&file, now()).unwrap();
    assert_eq!(imported.added as usize, difficult().len());
    assert_eq!(all(&other), difficult());
    // Once more changes nothing, and the second file does not replace the first.
    let imported = other.import(&file, now()).unwrap();
    assert_eq!(
        (imported.added, imported.already as usize),
        (0, difficult().len())
    );
    let second = study.export(folder.path()).unwrap();
    assert_eq!(second.file_name().unwrap(), "Quintray cards (2).txt");
    assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 2);
}

proptest! {
    #[test]
    fn any_card_survives_the_way(
        front in "[a-z\"'#\t\n ,;:|<>&ক-হ\\\\]{1,30}",
        back in "[a-z\"'#\t\n ,;:|<>&ক-হ\\\\]{1,30}",
        working in "[a-z\"\t\n ]{0,20}",
        kind in 0..4,
    ) {
        let typed = [None, Some(Typed::Text), Some(Typed::Number), Some(Typed::Digits)][kind as usize];
        let words = card(&front, &back, &working, &["a"], typed);
        let (_data, study) = with(&[]);
        // Two spaces are no card.
        if study.add(&words, None, now()).is_ok() {
            let kept = all(&study);
            let back = anki::read(&anki::write(&kept)).unwrap();
            prop_assert_eq!(back.cards, kept);
        }
    }
}

#[derive(serde::Deserialize)]
struct Said {
    notes: Vec<Note>,
    new: usize,
    found: usize,
}

#[derive(serde::Deserialize)]
struct Note {
    fields: Vec<String>,
    tags: Vec<String>,
}

fn ask_anki(cards: &Path, out: &Path, as_html: bool) -> Said {
    let python = engines()
        .folder()
        .join("../anki-check/env/Scripts/python.exe");
    assert!(
        python.is_file(),
        "Anki's library is missing. Run scripts/get-anki.ps1"
    );
    let said = Command::new(python)
        .args(["-I", "-X", "utf8"])
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/common/anki.py"))
        .args([cards, out])
        .arg(as_html.to_string())
        .output()
        .unwrap();
    let log = String::from_utf8_lossy(&said.stderr);
    assert!(said.status.success(), "{log}");
    serde_json::from_slice(&said.stdout).unwrap()
}

/// Anki keeps its fields as HTML.
fn plain(field: &str) -> String {
    field
        .replace("<br>", "\n")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#x27;", "'")
        .replace("&amp;", "&")
}

#[test]
fn anki_itself_reads_the_file_and_gives_the_cards_back() {
    let (_data, study) = with(&difficult());
    let folder = tempfile::tempdir().unwrap();
    let file = study.export(folder.path()).unwrap();
    for as_html in [false, true] {
        let out = folder.path().join(format!("from-anki-{as_html}.txt"));
        let said = ask_anki(&file, &out, as_html);
        assert_eq!(
            (said.new, said.found),
            (difficult().len(), difficult().len())
        );
        for (note, card) in said.notes.iter().zip(difficult()) {
            assert_eq!(note.fields.len(), 2);
            assert_eq!(plain(&note.fields[0]), card.front);
            let back = plain(&note.fields[1]);
            assert!(
                back.starts_with(&card.back) && back.ends_with(&card.working),
                "{back}"
            );
            let mut tags = card.tags.clone();
            tags.sort();
            assert_eq!(note.tags, tags);
        }

        // And what Anki writes comes home again.
        let (_other, other) = with(&[]);
        let imported = other.import(&out, now()).unwrap();
        assert_eq!(
            imported.added as usize,
            difficult().len(),
            "{as_html}: {imported:?}"
        );
        if as_html {
            // Without HTML, Anki turns a line break into a space.
            for (words, card) in all(&other).iter().zip(difficult()) {
                assert_eq!(words.front, card.front);
                assert!(words.back.starts_with(&card.back), "{words:?}");
            }
        }
    }
}

#[test]
fn files_of_other_programs_are_understood() {
    let (_data, study) = with(&[]);
    for (text, hoped) in [
        // Quizlet and spreadsheets: no lines at the top at all.
        (
            "port\ta number\nsocket\tan end\n",
            vec![("port", "a number", ""), ("socket", "an end", "")],
        ),
        (
            "\u{feff}one;\"two; three\"\r\n\r\nfour;five",
            vec![("one", "two; three", ""), ("four", "five", "")],
        ),
        (
            "a,b\nc,\"d \"\"e\"\"\"",
            vec![("a", "b", ""), ("c", "d \"e\"", "")],
        ),
        // Anki, with more columns than we know.
        (
            "#separator:Comma\n#html:true\n#guid column:1\n#notetype column:2\n#deck column:3\n#tags column:7\nx1,Basic,OS,<div>What&nbsp;is <b>it</b>?</div>,a<br>b &amp; c,more,t1 t2\n",
            vec![("What is it?", "a\nb & c", "more")],
        ),
        (
            "#separator:pipe\n#columns:Front|Back\nq|a\n#a comment\n",
            vec![("q", "a", "")],
        ),
    ] {
        let read = anki::read(text).unwrap();
        let read: Vec<_> = read
            .cards
            .iter()
            .map(|card| {
                (
                    card.front.as_str(),
                    card.back.as_str(),
                    card.working.as_str(),
                )
            })
            .collect();
        assert_eq!(read, hoped, "{text:?}");
    }
    let imported = import(
        &study,
        "#html:true\n#tags:all these\nq<img src=\"a.png\">\ta [sound:b.mp3]\n<img src=x>\tpicture\nonly a question\n",
    );
    assert_eq!(
        (imported.added, imported.not_cards, imported.with_media),
        (1, 2, 2)
    );
    assert_eq!(all(&study)[0].tags, ["all", "these"]);
}

#[test]
fn a_file_without_cards_says_so() {
    let (_data, study) = with(&[]);
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("a.txt");
    for bytes in [
        &b""[..],
        b"just a line\nand another\n",
        b"PK\x03\x04\0\0\0\0\x08\0binary",
        b"#separator:tab\n",
    ] {
        fs::write(&path, bytes).unwrap();
        let error = study.import(&path, now()).unwrap_err().to_string();
        assert!(error.contains("no cards"), "{error}");
    }
    let error = study
        .import(&folder.path().join("none.txt"), now())
        .unwrap_err();
    assert!(error.to_string().contains("could not be read"), "{error}");
    assert!(
        study
            .export(folder.path())
            .unwrap_err()
            .to_string()
            .contains("no cards")
    );
    assert!(all(&study).is_empty());
}
