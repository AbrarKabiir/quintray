//! PDFs as Word documents. These tests need Microsoft Word.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::path::{Path, PathBuf};

use common::{Workplace, engines, fixture};
use quintray_core::convert::{Done, NextStep, Problem};
use quintray_core::office::file::read;
use quintray_core::office::to_word::ToWord;
use quintray_core::office::{App, Office};

fn task(work: &Workplace, input: &Path) -> ToWord {
    ToWord {
        input: input.to_owned(),
        microsoft: true,
        folder: work.folder().to_owned(),
    }
}

fn to_word(work: &Workplace, input: &Path) -> Result<Done, Problem> {
    work.run(&task(work, input))
}

#[test]
fn a_pdf_becomes_a_document_with_an_honest_report() {
    let work = Workplace::new();
    let done = to_word(&work, &fixture("notes.pdf")).unwrap();
    assert_eq!(done.path, work.folder().join("notes.docx"));
    let report = done.report.as_ref().unwrap();
    assert_eq!(report.pages.0, 3);
    assert!(report.share() > 0.95, "{report:?}");
    assert_eq!(report.pictures, (1, 1));
    let made = read(&done.path, App::Word).unwrap();
    assert!(
        made.text.contains("Memory is cut into pages of equal size"),
        "{}",
        made.text
    );
    assert_eq!(report.tables, made.tables);
    let all = format!("{} {}", done.proof, done.notes.join(" ")).to_lowercase();
    assert!(
        all.contains("3 pages in the pdf") && all.contains("read it once"),
        "{all}"
    );
    for boast in ["perfect", "identical", "exact"] {
        assert!(!all.contains(boast), "{all}");
    }
}

#[test]
fn damage_to_bangla_is_noticed() {
    let work = Workplace::new();
    let done = to_word(&work, &fixture("bangla.pdf")).unwrap();
    let report = done.report.unwrap();
    let (all, kept) = report.words;
    assert!(kept < all && report.look_at.len() == 1, "{report:?}");
    let advice = "Reading the PDF like a scan can be better.";
    assert!(
        done.notes.iter().any(|note| note.ends_with(advice)),
        "{:?}",
        done.notes
    );
}

#[test]
fn a_scan_is_sent_to_the_reader() {
    let work = Workplace::new();
    let problem = to_word(&work, &fixture("scan.pdf")).unwrap_err();
    assert_eq!(
        problem.to_string(),
        "This PDF is a scan: its pages are photos. Read the scan first, then there are words."
    );
    assert_eq!(problem.next(), NextStep::ReadScan);
    assert_eq!(work.files(), Vec::<PathBuf>::new());
}

#[test]
fn what_is_in_the_way_is_said() {
    let work = Workplace::new();
    for file in ["locked.pdf", "guarded.pdf", "letter.docx", "photo.jpg"] {
        assert!(to_word(&work, &fixture(file)).is_err(), "{file}");
    }
    let notes = fixture("notes.pdf");
    let mut asked = task(&work, &notes);
    asked.microsoft = false;
    let problem = work.run(&asked).unwrap_err();
    assert!(
        matches!(problem, Problem::AskFirst(App::Word)),
        "{problem:?}"
    );
    assert_eq!(work.files(), Vec::<PathBuf>::new());

    let none = Workplace::with(engines().with_office(Office::default()));
    let problem = to_word(&none, &notes).unwrap_err();
    assert_eq!(
        problem.to_string(),
        "This needs Microsoft Word, and it is not on this PC."
    );
}
