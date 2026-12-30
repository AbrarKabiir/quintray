//! Word, Excel and PowerPoint files as PDFs. These tests need Microsoft Office on this PC, and
//! LibreOffice in `D:\dev\tools\libreoffice`.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::{Workplace, engines, fixture};
use quintray_core::convert::{Done, Problem, Stage};
use quintray_core::engines::Engines;
use quintray_core::office::to_pdf::OfficePdf;
use quintray_core::office::{App, Office};
use quintray_core::pdf::{self, Depth};
use quintray_core::process::Cancel;

const FILES: [&str; 3] = ["letter.docx", "marks.xlsx", "slides.pptx"];

fn libre() -> Office {
    let program = engines()
        .folder()
        .join("../libreoffice/program/soffice.bin");
    assert!(
        program.is_file(),
        "LibreOffice is missing, see scripts/get-engines.ps1"
    );
    Office {
        libre: Some(program),
        ..Office::default()
    }
}

fn with(office: Office) -> Workplace {
    Workplace::with(engines().with_office(office))
}

fn task(work: &Workplace, input: &Path) -> OfficePdf {
    OfficePdf {
        input: input.to_owned(),
        microsoft: true,
        folder: work.folder().to_owned(),
    }
}

fn make(work: &Workplace, input: &Path) -> Result<Done, Problem> {
    work.run(&task(work, input))
}

fn text(engines: &Engines, path: &Path) -> (u32, String) {
    let cancel = Cancel::default();
    let pdf = pdf::look(engines, path, Depth::Whole, &cancel, &mut |_| {}).unwrap();
    (
        pdf.count,
        pdf.pages.iter().map(|page| page.text.as_str()).collect(),
    )
}

fn every_kind(office: &Office) -> Vec<Done> {
    let each = |(file, pages): (&str, u32)| {
        let work = with(office.clone());
        let done = make(&work, &fixture(file)).unwrap();
        let name = Path::new(file).with_extension("pdf");
        assert_eq!(done.path, work.folder().join(name));
        let (count, text) = text(&work.engines, &done.path);
        assert_eq!(count, pages, "{file}: {}", done.proof);
        assert!(text.chars().count() > 20, "{file}: {text}");
        done
    };
    FILES.into_iter().zip([2, 1, 2]).map(each).collect()
}

#[test]
fn microsoft_office_makes_them() {
    let done = every_kind(&Office::find());
    assert!(
        done[0].proof.starts_with("2 pages, as many as in Office. "),
        "{}",
        done[0].proof
    );
    assert!(
        done[2].proof.starts_with("2 pages, as many as slides. "),
        "{}",
        done[2].proof
    );
    // The letter has a line in Bangla.
    assert!(done[0].notes[0].contains("Bangla"), "{:?}", done[0].notes);
    assert!(done[1].notes.is_empty() && done[2].notes.is_empty());
}

#[test]
fn libre_office_makes_them_too_and_says_so() {
    for done in every_kind(&libre()) {
        assert!(
            done.notes
                .last()
                .unwrap()
                .starts_with("LibreOffice made this.")
        );
        assert!(done.proof.contains(" found in it."), "{}", done.proof);
    }
}

#[test]
fn without_office_or_a_yes_it_says_what_is_missing() {
    let work = with(Office::default());
    let letter = fixture("letter.docx");
    let problem = make(&work, &letter).unwrap_err();
    assert_eq!(
        problem.to_string(),
        "This needs Microsoft Word or LibreOffice, and neither is on this PC."
    );
    let work = with(Office {
        libre: None,
        ..Office::find()
    });
    let mut task = task(&work, &letter);
    task.microsoft = false;
    let problem = work.run(&task).unwrap_err();
    assert!(
        matches!(problem, Problem::AskFirst(App::Word)),
        "{problem:?}"
    );
    assert_eq!(work.files(), Vec::<PathBuf>::new());
}

#[test]
fn what_cannot_be_opened_is_explained() {
    let work = with(Office::find());
    let letter = fs::read(fixture("letter.docx")).unwrap();
    let old = [0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1];
    let mut locked = old.to_vec();
    locked.extend([0; 600]);
    locked.extend("EncryptedPackage".encode_utf16().flat_map(u16::to_le_bytes));
    for (name, bytes, hoped) in [
        (
            "old.doc",
            [&old[..], &[0; 600]].concat(),
            "This file is in the format",
        ),
        ("locked.docx", locked, "This file has a password."),
        (
            "cut.docx",
            letter[..letter.len() / 2].to_vec(),
            "Quintray does not know",
        ),
        ("empty.docx", Vec::new(), "This file is empty."),
        (
            "text.docx",
            b"just words".to_vec(),
            "Quintray does not know",
        ),
    ] {
        let problem = make(&work, &work.input(name, &bytes))
            .unwrap_err()
            .to_string();
        assert!(problem.starts_with(hoped), "{name}: {problem}");
    }
    assert!(make(&work, &fixture("notes.pdf")).is_err());
    assert_eq!(work.files(), Vec::<PathBuf>::new());
}

#[test]
fn a_cancel_leaves_nothing() {
    for office in [Office::find(), libre()] {
        let work = with(office);
        let cancel = Cancel::default();
        let task = task(&work, &fixture("letter.docx"));
        let result = work.run_until(&task, &cancel, &mut |stage| {
            if matches!(stage, Stage::Converting(_)) {
                cancel.cancel();
            }
        });
        assert!(matches!(result, Err(Problem::Cancelled)), "{result:?}");
        assert_eq!(work.files(), Vec::<PathBuf>::new());
    }
}
