//! Photos and scans: their words are found too, where somebody has asked for it.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::fs;
use std::path::Path;

use common::{Workplace, engines, fixture, magick, places, read_all};
use quintray_core::convert::Problem;
use quintray_core::find::index::Place;
use quintray_core::find::photo::{Eyes, read_photo, read_scans};
use quintray_core::find::read::{Answer, Found, Skip};
use quintray_core::process::Cancel;

fn eyes(codes: &[&str]) -> Eyes {
    Eyes {
        languages: codes.iter().map(ToString::to_string).collect(),
        own_languages: None,
    }
}

fn hash_of(path: &Path) -> [u8; 32] {
    match read_all(&[path.to_owned()]).remove(0) {
        Answer::Photo(hash) => hash,
        other => panic!("{path:?}: {other:?}"),
    }
}

#[test]
fn a_photo_is_noticed_and_not_opened() {
    for name in ["photo.jpg", "photo.heic", "photo.png", "page-photo.jpg"] {
        hash_of(&fixture(name));
    }
}

#[test]
fn the_words_on_a_photo_of_a_page_are_found() {
    let photo = fixture("page-photo.jpg");
    let before = fs::read(&photo).unwrap();
    let work = Workplace::new();
    let pieces = read_photo(&work.engines, &photo, &eyes(&["eng"]), &Cancel::default()).unwrap();
    assert!(before == fs::read(&photo).unwrap());
    let found = Found {
        hash: hash_of(&photo),
        pieces: pieces.unwrap(),
        scans: Vec::new(),
        day_or_month: false,
    };
    assert_eq!(places(&found, "shortest path"), [Place::Whole]);
    // Tesseract is not sure of this one.
    assert_eq!(places(&found, "circle"), [Place::Whole]);
    assert_eq!(places(&found, "elephant"), []);
}

#[test]
fn the_pages_of_a_scan_keep_their_numbers() {
    let work = Workplace::new();
    let scan = fixture("scan.pdf");
    let read = |pages: &[u32]| {
        let mut pieces = Vec::new();
        let mut on_piece = |piece| pieces.push(piece);
        let eyes = eyes(&["eng", "ben"]);
        read_scans(
            &work.engines,
            &scan,
            pages,
            &eyes,
            &Cancel::default(),
            &mut on_piece,
        )
        .unwrap();
        Found {
            hash: [0; 32],
            pieces,
            scans: Vec::new(),
            day_or_month: false,
        }
    };
    let both = read(&[1, 2]);
    assert_eq!(places(&both, "shortest path"), [Place::Page(1)]);
    assert_eq!(places(&both, "সকালে বই"), [Place::Page(2)]);
    assert_eq!(places(&both, "the last line"), [Place::Page(2)]);
    // Only the pages that were asked for.
    assert_eq!(places(&read(&[2]), "shortest"), []);
}

#[test]
fn a_picture_without_words_has_none() {
    let folder = tempfile::tempdir().unwrap();
    let engines = engines();
    let icon = folder.path().join("icon.png");
    let small = magick(
        &["jpg:-", "-resize", "64x64", "png:-"],
        &fixture("page-photo.jpg"),
    );
    fs::write(&icon, small).unwrap();
    for path in [fixture("photo.jpg"), icon] {
        let said = read_photo(&engines, &path, &eyes(&["eng"]), &Cancel::default()).unwrap();
        assert_eq!(said, Err(Skip::NoWords), "{path:?}");
    }
}

#[test]
fn a_damaged_photo_does_not_stop_the_others_but_a_missing_language_does() {
    let folder = tempfile::tempdir().unwrap();
    let half = folder.path().join("half.jpg");
    let whole = fs::read(fixture("page-photo.jpg")).unwrap();
    fs::write(&half, &whole[..200]).unwrap();
    let engines = engines();
    let cancel = Cancel::default();
    let said = read_photo(&engines, &half, &eyes(&["eng"]), &cancel).unwrap();
    assert!(matches!(said, Err(Skip::Damaged(_))), "{said:?}");
    let photo = fixture("page-photo.jpg");
    let said = read_photo(&engines, &photo, &eyes(&["xyz"]), &cancel);
    assert!(matches!(said, Err(Problem::NoLanguage(_))), "{said:?}");
    cancel.cancel();
    let said = read_photo(&engines, &photo, &eyes(&["eng"]), &cancel);
    assert!(matches!(said, Err(Problem::Cancelled)), "{said:?}");
}
