//! What Quintray sees in a PDF, and which new PDFs it does not believe.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use common::{Workplace, engines, fixture, qpdf};
use quintray_core::convert::{NextStep, Problem};
use quintray_core::engines::Engine;
use quintray_core::pdf::{self, Depth, Page, Pdf};
use quintray_core::process::Cancel;

fn look(path: &Path) -> Result<Pdf, Problem> {
    let before = fs::read(path).ok();
    let seen = pdf::look(
        &engines(),
        path,
        Depth::Whole,
        &Cancel::default(),
        &mut |_| {},
    );
    assert!(fs::read(path).ok() == before, "{path:?} was changed");
    seen
}

fn pages(name: &str) -> Vec<Page> {
    look(&fixture(name)).unwrap().pages
}

/// The fixture after qpdf has done this to it.
fn changed(work: &Workplace, name: &str, args: &[&str]) -> PathBuf {
    let new = work.folder().join("new.pdf");
    let _ = fs::remove_file(&new);
    qpdf(
        &[
            &[fixture(name).to_str().unwrap()],
            args,
            &[new.to_str().unwrap()],
        ]
        .concat(),
    );
    new
}

fn check(new: &Path, hoped: &[Page]) -> Result<Pdf, Problem> {
    pdf::check(&engines(), new, hoped, &Cancel::default())
}

/// Why the check said no.
fn fault(new: &Path, hoped: &[Page]) -> String {
    match check(new, hoped) {
        Err(Problem::CheckFailed(why)) => why,
        other => panic!("{other:?}"),
    }
}

#[test]
fn it_sees_what_is_on_a_page() {
    let notes = look(&fixture("notes.pdf")).unwrap();
    assert_eq!((notes.count, notes.pages.len()), (3, 3));
    assert!(!notes.signed && notes.may_change && notes.may_copy && !notes.is_scan());
    let text = &notes.pages[0].text;
    assert!(text.starts_with("Operating systems, week three"), "{text}");
    let pictures: Vec<_> = notes.pages.iter().map(|page| page.pictures).collect();
    assert_eq!(pictures, [0, 0, 1]);
    for page in &notes.pages {
        // A4 in points.
        assert!((page.width - 595.0).abs() < 1.0 && (page.height - 842.0).abs() < 1.0);
    }
    let bangla = pages("bangla.pdf")[0].letters();
    assert!(bangla.contains("সুন"), "{bangla}");
}

#[test]
fn a_page_on_its_side_still_has_its_words() {
    let pages = pages("turned.pdf");
    let turns: Vec<_> = pages.iter().map(|page| page.turn).collect();
    assert_eq!(turns, [0, 90, 0]);
    // As a person sees them: upright, on its side, and wide.
    let wide: Vec<_> = pages.iter().map(|page| page.width > page.height).collect();
    assert_eq!(wide, [false, true, true]);
    assert!(pages[1].text.starts_with("Page Two"), "{:?}", pages[1].text);
}

#[test]
fn it_tells_a_scan_from_a_document() {
    for (file, is_scan) in [
        ("scan.pdf", true),
        ("notes.pdf", false),
        ("bangla.pdf", false),
        ("signed.pdf", false),
    ] {
        assert_eq!(look(&fixture(file)).unwrap().is_scan(), is_scan, "{file}");
    }
}

#[test]
fn it_knows_what_the_owner_has_locked() {
    let problem = look(&fixture("locked.pdf")).unwrap_err();
    assert!(matches!(problem, Problem::Password), "{problem:?}");
    assert_eq!(problem.next(), NextStep::None);
    let guarded = look(&fixture("guarded.pdf")).unwrap();
    assert!(!guarded.may_change && !guarded.may_copy);
    assert!(look(&fixture("signed.pdf")).unwrap().signed);
}

#[test]
fn a_glance_is_quick_and_a_long_file_is_only_begun() {
    let work = Workplace::new();
    let same = fixture("notes.pdf");
    let same = same.to_str().unwrap();
    let mut many = vec!["--pages"];
    many.extend([same; 40]);
    many.push("--");
    let long = changed(&work, "notes.pdf", &many);
    let start = Instant::now();
    let seen = pdf::look(
        &engines(),
        &long,
        Depth::Glance,
        &Cancel::default(),
        &mut |_| {},
    );
    let seen = seen.unwrap();
    assert!(
        start.elapsed() < Duration::from_millis(1500),
        "{:?}",
        start.elapsed()
    );
    assert_eq!((seen.count, seen.pages.len()), (120, 8));
    assert!(seen.pages.iter().all(|page| page.sketch.is_empty()));
}

