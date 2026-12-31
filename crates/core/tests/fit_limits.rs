//! What happens when a file cannot get as small as somebody wants.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::{Workplace, fixture, made};
use quintray_core::convert::{NextStep, Problem};
use quintray_core::fit::Fit;
use quintray_core::limits::Limit;
use quintray_core::output;

fn wish(work: &Workplace, input: &Path, bytes: u64, or_smallest: bool) -> Fit {
    Fit {
        input: input.to_owned(),
        limit: Some(Limit {
            name: "Test".to_owned(),
            bytes: Some(bytes),
            width: None,
        }),
        clean: false,
        or_smallest,
        folder: work.folder().to_owned(),
    }
}

fn size(path: &Path) -> u64 {
    fs::metadata(path).unwrap().len()
}

/// One of each kind, and a limit that is far too small for it.
fn files(work: &Workplace) -> [(PathBuf, u64); 5] {
    let photo = work.input("photo.jpg", made::photo());
    let small = made::photo_as(work.folder(), &["-resize", "900x", "png:-"]);
    let mut hole = image::load_from_memory(&small).unwrap().into_rgba8();
    for (_, _, pixel) in hole.enumerate_pixels_mut().filter(|(x, y, _)| x + y < 300) {
        pixel.0[3] = 0;
    }
    let path = work.input("hole.png", b"");
    hole.save(&path).unwrap();
    let hole = path;
    let film = work.input("film.mp4", b"");
    made::clip(&film, "640x360", 3);
    let book = made::pdf_of_all_kinds(film.parent().unwrap());
    [
        (photo, 2_000),
        (hole, 2_000),
        (fixture("photo.webp"), 100),
        (film, 5_000),
        (book, 50_000),
    ]
}

#[test]
fn the_smallest_size_is_named_kept_and_not_saved_unasked() {
    let place = Workplace::new();
    common::lanes(3, &files(&place), |(file, limit)| {
        let work = Workplace::new();
        let problem = work.run(&wish(&work, file, *limit, false)).unwrap_err();
        assert_eq!(problem.next(), NextStep::Smallest, "{file:?}: {problem:?}");
        let Problem::CannotFit { smallest } = problem else {
            panic!("{file:?}: {problem:?}");
        };
        assert!(work.files().is_empty(), "{file:?}: nobody asked for it");
        assert!(
            smallest > *limit && smallest < size(file),
            "{file:?}: {smallest}"
        );
        let said = problem.to_string();
        assert!(said.contains(&output::size(smallest)), "{said}");

        // The number is a promise. Whoever says yes gets a file of that size, and is told about it.
        let done = work.run(&wish(&work, file, *limit, true)).unwrap();
        assert!(
            size(&done.path) <= smallest,
            "{file:?}: {}",
            size(&done.path)
        );
        let told = |note: &String| note.starts_with("This is larger than the limit of ");
        assert!(done.notes.iter().any(told), "{file:?}: {:?}", done.notes);

        // And whoever enters that number as the limit gets a file that fits.
        let done = work.run(&wish(&work, file, smallest, false)).unwrap();
        assert!(
            size(&done.path) <= smallest,
            "{file:?}: {}",
            size(&done.path)
        );
        assert!(!done.notes.iter().any(told), "{file:?}: {:?}", done.notes);
    });
}

#[test]
fn a_file_that_cannot_get_any_smaller_offers_nothing() {
    let place = Workplace::new();
    // 16 pixels. No other way to store them is worth a file.
    let dot = image::RgbImage::from_pixel(4, 4, image::Rgb([200, 30, 30]));
    let path = place.input("dot.png", b"");
    dot.save(&path).unwrap();
    for (file, limit) in [(path, 20), (fixture("signed.pdf"), 100)] {
        let problem = place.run(&wish(&place, &file, limit, false)).unwrap_err();
        match problem {
            Problem::NotSmaller | Problem::CannotShrink => {}
            Problem::CannotFit { smallest } => assert!(smallest < size(&file), "{file:?}"),
            other => panic!("{file:?}: {other:?}"),
        }
    }
    assert!(place.files().is_empty());
}
