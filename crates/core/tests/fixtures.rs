//! The test files are only worth something if they are what they claim to be.
#![allow(clippy::expect_used)]

mod common;

use std::process::Command;

use common::{fixture, library, made};
use quintray_core::documents::{Document, recognise};
use quintray_core::engines::{Engine, Engines};
use quintray_core::find::index::Place;
use quintray_core::office::App;
use quintray_core::pdf::{self, Depth};
use quintray_core::process::Cancel;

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
    let engines = common::engines();
    for (engine, version) in [
        (Engine::Ffmpeg, "9.1"),
        (Engine::Ffprobe, "9.1"),
        (Engine::ImageMagick, "7.1.2-39"),
        (Engine::Qpdf, "12.4.4"),
        (Engine::Pdfium, "162.0.8244.0"),
        (Engine::Tesseract, "5.5.6.20261219"),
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
fn tesseract_reads_english_and_bangla_and_the_way_up() {
    let engines = Engines::find();
    let said = Command::new(engines.path(Engine::Tesseract))
        .arg("--tessdata-dir")
        .arg(engines.folder().join("tesseract/tessdata"))
        .arg("--list-langs")
        .output()
        .expect("Tesseract starts");
    let said = String::from_utf8_lossy(&said.stdout);
    let languages: Vec<_> = said.lines().skip(1).collect();
    assert_eq!(languages, ["ben", "eng", "osd"]);
}

#[test]
fn every_pdf_has_its_pages() {
    for (file, pages) in [
        ("notes.pdf", "3"),
        ("bangla.pdf", "1"),
        ("turned.pdf", "3"),
        ("guarded.pdf", "1"),
        ("signed.pdf", "1"),
        ("scan.pdf", "2"),
        ("repairable.pdf", "3"),
    ] {
        assert_eq!(ask(Engine::Qpdf, &["--show-npages"], file), pages, "{file}");
    }
}

#[test]
fn the_special_pdfs_are_special() {
    let code = |option, file| {
        Command::new(Engines::find().path(Engine::Qpdf))
            .arg(option)
            .arg(fixture(file))
            .output()
            .expect("qpdf starts")
            .status
            .code()
    };
    // In qpdf's manual: 0 means that a password is needed, 3 that the file is protected and opens
    // without one, 2 that it is not protected.
    assert_eq!(code("--requires-password", "locked.pdf"), Some(0));
    assert_eq!(code("--requires-password", "guarded.pdf"), Some(3));
    assert_eq!(code("--requires-password", "notes.pdf"), Some(2));
    assert_eq!(code("--check", "notes.pdf"), Some(0));
    assert_eq!(code("--check", "repairable.pdf"), Some(3), "with warnings");

    assert!(holds("signed.pdf", b"/FT /Sig"));
    assert!(
        !holds("scan.pdf", b"/Font"),
        "a scan has pictures and no text"
    );
}

#[test]
fn office_files_hold_what_office_looks_for() {
    for (file, part) in [
        ("letter.docx", "word/document.xml"),
        ("marks.xlsx", "xl/workbook.xml"),
        ("slides.pptx", "ppt/presentation.xml"),
    ] {
        assert!(bytes(file).starts_with(b"PK\x03\x04"), "{file}");
        assert!(holds(file, part.as_bytes()), "{file}");
    }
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

#[test]
fn the_large_files_that_tests_make_are_what_they_claim() {
    let folder = tempfile::tempdir().expect("a folder");
    let photo = image::load_from_memory(made::photo()).expect("a photo");
    assert_eq!((photo.width(), photo.height()), (3000, 2000));
    assert!(made::photo().len() > 3_000_000, "{}", made::photo().len());

    let clip = folder.path().join("clip.mp4");
    made::clip(&clip, "640x360", 2);
    let said = common::ffprobe("stream=codec_name,width,height", &clip);
    assert_eq!(said, ["h264,640,360", "aac"]);

    let project = made::project(folder.path());
    assert!(project.join("src/deep/er/Käse.java").is_file());
}

#[test]
fn the_pdf_of_all_kinds_has_all_kinds() {
    let folder = tempfile::tempdir().expect("a folder");
    let path = made::pdf_of_all_kinds(folder.path());
    let engines = common::engines();
    let pdf = pdf::look(
        &engines,
        &path,
        Depth::Whole,
        &Cancel::default(),
        &mut |_| {},
    );
    let pdf = pdf.expect("it opens");
    assert_eq!(pdf.pages.len(), made::KINDS.len());
    for (page, kind) in pdf.pages.iter().zip(made::KINDS) {
        assert!(page.text.contains(kind), "{kind}: {}", page.text);
        // The upper part of the page has the picture, so it is not white there.
        let dark = page.sketch.iter().filter(|value| **value < 200).count();
        assert!(dark > 200, "{kind} is not drawn: {dark}");
    }
    let text = std::fs::read(&path).expect("it can be read");
    let holds = |what: &str| text.windows(what.len()).any(|part| part == what.as_bytes());
    for part in [
        "/DCTDecode",
        "/FlateDecode",
        "/SMask",
        "/DeviceCMYK",
        "/Indexed",
        "/ICCBased",
        "/Form",
    ] {
        assert!(holds(part), "{part}");
    }
}

#[test]
fn a_folder_of_a_thousand_files_is_always_the_same() {
    let folder = tempfile::tempdir().expect("a folder");
    let files = library::fill(folder.path(), 1000);
    assert_eq!(files.len(), 1000);
    let again = tempfile::tempdir().expect("a folder");
    for (old, new) in files.iter().zip(library::fill(again.path(), 100)) {
        let read = |path| std::fs::read(path).expect("it can be read");
        // A ZIP holds the time at which it was made.
        if !["docx", "pptx"].contains(&ending(&old.path)) {
            assert!(read(&old.path) == read(&new.path), "{:?}", old.path);
        }
        assert_eq!(old.word, new.word);
    }

    let engines = common::engines();
    for file in &files[..100] {
        let is = recognise(&file.path);
        let wanted = match ending(&file.path) {
            "pdf" => Document::Pdf,
            "docx" => Document::Office(App::Word),
            "pptx" => Document::Office(App::PowerPoint),
            _ => continue,
        };
        assert_eq!(is.expect("it opens"), wanted, "{:?}", file.path);
        let Some((word, Place::Page(page))) = &file.word else {
            continue;
        };
        if wanted == Document::Pdf {
            let pdf = pdf::look(
                &engines,
                &file.path,
                Depth::Whole,
                &Cancel::default(),
                &mut |_| {},
            );
            let pages = pdf.expect("it opens").pages;
            let with: Vec<_> = (1..)
                .zip(&pages)
                .filter(|(_, page)| page.text.contains(word))
                .collect();
            assert_eq!(with.len(), 1);
            assert_eq!(with[0].0, *page);
        }
    }
}

fn ending(path: &std::path::Path) -> &str {
    path.extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
}
