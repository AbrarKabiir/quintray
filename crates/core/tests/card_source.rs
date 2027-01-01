//! A card knows the page that it came from, also when the file has moved.
#![allow(clippy::unwrap_used, reason = "test code")]

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use chrono::{DateTime, FixedOffset};
use common::engines;
use common::library::pdf_of;
use quintray_core::find::index::Place;
use quintray_core::find::library::Library;
use quintray_core::find::photo::Eyes;
use quintray_core::find::source::{Source, Whereabouts};
use quintray_core::process::Cancel;
use quintray_core::study::cards::{Study, Words};
use tempfile::TempDir;

fn now() -> DateTime<FixedOffset> {
    "2027-01-11T18:00:00+01:00".parse().unwrap()
}

/// One line on each page.
fn pdf(pages: &[&str]) -> Vec<u8> {
    let pages: Vec<_> = pages.iter().map(|line| vec![(*line).to_owned()]).collect();
    pdf_of(&pages)
}

struct Desk {
    person: TempDir,
    data: TempDir,
    library: Library,
}

impl Desk {
    fn new() -> Self {
        let data = tempfile::tempdir().unwrap();
        let desk = Desk {
            person: tempfile::tempdir().unwrap(),
            library: Library::open(data.path()).unwrap(),
            data,
        };
        let pages = ["Nothing here", "Deadlock needs four conditions", "The end"];
        fs::write(desk.at("lecture-04.pdf"), pdf(&pages)).unwrap();
        fs::write(desk.at("notes.txt"), "A semaphore counts.").unwrap();
        fs::create_dir(desk.at("week 4")).unwrap();
        desk.library.add(desk.person.path()).unwrap();
        desk.look();
        desk
    }

    fn at(&self, name: &str) -> PathBuf {
        self.person.path().join(name)
    }

    fn look(&self) {
        self.library
            .catch_up(
                &engines(),
                &Eyes {
                    languages: Vec::new(),
                    own_languages: None,
                },
                &Cancel::default(),
                &mut |_| {},
            )
            .unwrap();
    }

    /// The source of the best result, as a card keeps it.
    fn source(&self, asked: &str) -> Source {
        let hit = self.library.search(asked, 1).unwrap().hits.remove(0);
        self.library.source(&hit.path, &hit.place, asked).unwrap()
    }

    fn look_for(&self, source: &Source) -> Whereabouts {
        self.library.look_for(source).unwrap()
    }
}

fn moved(path: impl AsRef<Path>) -> Whereabouts {
    Whereabouts::Moved(path.as_ref().to_owned())
}

#[test]
fn the_link_of_a_card_leads_to_the_page() {
    let desk = Desk::new();
    let source = desk.source("deadlock");
    assert_eq!(source.path, desk.at("lecture-04.pdf"));
    assert_eq!(source.place, Place::Page(2));
    assert!(source.hash.is_some());
    let study = Study::open(desk.data.path(), now()).unwrap();
    let words = Words {
        front: "What does a deadlock need?".into(),
        back: "four conditions".into(),
        ..Words::default()
    };
    let id = study.add(&words, Some(&source), now()).unwrap();
    let kept = study.card(id).unwrap().unwrap().source.unwrap();
    assert_eq!(kept, source);
    assert_eq!(desk.look_for(&kept), Whereabouts::Here);
    let seen = desk.library.see(&kept.path, &kept.place, &kept.asked);
    assert!(seen.unwrap().unwrap().parts.iter().any(|part| part.marked));
}

#[test]
fn a_file_that_has_moved_is_found_by_what_is_in_it() {
    let desk = Desk::new();
    let source = desk.source("deadlock");
    let new = desk.at("week 4/OS lecture.pdf");
    fs::rename(&source.path, &new).unwrap();
    // The index has not heard of it yet.
    assert_eq!(desk.look_for(&source), Whereabouts::Gone);
    desk.look();
    assert_eq!(desk.look_for(&source), moved(&new));

    // The card remembers the new place, so it stays right when the folder is not searched any more.
    let study = Study::open(desk.data.path(), now()).unwrap();
    let words = Words {
        front: "a".into(),
        back: "b".into(),
        ..Words::default()
    };
    let id = study.add(&words, Some(&source), now()).unwrap();
    study.follow(id, &new).unwrap();
    desk.library.forget().unwrap();
    let kept = study.card(id).unwrap().unwrap().source.unwrap();
    assert_eq!(kept.path, new);
    assert_eq!(desk.look_for(&kept), Whereabouts::Here);
    // Nobody moves a card that has no source.
    let id = study.add(&words, None, now()).unwrap();
    assert!(study.follow(id, &new).is_err());
}

#[test]
fn another_file_with_the_old_name_is_not_taken_for_it() {
    let desk = Desk::new();
    let source = desk.source("deadlock");
    let new = desk.at("week 4/lecture-04.pdf");
    fs::rename(&source.path, &new).unwrap();
    fs::write(&source.path, pdf(&["Something else"])).unwrap();
    desk.look();
    assert_eq!(desk.look_for(&source), moved(&new));
}

#[test]
fn a_file_that_was_changed_is_still_the_file() {
    let desk = Desk::new();
    let source = desk.source("semaphore");
    fs::write(&source.path, "A semaphore counts, and a mutex does not.").unwrap();
    desk.look();
    assert_eq!(desk.look_for(&source), Whereabouts::Changed);
    // Changed and moved: only its name is left. One file with that name is good enough, two are not.
    let new = desk.at("week 4/notes.txt");
    fs::rename(&source.path, &new).unwrap();
    desk.look();
    assert_eq!(desk.look_for(&source), moved(&new));
    fs::create_dir(desk.at("week 5")).unwrap();
    fs::write(desk.at("week 5/Notes.txt"), "Other notes.").unwrap();
    desk.look();
    assert_eq!(desk.look_for(&source), Whereabouts::Gone);
}

#[test]
fn a_file_that_is_gone_is_called_gone() {
    let desk = Desk::new();
    let source = desk.source("deadlock");
    fs::remove_file(&source.path).unwrap();
    assert_eq!(desk.look_for(&source), Whereabouts::Gone);
    desk.look();
    assert_eq!(desk.look_for(&source), Whereabouts::Gone);
    // The index knows no such file, so there is no link.
    let nothing = desk.library.source(&source.path, &source.place, "deadlock");
    assert_eq!(nothing.unwrap().hash, None);
}
