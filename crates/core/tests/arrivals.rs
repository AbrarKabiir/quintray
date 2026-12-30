//! What a person drops, chooses or pastes, before anything is converted.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::fs::{self, File};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::fixture;
use quintray_core::arrivals::{Arrival, MOST_FROM_FOLDERS, Paper, Trouble, keep_picture, look};
use quintray_core::formats::{Format, Recognised, recognise};
use quintray_core::office::App;

fn names(arrivals: &[Arrival]) -> Vec<&str> {
    arrivals.iter().map(|a| a.name.as_str()).collect()
}

fn write(folder: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let path = folder.join(name);
    fs::write(&path, bytes).unwrap();
    path
}

#[test]
fn a_file_is_known_by_its_content_and_never_changed() {
    let folder = tempfile::tempdir().unwrap();
    let png = fs::read(fixture("photo.png")).unwrap();
    let path = write(folder.path(), "ছবি 📷.jpg", &png);
    let [found] = &look(std::slice::from_ref(&path))[..] else {
        panic!("one file");
    };
    assert_eq!(found.path, path);
    assert_eq!(found.name, "ছবি 📷.jpg");
    assert_eq!(found.bytes, png.len() as u64);
    assert_eq!(found.format, Some(Format::Png));
    assert_eq!(found.trouble, None);
    assert_eq!(fs::read(&path).unwrap(), png);
}

#[test]
fn what_cannot_be_converted_says_why() {
    let folder = tempfile::tempdir().unwrap();
    let locked = write(folder.path(), "locked.png", b"\x89PNG\r\n\x1a\n");
    let _held = File::options()
        .read(true)
        .share_mode(0)
        .open(&locked)
        .unwrap();
    let found = look(&[
        write(folder.path(), "empty.jpg", b""),
        write(folder.path(), "letter.jpg", b"Dear Sami"),
        folder.path().join("never.jpg"),
        locked,
    ]);
    let troubles: Vec<_> = found.iter().map(|f| f.trouble).collect();
    let hoped = [
        Trouble::Empty,
        Trouble::Unknown,
        Trouble::Gone,
        Trouble::Gone,
    ];
    assert_eq!(troubles, hoped.map(Some));
}

#[test]
fn papers_are_known_too() {
    let folder = tempfile::tempdir().unwrap();
    let old = [0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1];
    let locked: Vec<u8> = "EncryptedPackage"
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    let paths = [
        fixture("notes.pdf"),
        fixture("letter.docx"),
        fixture("marks.xlsx"),
        fixture("slides.pptx"),
        write(folder.path(), "old.doc", &old),
        write(folder.path(), "locked.docx", &[&old[..], &locked].concat()),
        fixture("scan.txt"),
    ];
    let found = look(&paths);
    let papers: Vec<_> = found.iter().map(|f| (f.paper, f.trouble)).collect();
    let paper = |paper| (Some(paper), None);
    let hoped = [
        paper(Paper::Pdf),
        paper(Paper::Office(App::Word)),
        paper(Paper::Office(App::Excel)),
        paper(Paper::Office(App::PowerPoint)),
        (None, Some(Trouble::OldOffice)),
        (None, Some(Trouble::Password)),
        (None, Some(Trouble::Unknown)),
    ];
    assert_eq!(papers, hoped);
    assert!(found.iter().all(|f| f.format.is_none()));
}

#[test]
fn a_folder_brings_the_files_inside_it() {
    let folder = tempfile::tempdir().unwrap();
    let trip = folder.path().join("Trip");
    fs::create_dir_all(trip.join("Day 2")).unwrap();
    fs::create_dir(folder.path().join("Nothing")).unwrap();
    let png = fs::read(fixture("photo.png")).unwrap();
    write(&trip, "b.png", &png);
    write(&trip, "a.png", &png);
    write(&trip.join("Day 2"), "c.png", &png);
    // Windows keeps such files in many photo folders. Nobody wants to hear about them.
    let hidden = write(&trip, "desktop.ini", b"[.ShellClassInfo]");
    let said = Command::new("attrib").args(["+h"]).arg(hidden).status();
    assert!(said.unwrap().success());

    let found = look(&[trip, folder.path().join("Nothing")]);
    assert_eq!(names(&found), ["a.png", "b.png", "Day 2", "Nothing"]);
    let troubles: Vec<_> = found.iter().map(|f| f.trouble).collect();
    let hoped = [None, None, Some(Trouble::Folder), Some(Trouble::Empty)];
    assert_eq!(troubles, hoped);
}

#[test]
fn a_huge_folder_stops_at_the_limit_and_says_so() {
    let folder = tempfile::tempdir().unwrap();
    let png = fs::read(fixture("photo.png")).unwrap();
    for i in 0..MOST_FROM_FOLDERS + 3 {
        write(folder.path(), &format!("{i:04}.png"), &png);
    }
    let found = look(&[folder.path().to_owned()]);
    let (taken, left): (Vec<_>, Vec<_>) = found.iter().partition(|f| f.trouble.is_none());
    assert_eq!(taken.len(), MOST_FROM_FOLDERS);
    assert!(left.iter().all(|f| f.trouble == Some(Trouble::TooMany)));
    assert_eq!(left.len(), 3);
}

#[test]
fn a_copied_picture_becomes_a_file() {
    let folder = tempfile::tempdir().unwrap();
    let pixels = [255, 0, 0, 255, 0, 0, 255, 128];
    let first = keep_picture(folder.path(), 2, 1, &pixels).unwrap();
    let second = keep_picture(folder.path(), 2, 1, &pixels).unwrap();
    assert_ne!(first, second);
    for path in [first, second] {
        assert_eq!(path.file_name().unwrap(), "Pasted picture.png");
        assert!(matches!(
            recognise(&path).unwrap(),
            Recognised::Known {
                format: Format::Png,
                ..
            }
        ));
        let back = image::open(&path).unwrap().to_rgba8();
        assert_eq!((back.width(), back.height()), (2, 1));
        assert_eq!(back.into_raw(), pixels);
    }
    // Fewer pixels than promised is a mistake of another program, not a crash of ours.
    assert!(keep_picture(folder.path(), 3, 3, &pixels).is_err());
}
