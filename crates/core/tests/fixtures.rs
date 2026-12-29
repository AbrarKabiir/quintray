//! The test files are only worth something if they are what they claim to be.
#![allow(clippy::expect_used)]

mod common;

use std::process::Command;

use common::fixture;
use quintray_core::engines::{Engine, Engines};

fn ask(engine: Engine, args: &[&str], file: &str) -> String {
    let out = Command::new(Engines::find().path(engine))
        .args(args)
        .arg(fixture(file))
        .output()
        .expect("the engine starts");
    String::from_utf8_lossy(&out.stdout)
        .trim()
        .replace("\r\n", "\n")
}

/// Codec and kind of every stream, such as `h264 video, aac audio`.
fn streams(file: &str) -> String {
    let args = "-v error -show_entries stream=codec_name,codec_type -of csv=p=0";
    let said = ask(Engine::Ffprobe, &args.split(' ').collect::<Vec<_>>(), file);
    said.replace(',', " ").replace('\n', ", ")
}

fn bytes(file: &str) -> Vec<u8> {
    std::fs::read(fixture(file)).expect("the fixture can be read")
}

fn holds(file: &str, needle: &[u8]) -> bool {
    bytes(file).windows(needle.len()).any(|part| part == needle)
}

#[test]
fn the_engines_are_the_versions_quintray_was_tested_with() {
    let engines = Engines::find();
    for (engine, version) in [
        (Engine::Ffmpeg, "9.1"),
        (Engine::Ffprobe, "9.1"),
        (Engine::ImageMagick, "7.1.2-39"),
    ] {
        let found = engines.version(engine).unwrap_or_else(|error| {
            panic!("{}: {error}. Run scripts/get-engines.ps1", engine.name())
        });
        assert_eq!(found, version, "{}", engine.name());
    }
}

#[test]
fn a_missing_engine_is_an_error_and_not_a_crash() {
    assert!(Engines::at("nowhere").version(Engine::Ffmpeg).is_err());
}

#[test]
fn every_picture_is_the_size_and_kind_it_should_be() {
    for (file, expected) in [
        // Stored on its side, with a note that says so.
        ("photo.jpg", "JPEG 240x320 RightTop"),
        ("photo.png", "PNG 320x240 Undefined"),
        ("photo.webp", "WEBP 320x240 Undefined"),
        ("photo.avif", "AVIF 320x240 TopLeft"),
        ("photo.tiff", "TIFF 320x240 TopLeft"),
        ("photo.bmp", "BMP3 320x240 Undefined"),
    ] {
        let said = ask(
            Engine::ImageMagick,
            &["identify", "-format", "%m %wx%h %[orientation]"],
            file,
        );
        assert_eq!(said, expected, "{file}");
    }
}

#[test]
fn photos_carry_what_a_phone_writes() {
    for file in [
        "photo.jpg",
        "photo.heic",
        "photo.png",
        "photo.webp",
        "photo.tiff",
        "photo.avif",
    ] {
        assert!(
            holds(file, b"acsp") || holds(file, b"iCCP"),
            "{file} has no colour profile"
        );
    }
    for file in ["photo.jpg", "photo.heic"] {
        assert!(
            holds(file, b"Quintray Test Camera"),
            "{file} has no camera name"
        );
        assert!(holds(file, b"2026:07:14 09:30:00"), "{file} has no date");
    }
}

#[test]
fn the_heic_is_made_of_tiles_and_turned_like_an_iphone_photo() {
    assert!(holds("photo.heic", b"grid"));
    assert!(holds("photo.heic", b"dimg"));
    assert!(holds("photo.heic", b"irot"));
    let tiles = streams("photo.heic").matches("hevc video").count();
    assert!(tiles >= 2, "{tiles} tiles");
}

#[test]
fn some_pictures_are_see_through() {
    for file in ["photo.png", "photo.webp", "photo.avif", "photo.tiff"] {
        let said = ask(
            Engine::ImageMagick,
            &["identify", "-format", "%[opaque]"],
            file,
        );
        assert_eq!(said, "False", "{file}");
    }
}

#[test]
fn every_clip_has_the_streams_its_name_promises() {
    for (file, expected) in [
        ("clip.mp4", "h264 video, aac audio"),
        ("clip.mkv", "h264 video, aac audio, subrip subtitle"),
        ("clip.mov", "h264 video, pcm_s16le audio"),
        ("clip.webm", "vp9 video, opus audio"),
        ("clip.avi", "mpeg4 video, mp3 audio"),
        ("phone.mov", "hevc video, aac audio"),
        ("silent.mp4", "h264 video"),
        ("live.webm", "vp9 video, opus audio"),
        ("tone.mp3", "mp3 audio, png video"),
        ("tone.m4a", "aac audio"),
        ("tone.wav", "pcm_s16le audio"),
        ("tone.flac", "flac audio"),
        ("tone.ogg", "vorbis audio"),
    ] {
        assert_eq!(streams(file), expected, "{file}");
    }
}

#[test]
fn the_special_clips_are_special() {
    let length = |file| {
        ask(
            Engine::Ffprobe,
            &[
                "-v",
                "error",
                "-show_entries",
                "format=duration",
                "-of",
                "csv=p=0",
            ],
            file,
        )
    };
    assert_eq!(
        length("live.webm"),
        "N/A",
        "a recording that never got its length"
    );
    let turned = ask(
        Engine::Ffprobe,
        &[
            "-v",
            "error",
            "-show_entries",
            "stream_side_data=rotation",
            "-of",
            "csv=p=0",
        ],
        "phone.mov",
    );
    assert!(turned.contains("90"), "phone.mov is not turned: {turned}");
    assert!(holds("locked.mp4", b"encv"), "the picture is not encrypted");
}

#[test]
fn the_list_of_fixtures_is_complete() {
    let folder = fixture("README.md");
    let list = std::fs::read_to_string(&folder).expect("there is a list");
    for file in std::fs::read_dir(folder.parent().expect("a folder")).expect("it can be listed") {
        let name = file
            .expect("an entry")
            .file_name()
            .into_string()
            .expect("a plain name");
        assert!(
            name == "README.md" || list.contains(&name),
            "{name} is not in tests/fixtures/README.md"
        );
    }
}
