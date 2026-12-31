//! Making a PDF fit under a limit.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::{Workplace, engines, fixture, made, qpdf};
use quintray_core::convert::{Done, NextStep, Problem};
use quintray_core::engines::Engine;
use quintray_core::fit::Fit;
use quintray_core::limits::Limit;

fn wish(work: &Workplace, input: &Path, bytes: Option<u64>) -> Fit {
    Fit {
        input: input.to_owned(),
        limit: Some(Limit {
            name: "Test".to_owned(),
            bytes,
            width: None,
        }),
        clean: false,
        or_smallest: false,
        folder: work.folder().to_owned(),
    }
}

fn fit(work: &Workplace, input: &Path, bytes: u64) -> Result<Done, Problem> {
    work.run(&wish(work, input, Some(bytes)))
}

fn size(path: &Path) -> u64 {
    fs::metadata(path).unwrap().len()
}

/// The pictures on each page, such as "1500 x 1000".
fn pictures(path: &Path) -> Vec<String> {
    let said = Command::new(engines().path(Engine::Qpdf))
        .args(["--show-pages", "--with-images"])
        .arg(path)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&said.stdout).into_owned();
    let sizes = text.lines().filter_map(|line| line.split_once("R, "));
    sizes.map(|(_, size)| size.trim().to_owned()).collect()
}

/// `notes.pdf`, and behind it the pages with every kind of picture.
fn course_book(work: &Workplace) -> PathBuf {
    let kinds = work.input("kinds.pdf", b"");
    let made = made::pdf_of_all_kinds(kinds.parent().unwrap());
    let book = work.input("course book.pdf", b"");
    let notes = fixture("notes.pdf");
    let [made, notes, book_name] = [&made, &notes, &book].map(|path| path.to_str().unwrap());
    qpdf(&["--empty", "--pages", notes, made, "--", book_name]);
    book
}

#[test]
fn a_pdf_ends_up_at_or_under_every_limit() {
    let work = Workplace::new();
    let book = course_book(&work);
    let whole = size(&book);
    let mut last = whole;
    for share in [80, 65, 55] {
        let limit = whole * share / 100;
        let done = fit(&work, &book, limit).unwrap();
        let new = size(&done.path);
        assert!(new <= limit && new <= last, "{new} of {limit}");
        last = new;
    }
}

#[test]
fn a_photo_on_two_pages_is_stored_once() {
    let work = Workplace::new();
    let book = course_book(&work);
    // Nothing is that small, so it goes down to the smallest step.
    let wish = Fit {
        or_smallest: true,
        ..wish(&work, &book, Some(1))
    };
    let done = work.run(&wish).unwrap();
    let pictures = pictures(&done.path);
    // One in the notes, then "colour" and "colour again".
    assert_eq!(pictures[1], pictures[2]);
    assert_ne!(pictures[1], "1500 x 1000", "{pictures:?}");

    // The list of pages does not know a photo inside a group. The list of all objects does. Only
    // ink, palette, black and white and the see-through mask still have all their pixels.
    let said = Command::new(engines().path(Engine::Qpdf))
        .args(["--json=2", "--json-key=qpdf", "--json-stream-data=none"])
        .arg(&done.path)
        .output()
        .unwrap();
    let inside = String::from_utf8(said.stdout).unwrap();
    assert_eq!(inside.matches("\"/Width\": 1500").count(), 4);
}

#[test]
fn what_cannot_be_replaced_safely_stays_as_it_is() {
    let work = Workplace::new();
    let book = course_book(&work);
    let done = fit(&work, &book, size(&book) * 6 / 10).unwrap();
    let pictures = pictures(&done.path);
    // The first picture is in the notes, and the grouped one is not listed.
    for (i, kind) in made::KINDS.iter().enumerate() {
        if ["ink", "palette", "black and white"].contains(kind) {
            assert_eq!(pictures[i + 1], "1500 x 1000", "{kind}");
        }
    }
    assert!(
        done.notes
            .iter()
            .any(|note| note.contains("left as they were")),
        "{:?}",
        done.notes
    );
}

#[test]
fn text_and_links_are_not_touched() {
    let work = Workplace::new();
    let book = course_book(&work);
    let done = fit(&work, &book, size(&book) * 7 / 10).unwrap();
    let content = |path: &Path, page: &str| {
        let said = Command::new(engines().path(Engine::Qpdf))
            .args([
                "--qdf",
                "--static-id",
                "--no-original-object-ids",
                "--object-streams=disable",
                "--force-version=1.7",
                "--pages",
                ".",
                page,
                "--",
            ])
            .args([path.as_os_str(), "-".as_ref()])
            .output()
            .unwrap();
        assert!(said.status.success(), "{said:?}");
        said.stdout
    };
    // The first two pages of the notes have no picture, so nothing in them may change.
    assert!(content(&book, "1-2") == content(&done.path, "1-2"));
}

#[test]
fn a_pdf_that_cannot_get_that_small_says_how_small_it_gets() {
    let work = Workplace::new();
    let book = course_book(&work);
    let problem = fit(&work, &book, 50_000).unwrap_err();
    let Problem::CannotFit { smallest } = problem else {
        panic!("{problem:?}");
    };
    assert_eq!(problem.next(), NextStep::Smallest);
    assert!(work.files().is_empty());
    // It was measured and not guessed, so it can be had.
    let done = work
        .run(&Fit {
            or_smallest: true,
            ..wish(&work, &book, Some(50_000))
        })
        .unwrap();
    assert_eq!(size(&done.path), smallest);
    assert!(
        done.notes
            .iter()
            .any(|note| note.contains("larger than the limit")),
        "{:?}",
        done.notes
    );
}

#[test]
fn a_pdf_with_only_text_has_little_to_give() {
    let work = Workplace::new();
    let problem = fit(&work, &fixture("bangla.pdf"), 11_000).unwrap_err();
    assert!(matches!(problem, Problem::CannotFit { .. }), "{problem:?}");
}

#[test]
fn some_pdfs_are_left_alone() {
    let work = Workplace::new();
    for (file, bytes) in [("guarded.pdf", 11_000), ("locked.pdf", 11_000)] {
        let problem = fit(&work, &fixture(file), bytes).unwrap_err();
        assert!(
            matches!(problem, Problem::Forbidden | Problem::Password),
            "{file}: {problem:?}"
        );
    }
    let problem = fit(&work, &fixture("notes.pdf"), 1_000_000).unwrap_err();
    assert!(matches!(problem, Problem::FitsAlready), "{problem:?}");
    // A width says nothing about a PDF.
    let only_width = Fit {
        limit: Some(Limit {
            name: "Wide".into(),
            bytes: None,
            width: Some(1080),
        }),
        ..wish(&work, &fixture("notes.pdf"), None)
    };
    assert!(matches!(
        work.run(&only_width),
        Err(Problem::Unsupported(_))
    ));
    assert!(work.files().is_empty());
}

#[test]
fn a_signed_pdf_says_that_the_signature_is_lost() {
    let work = Workplace::new();
    let done = work.run(&Fit {
        or_smallest: true,
        ..wish(&work, &fixture("signed.pdf"), Some(1))
    });
    match done {
        Ok(done) => assert!(
            done.notes.iter().any(|note| note.contains("signed")),
            "{:?}",
            done.notes
        ),
        Err(problem) => assert!(matches!(problem, Problem::NotSmaller), "{problem:?}"),
    }
}
