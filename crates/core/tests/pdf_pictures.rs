//! Pages of a PDF as pictures.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use common::{Workplace, close, fixture, qpdf};
use quintray_core::convert::{Done, Problem, Stage};
use quintray_core::formats::Format::{self, Jpg, Png};
use quintray_core::pdf_pictures::{PagePictures, small};
use quintray_core::process::Cancel;

fn task(work: &Workplace, input: &Path, to: Format, pages: Option<Vec<usize>>) -> PagePictures {
    PagePictures {
        input: input.to_owned(),
        pages,
        to,
        dpi: 150,
        folder: work.folder().to_owned(),
    }
}

fn draw(
    work: &Workplace,
    input: &Path,
    to: Format,
    pages: Option<Vec<usize>>,
) -> Result<Done, Problem> {
    work.run(&task(work, input, to, pages))
}

fn names(folder: &Path) -> Vec<String> {
    let files = fs::read_dir(folder).unwrap();
    let mut names: Vec<_> = files
        .map(|file| file.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[test]
fn a_page_cannot_become_a_video() {
    let work = Workplace::new();
    let result = draw(&work, &fixture("notes.pdf"), Format::Mp4, None);
    assert!(matches!(result, Err(Problem::Unsupported(_))), "{result:?}");
    assert!(work.files().is_empty());
}

#[test]
fn every_page_becomes_a_picture() {
    let work = Workplace::new();
    for (to, end) in [(Png, "png"), (Jpg, "jpg")] {
        let work = Workplace::new();
        let done = draw(&work, &fixture("notes.pdf"), to, None).unwrap();
        assert_eq!(done.path, work.folder().join("notes as pictures"));
        let hoped = [1, 2, 3].map(|n| format!("notes page {n}.{end}"));
        assert_eq!(names(&done.path), hoped);
        assert_eq!(
            done.proof,
            "3 pictures compared with the PDF. The largest is 1239 × 1754."
        );
        let page = image::open(done.path.join(&hoped[2])).unwrap().into_rgb8();
        assert_eq!(page.dimensions(), (1239, 1754));
        assert_eq!(page.get_pixel(3, 3).0, [255; 3], "white paper");
        // The red corner of the picture on this page, in the colours of Display P3.
        let red = page.get_pixel(180, 420).0;
        assert!(close(red, [252, 0, 22], 30), "{red:?}");
    }
    let done = draw(&work, &fixture("scan.pdf"), Jpg, None).unwrap();
    assert_eq!(names(&done.path).len(), 2);
}

#[test]
fn turned_and_wide_pages_come_out_as_a_person_sees_them() {
    let work = Workplace::new();
    let done = draw(&work, &fixture("turned.pdf"), Png, None).unwrap();
    let sizes: Vec<_> = names(&done.path)
        .iter()
        .map(|name| image::image_dimensions(done.path.join(name)).unwrap())
        .map(|(width, height)| width > height)
        .collect();
    assert_eq!(sizes, [false, true, true]);
}

#[test]
fn one_page_is_one_file_and_needs_no_folder() {
    let work = Workplace::new();
    let done = draw(&work, &fixture("notes.pdf"), Png, Some(vec![1])).unwrap();
    assert_eq!(done.path, work.folder().join("notes page 2.png"));
    let done = draw(&work, &fixture("bangla.pdf"), Jpg, None).unwrap();
    assert_eq!(done.path, work.folder().join("bangla page 1.jpg"));
}

#[test]
fn only_the_chosen_pages_are_drawn_and_the_numbers_sort_well() {
    let work = Workplace::new();
    let long = work.input("long.pdf", b"");
    let notes = fixture("notes.pdf");
    let (notes, to) = (notes.to_str().unwrap(), long.to_str().unwrap());
    qpdf(&[notes, "--pages", notes, notes, notes, notes, "--", to]);
    let start = Instant::now();
    let done = draw(&work, &long, Jpg, Some(vec![11, 0, 1, 6, 0])).unwrap();
    assert!(
        start.elapsed() < Duration::from_secs(10),
        "{:?}",
        start.elapsed()
    );
    let hoped = ["01", "02", "07", "12"].map(|n| format!("long page {n}.jpg"));
    assert_eq!(names(&done.path), hoped);
}

/// The window asks for twelve at a time, without counting first.
#[test]
fn small_pictures_end_where_the_pages_end() {
    let work = Workplace::new();
    let input = fixture("notes.pdf");
    let count = |first, count| {
        small(&work.engines, &input, first, count, 30)
            .unwrap()
            .len()
    };
    assert_eq!(count(0, 12), 3);
    assert_eq!(count(2, 12), 1);
    assert_eq!(count(1, 1), 1);
    assert_eq!(count(3, 12), 0);
}

#[test]
fn what_cannot_be_drawn_is_said() {
    let work = Workplace::new();
    for (input, hoped) in [
        ("guarded.pdf", "The owner of this PDF does not allow that."),
        (
            "locked.pdf",
            "This PDF needs a password. Save a copy without one, and bring that.",
        ),
        ("photo.png", "Quintray does not know this kind of file."),
    ] {
        let problem = draw(&work, &fixture(input), Png, None).unwrap_err();
        assert_eq!(problem.to_string(), hoped, "{input}");
    }
    let notes = fixture("notes.pdf");
    assert!(draw(&work, &notes, Png, Some(vec![])).is_err());
    assert!(draw(&work, &notes, Png, Some(vec![3])).is_err());
    assert_eq!(work.files(), Vec::<PathBuf>::new());
}

#[test]
fn a_cancel_leaves_nothing() {
    let work = Workplace::new();
    for stop_at in [0, 2, 4, 6] {
        let cancel = Cancel::default();
        let mut stages = 0;
        let task = task(&work, &fixture("notes.pdf"), Png, None);
        let result = work.run_until(&task, &cancel, &mut |_: Stage| {
            if stages == stop_at {
                cancel.cancel();
            }
            stages += 1;
        });
        assert!(
            matches!(result, Err(Problem::Cancelled)),
            "{stop_at}: {result:?}"
        );
        assert_eq!(work.files(), Vec::<PathBuf>::new(), "{stop_at}");
    }
}
