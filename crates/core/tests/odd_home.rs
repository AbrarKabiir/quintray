//! Quintray is installed below the name of a person, and that can be written in any script. Many
//! programs from Linux open files only by the letters of one language, so every engine is tried.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::fs;
use std::path::Path;

use common::{Workplace, engines, fixture};
use quintray_core::engines::{Engine, Engines};
use quintray_core::formats::Format;
use quintray_core::pages::Arrange;
use quintray_core::scan::{Scan, ScanTo};
use tempfile::TempDir;

const ODD: &str = "ছবি Zoë 東 & co";

/// The same files under another name. That takes no room and no time, and both names are equal.
fn link(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let new = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            link(&entry.path(), &new);
        } else if fs::hard_link(entry.path(), &new).is_err() {
            // On another drive.
            fs::copy(entry.path(), &new).unwrap();
        }
    }
}

struct Home {
    place: TempDir,
    work: Workplace,
}

impl Home {
    fn new() -> Self {
        // On the drive of the engines, and not on the one for temporary files.
        let place = tempfile::Builder::new()
            .prefix(ODD)
            .tempdir_in(env!("CARGO_TARGET_TMPDIR"))
            .unwrap();
        let folder = place.path().join("engines");
        link(engines().folder(), &folder);
        let pages = place.path().join("quintray-pages.exe");
        fs::copy(env!("CARGO_BIN_EXE_quintray-pages"), &pages).unwrap();
        let scratch = place.path().join("scratch");
        fs::create_dir(&scratch).unwrap();
        let engines = Engines::at(folder).with_pages(pages);
        let mut work = Workplace::with(engines.clone());
        work.engines = engines.with_scratch(scratch);
        Home { place, work }
    }
}

#[test]
fn photos_videos_and_pdfs() {
    let Home {
        place: _place,
        work,
    } = Home::new();
    for (name, to) in [
        ("photo.heic", Format::Jpg),
        ("clip.avi", Format::Mp4),
        ("tone.wav", Format::Mp3),
    ] {
        work.convert(&fixture(name), to).unwrap();
    }
    let inputs = vec![fixture("notes.pdf"), fixture("scan.pdf")];
    let folder = work.folder().to_owned();
    let leaves = None;
    work.run(&Arrange {
        inputs,
        leaves,
        folder,
    })
    .unwrap();
}

#[test]
fn scans_also_in_a_language_that_a_person_has_added() {
    let Home { place, work } = Home::new();
    let own = place.path().join("languages");
    fs::create_dir(&own).unwrap();
    let english = work.engines.path(Engine::Tesseract);
    let english = english.with_file_name("tessdata").join("eng.traineddata");
    fs::copy(english, own.join("lat.traineddata")).unwrap();
    for (language, input) in [
        ("eng", "page-photo.jpg"),
        ("eng", "scan.pdf"),
        ("lat", "scan.pdf"),
    ] {
        let done = work.run(&Scan {
            inputs: vec![fixture(input)],
            languages: vec![language.into()],
            own_languages: Some(own.clone()),
            to: ScanTo::Text,
            folder: work.folder().to_owned(),
        });
        let plain = done.unwrap().reading.unwrap().plain();
        assert!(plain.split_whitespace().count() > 20, "{language}: {plain}");
    }
}
