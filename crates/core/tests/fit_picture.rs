//! Making a picture fit under a limit.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::{Workplace, close, fixture, made};
use quintray_core::convert::{Done, NextStep, Problem};
use quintray_core::fit::Fit;
use quintray_core::limits::Limit;

fn wish(work: &Workplace, input: &Path, bytes: Option<u64>, width: Option<u32>) -> Fit {
    Fit {
        input: input.to_owned(),
        limit: Some(Limit {
            name: "Test".to_owned(),
            bytes,
            width,
        }),
        clean: false,
        or_smallest: false,
        folder: work.folder().to_owned(),
    }
}

fn fit(work: &Workplace, input: &Path, bytes: u64) -> Result<Done, Problem> {
    work.run(&wish(work, input, Some(bytes), None))
}

fn size(path: &Path) -> u64 {
    fs::metadata(path).unwrap().len()
}

fn pixels(path: &Path) -> (u32, u32) {
    image::image_dimensions(path).unwrap()
}

#[test]
fn a_photo_ends_up_at_or_under_every_limit() {
    let work = Workplace::new();
    let photo = work.input("holiday.jpg", made::photo());
    let limits = [3_000_000, 1_000_000, 300_000, 60_000];
    let mut widths = Vec::new();
    for limit in limits {
        let done = fit(&work, &photo, limit).unwrap();
        let new = size(&done.path);
        assert!(new <= limit, "{new} of {limit}");
        // Far below the limit would mean quality that was thrown away.
        assert!(new * 10 > limit * 7, "only {new} of {limit}");
        widths.push(pixels(&done.path).0);
    }
    assert_eq!(widths[0], 3000, "enough room, so no pixel is lost");
    assert!(widths.is_sorted_by(|a, b| a >= b), "{widths:?}");
    assert!(widths[3] < 1500, "{widths:?}");
}

#[test]
fn the_name_and_the_proof_say_what_happened() {
    let work = Workplace::new();
    let photo = work.input("holiday.jpg", made::photo());
    let done = fit(&work, &photo, 1_000_000).unwrap();
    assert_eq!(done.path, work.folder().join("holiday small.jpg"));
    let of = quintray_core::output::size(made::photo().len() as u64);
    assert!(
        done.proof.contains(&format!("instead of {of}")),
        "{}",
        done.proof
    );
}

#[test]
fn a_width_is_a_limit_too() {
    let work = Workplace::new();
    let photo = work.input("holiday.jpg", made::photo());
    let done = work.run(&wish(&work, &photo, None, Some(1080))).unwrap();
    assert_eq!(pixels(&done.path), (1080, 720));
    let both = work
        .run(&wish(&work, &photo, Some(100_000), Some(1080)))
        .unwrap();
    assert!(pixels(&both.path).0 <= 1080 && size(&both.path) <= 100_000);
}

#[test]
fn a_photo_that_is_stored_on_its_side_is_measured_upright() {
    let work = Workplace::new();
    // 240 x 320 in the file, and 320 x 240 for a person.
    let done = work
        .run(&wish(&work, &fixture("photo.jpg"), None, Some(160)))
        .unwrap();
    assert_eq!(pixels(&done.path), (160, 120));
    let new = image::open(&done.path).unwrap().into_rgb8();
    let first = image::open(fixture("photo.png")).unwrap().into_rgb8();
    assert!(close(
        new.get_pixel(10, 10).0,
        first.get_pixel(20, 20).0,
        45
    ));
}

#[test]
fn every_kind_of_picture_can_be_made_to_fit() {
    let limits = [
        ("photo.heic", "jpg"),
        ("photo.jpg", "jpg"),
        ("photo.bmp", "jpg"),
        // A see-through hole would become white in a JPG.
        ("photo.png", "png"),
        ("photo.webp", "webp"),
        ("photo.avif", "avif"),
        ("photo.tiff", "png"),
    ];
    common::each(&limits, |(name, extension)| {
        let work = Workplace::new();
        let wish = wish(&work, &fixture(name), None, Some(200));
        let done = work
            .run(&wish)
            .unwrap_or_else(|problem| panic!("{name}: {problem:?}"));
        assert_eq!(done.path.extension().unwrap(), *extension, "{name}");
        assert_eq!(work.files().len(), 1, "{name}");
    });
}

#[test]
fn a_drawing_stays_a_png_as_long_as_it_can() {
    let work = Workplace::new();
    // Stored without any packing, as some programs for screenshots do.
    let loose = made::loose_png(1600, 1000);
    let drawing = work.input("screen.png", &loose);
    let done = fit(&work, &drawing, 200_000).unwrap();
    assert_eq!(done.path.extension().unwrap(), "png");
    assert_eq!(pixels(&done.path), (1600, 1000));
    assert_eq!(
        image::open(&done.path).unwrap().into_rgb8(),
        image::open(&drawing).unwrap().into_rgb8(),
        "packed better, and not one pixel is different"
    );
}

#[test]
fn a_file_that_fits_already_is_left_alone() {
    let work = Workplace::new();
    let problem = fit(&work, &fixture("photo.jpg"), 1_000_000).unwrap_err();
    assert_eq!(problem.to_string(), "This fits already. Send it as it is.");
    assert_eq!(problem.next(), NextStep::None);
    let wide = work.run(&wish(&work, &fixture("photo.jpg"), None, Some(320)));
    assert!(matches!(wide, Err(Problem::FitsAlready)), "{wide:?}");
    assert_eq!(work.files(), Vec::<PathBuf>::new());
}

#[test]
fn colours_and_camera_stay_with_the_photo() {
    let work = Workplace::new();
    let done = work
        .run(&wish(&work, &fixture("photo.jpg"), None, Some(160)))
        .unwrap();
    let bytes = fs::read(&done.path).unwrap();
    let holds = |what: &[u8]| bytes.windows(what.len()).any(|part| part == what);
    assert!(holds(b"acsp"), "the colour profile is gone");
    assert!(holds(b"Quintray Test Camera"));
}

#[test]
fn damaged_and_foreign_files_say_so() {
    let work = Workplace::new();
    let photo = made::photo();
    let cut = work.input("cut.jpg", &photo[..photo.len() / 2]);
    assert!(matches!(
        fit(&work, &cut, 500_000),
        Err(Problem::Damaged(_))
    ));
    let empty = work.input("empty.jpg", b"");
    assert!(matches!(fit(&work, &empty, 500_000), Err(Problem::Empty)));
    let text = work.input("text.jpg", b"Only words, and rather many of them.");
    assert!(matches!(fit(&work, &text, 10_000), Err(Problem::Unknown)));
    assert_eq!(work.files(), Vec::<PathBuf>::new());
}
