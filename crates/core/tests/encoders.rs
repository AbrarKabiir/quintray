//! Which encoder does the work, and what happens when the graphics chip lets us down.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::{Workplace, ffmpeg, ffprobe};
use quintray_core::engines::Chip;
use quintray_core::formats::Format::{Mkv, Mp4, Webm};

/// The software encoder signs its work. The chips do not.
fn made_by_software(path: &Path) -> bool {
    let bytes = fs::read(path).unwrap();
    bytes.windows(11).any(|w| w == b"x264 - core")
}

/// Two seconds of a moving picture with a little noise, as a camera makes it.
fn clip(work: &Workplace, name: &str, codec: &[&str]) -> PathBuf {
    let path = work.folder().join(name);
    let source = "testsrc2=s=640x360:r=30:d=2,noise=alls=6:allf=t,format=yuv420p";
    let sound = ["-f", "lavfi", "-i", "sine=d=2"];
    let input = ["-f", "lavfi", "-i", source];
    ffmpeg(&[&input[..], &sound, codec, &[path.to_str().unwrap()]].concat());
    let bytes = fs::read(&path).unwrap();
    fs::remove_file(&path).unwrap();
    work.input(name, &bytes)
}

fn old_clip(work: &Workplace) -> PathBuf {
    clip(
        work,
        "old.avi",
        &["-c:v", "mpeg4", "-q:v", "2", "-c:a", "libmp3lame"],
    )
}

#[test]
fn a_chip_is_only_used_after_it_has_passed_a_test() {
    let engines = common::engines();
    let found = engines.chip();
    // Asking again gives the same answer without a second test.
    assert_eq!(engines.chip(), found);
    let work = Workplace::new();
    let done = work.convert(&old_clip(&work), Mp4).unwrap();
    assert_eq!(ffprobe("stream=codec_name", &done.path), ["h264", "mp3"]);
    assert_eq!(made_by_software(&done.path), found.is_none());
}

#[test]
fn a_chip_that_fails_is_replaced_by_software() {
    // At least two of these are not in any one PC.
    for chip in Chip::ALL {
        let work = Workplace::with(common::engines().with_chip(chip));
        let done = work.convert(&old_clip(&work), Mp4).unwrap();
        assert_eq!(
            ffprobe("stream=codec_name", &done.path),
            ["h264", "mp3"],
            "{chip:?}"
        );
        assert_eq!(work.files(), [done.path], "{chip:?}");
    }
}

#[test]
fn the_smallest_file_is_smaller_and_plays_everywhere() {
    let work = Workplace::new();
    let input = old_clip(&work);
    let normal = work.convert(&input, Mp4).unwrap();
    let small = work.convert_smallest(&input, Mp4).unwrap();
    let size = |path: &Path| fs::metadata(path).unwrap().len();
    assert!(size(&small.path) < size(&normal.path));
    assert!(made_by_software(&small.path));
    let facts = ffprobe("stream=codec_name,pix_fmt", &small.path);
    assert_eq!(facts[0], "h264,yuv420p");
    assert!(small.notes.is_empty(), "{:?}", small.notes);
    let web = work.convert_smallest(&input, Webm).unwrap();
    assert!(size(&web.path) < size(&input));
}

#[test]
fn a_file_that_cannot_get_smaller_says_so() {
    let work = Workplace::new();
    let packed = [
        "-c:v",
        "libx265",
        "-crf",
        "40",
        "-x265-params",
        "log-level=error",
        "-c:a",
        "aac",
        "-b:a",
        "64k",
    ];
    let input = clip(&work, "packed.mkv", &packed);
    let done = work.convert_smallest(&input, Mp4).unwrap();
    let note = "This is not smaller than the original, which was already packed well.";
    assert_eq!(done.notes, [note]);
}

#[test]
fn a_copy_needs_no_encoder() {
    let work = Workplace::with(common::engines().with_chip(Chip::Nvidia));
    let done = work.convert(&common::fixture("clip.mp4"), Mkv).unwrap();
    assert_eq!(ffprobe("stream=codec_name", &done.path), ["h264", "aac"]);
}