#[test]
fn bad_files_get_a_clear_answer() {
    let work = Workplace::new();
    let whole = fs::read(fixture("notes.pdf")).unwrap();
    // Cut, the list at the end is gone. PDFium can often build a new one, so either answer is fine,
    // but never a crash and never fewer pages without a word.
    for part in [30, 60, 90] {
        let cut = work.input("cut.pdf", &whole[..whole.len() * part / 100]);
        match look(&cut) {
            Ok(pdf) => assert_eq!(pdf.count as usize, pdf.pages.len(), "{part}%"),
            Err(problem) => {
                assert!(
                    matches!(problem, Problem::Damaged(_)),
                    "{part}%: {problem:?}"
                );
                assert_eq!(problem.next(), NextStep::OtherCopy);
            }
        }
    }
    let photo = fs::read(fixture("photo.jpg")).unwrap();
    for (name, bytes, hoped) in [
        ("empty.pdf", &b""[..], "This file is empty."),
        (
            "words.pdf",
            b"just words",
            "Quintray does not know this kind of file.",
        ),
        (
            "photo.pdf",
            &photo,
            "Quintray does not know this kind of file.",
        ),
        (
            "start.pdf",
            b"%PDF-1.7\nand nothing more",
            "This file is damaged or cut off.",
        ),
    ] {
        let problem = look(&work.input(name, bytes)).unwrap_err();
        assert_eq!(problem.to_string(), hoped, "{name}");
    }
    let problem = look(work.folder()).unwrap_err();
    assert!(matches!(problem, Problem::Folder), "{problem:?}");
    let problem = look(&work.folder().join("gone.pdf")).unwrap_err();
    assert!(matches!(problem, Problem::Input(_)), "{problem:?}");
    // The content decides, not the name.
    let misnamed = work.input("notes.jpg", &whole);
    assert_eq!(look(&misnamed).unwrap().count, 3);
    assert_eq!(look(&fixture("repairable.pdf")).unwrap().count, 3);
}

#[test]
fn a_right_copy_passes_the_check() {
    let work = Workplace::new();
    let notes = pages("notes.pdf");
    check(&changed(&work, "notes.pdf", &[]), &notes).unwrap();
    // Other order, turned, and packed in another way.
    let new = changed(
        &work,
        "notes.pdf",
        &[
            "--pages",
            ".",
            "3,1",
            "--",
            "--rotate=+90:1",
            "--rotate=+180:2",
            "--object-streams=generate",
        ],
    );
    check(&new, &[notes[2].turned(90), notes[0].turned(180)]).unwrap();
    // The other way round, a page that was turned already.
    let turned = pages("turned.pdf");
    let new = changed(&work, "turned.pdf", &["--rotate=+270:2"]);
    check(
        &new,
        &[turned[0].clone(), turned[1].turned(270), turned[2].clone()],
    )
    .unwrap();
}

#[test]
fn a_wrong_copy_does_not_pass() {
    let work = Workplace::new();
    let notes = pages("notes.pdf");
    let new = changed(&work, "notes.pdf", &["--pages", ".", "1-2", "--"]);
    assert_eq!(fault(&new, &notes), "2 pages and not 3");
    let new = changed(&work, "notes.pdf", &["--pages", ".", "1,3,2", "--"]);
    assert_eq!(fault(&new, &notes), "page 2 has other words");
    let new = changed(&work, "notes.pdf", &["--rotate=+90:3"]);
    assert!(fault(&new, &notes).starts_with("page 3 is 842 x 595"));
    let new = changed(&work, "notes.pdf", &["--rotate=+180:3"]);
    assert!(fault(&new, &notes).starts_with("page 3 looks different"));
    // The words are all there, but the picture is gone.
    let mut hidden = fs::read(changed(&work, "notes.pdf", &["--qdf"])).unwrap();
    let image = b"/Subtype /Image";
    let at = hidden
        .windows(image.len())
        .position(|part| part == image)
        .unwrap();
    hidden[at..at + image.len()].copy_from_slice(b"/Subtype /Imago");
    let new = work.input("hidden.pdf", &hidden);
    assert!(fault(&new, &notes).starts_with("page 3 looks different"));
}

#[test]
fn an_empty_or_cut_result_does_not_pass() {
    let work = Workplace::new();
    let notes = pages("notes.pdf");
    let whole = fs::read(fixture("notes.pdf")).unwrap();
    for bytes in [
        &b""[..],
        &whole[..200],
        &whole[whole.len() / 2..],
        &[b'x'; 5000],
    ] {
        fault(&work.input("new.pdf", bytes), &notes);
    }
    // PDFium repairs this one, and a repaired file is not what was asked for only if a page is lost.
    let cut = work.input("new.pdf", &whole[..whole.len() - 100]);
    if let Ok(pdf) = check(&cut, &notes) {
        assert_eq!(pdf.pages.len(), 3);
    }
}

#[test]
fn without_pdfium_it_says_what_is_missing() {
    let nowhere = engines_without_pdfium();
    let seen = pdf::look(
        &nowhere,
        &fixture("notes.pdf"),
        Depth::Whole,
        &Cancel::default(),
        &mut |_| {},
    );
    let problem = seen.unwrap_err();
    assert!(
        matches!(problem, Problem::EngineMissing(Engine::Pdfium)),
        "{problem:?}"
    );
    assert_eq!(problem.next(), NextStep::Engine);
}

fn engines_without_pdfium() -> quintray_core::engines::Engines {
    quintray_core::engines::Engines::at("nowhere").with_pages(env!("CARGO_BIN_EXE_quintray-pages"))
}

#[test]
fn when_the_page_program_crashes_only_the_file_is_to_blame() {
    // The stand-in ends with an error whatever it is asked.
    let broken = engines().with_pages(env!("CARGO_BIN_EXE_fake-engine"));
    let seen = pdf::look(
        &broken,
        &fixture("notes.pdf"),
        Depth::Whole,
        &Cancel::default(),
        &mut |_| {},
    );
    let problem = seen.unwrap_err();
    assert!(matches!(problem, Problem::Damaged(_)), "{problem:?}");
}

#[test]
fn it_can_be_stopped() {
    let cancel = Cancel::default();
    let switch = cancel.clone();
    let seen = pdf::look(
        &engines(),
        &fixture("notes.pdf"),
        Depth::Whole,
        &cancel,
        &mut |_| {
            switch.cancel();
        },
    );
    assert!(matches!(seen, Err(Problem::Cancelled)), "{seen:?}");
}
