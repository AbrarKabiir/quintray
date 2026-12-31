//! Making a video fit under a limit.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use common::{Workplace, ffprobe, fixture, made};
use quintray_core::convert::{Done, Problem, Stage};
use quintray_core::fit::Fit;
use quintray_core::limits::Limit;
use quintray_core::process::Cancel;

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

/// Width and height of the picture.
fn shape(path: &Path) -> (u32, u32) {
    let lines = ffprobe("stream=width,height", path);
    let (width, height) = lines[0].split_once(',').unwrap();
    (width.parse().unwrap(), height.parse().unwrap())
}

fn film(work: &Workplace) -> PathBuf {
    let film = work.input("lab demo.mp4", b"");
    made::clip(&film, "1280x720", 6);
    film
}

#[test]
fn a_video_ends_up_at_or_under_every_limit() {
    let work = Workplace::new();
    let film = film(&work);
    assert!(size(&film) > 5_000_000, "{}", size(&film));
    let mut last = 1280;
    for limit in [3_000_000, 800_000, 250_000] {
        let done = fit(&work, &film, limit).unwrap();
        let new = size(&done.path);
        assert!(new <= limit, "{new} of {limit}");
        assert!(new * 10 > limit * 7, "only {new} of {limit}");
        let (width, height) = shape(&done.path);
        assert!(width <= last && width.is_multiple_of(2) && height.is_multiple_of(2));
        assert!((f64::from(width) / f64::from(height) - 16.0 / 9.0).abs() < 0.03);
        assert_eq!(ffprobe("stream=codec_name", &done.path), ["h264", "aac"]);
        last = width;
    }
    assert!(
        last < 700,
        "with so little room, fewer pixels look better: {last}"
    );
}

/// Such a video loses all of its grain at once, and so its size jumps from 60% to 150% of the limit
/// with nothing in between. It may waste some of the room, but it never needs more.
#[test]
fn even_a_storm_of_dots_stays_under_the_limit() {
    let work = Workplace::new();
    let film = work.input("storm.mp4", b"");
    made::clip_with_grain(&film, "1280x720", 3, 12);
    let done = fit(&work, &film, 1_500_000).unwrap();
    let new = size(&done.path);
    assert!((500_000..=1_500_000).contains(&new), "{new}");
}

#[test]
fn a_width_is_a_limit_too() {
    let work = Workplace::new();
    let done = work
        .run(&wish(&work, &film(&work), None, Some(640)))
        .unwrap();
    assert_eq!(shape(&done.path), (640, 360));
    assert_eq!(done.path, work.folder().join("lab demo small.mp4"));
}

#[test]
fn a_video_from_a_phone_is_measured_upright() {
    let work = Workplace::new();
    // 320 x 240 in the file, and a note to turn it.
    let done = work
        .run(&wish(&work, &fixture("phone.mov"), None, Some(120)))
        .unwrap();
    assert_eq!(shape(&done.path), (120, 160));
}

#[test]
fn every_kind_of_video_can_be_made_to_fit() {
    let files = [
        "clip.mkv",
        "clip.mov",
        "clip.webm",
        "clip.avi",
        "silent.mp4",
        "live.webm",
    ];
    common::lanes(3, &files, |file| {
        let work = Workplace::new();
        let done = work.run(&wish(&work, &fixture(file), Some(30_000), None));
        let done = done.unwrap_or_else(|problem| panic!("{file}: {problem:?}"));
        assert!(size(&done.path) <= 30_000, "{file}");
        assert_eq!(done.path.extension().unwrap(), "mp4", "{file}");
    });
}

#[test]
fn a_video_that_cannot_get_that_small_says_how_small_it_gets() {
    let work = Workplace::new();
    let film = film(&work);
    let problem = fit(&work, &film, 20_000).unwrap_err();
    let Problem::CannotFit { smallest } = problem else {
        panic!("{problem:?}");
    };
    assert!(work.files().is_empty());
    let anyway = Fit {
        or_smallest: true,
        ..wish(&work, &film, Some(20_000), None)
    };
    let done = work.run(&anyway).unwrap();
    assert!(
        size(&done.path) <= smallest,
        "{} of {smallest}",
        size(&done.path)
    );
}

#[test]
fn a_video_that_fits_already_is_left_alone() {
    let work = Workplace::new();
    let problem = fit(&work, &fixture("clip.mp4"), 5_000_000).unwrap_err();
    assert!(matches!(problem, Problem::FitsAlready), "{problem:?}");
    let problem = fit(&work, &fixture("locked.mp4"), 11_000).unwrap_err();
    assert!(matches!(problem, Problem::Locked), "{problem:?}");
    assert!(work.files().is_empty());
}

#[test]
fn it_stops_at_once_in_both_rounds() {
    let work = Workplace::new();
    let film = work.input("long.mp4", b"");
    made::clip(&film, "1280x720", 20);
    // The first round only measures the film, and the second one writes it.
    for share in [0.05, 0.5] {
        let cancel = Cancel::default();
        let mut stopped = None;
        let result = work.run_until(
            &wish(&work, &film, Some(2_000_000), None),
            &cancel,
            &mut |stage| {
                if matches!(stage, Stage::Converting(done) if done > share) && stopped.is_none() {
                    stopped = Some(Instant::now());
                    cancel.cancel();
                }
            },
        );
        assert!(matches!(result, Err(Problem::Cancelled)), "{result:?}");
        assert!(stopped.unwrap().elapsed() < Duration::from_secs(2));
        assert!(work.files().is_empty(), "{:?}", work.files());
    }
}
