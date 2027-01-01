//! Cards are the work of a person. None may ever be lost.
#![allow(clippy::unwrap_used, reason = "test code")]

use std::fs;
use std::path::Path;
use std::process::Command;

use chrono::{DateTime, Duration, FixedOffset};
use quintray_core::find::source::Source;
use quintray_core::study::cards::{Card, Error, Notice, Study, Typed, Words};

type Now = DateTime<FixedOffset>;

fn now() -> Now {
    "2027-01-11T18:00:00+01:00".parse().unwrap()
}

fn words(front: &str, back: &str) -> Words {
    Words {
        front: front.into(),
        back: back.into(),
        ..Words::default()
    }
}

fn open(data: &Path) -> Study {
    let study = Study::open(data, now()).unwrap();
    assert_eq!(study.notice(), None);
    study
}

fn fronts(study: &Study) -> Vec<String> {
    let all = study.list("", 0, 100).unwrap().cards;
    all.into_iter().map(|card| card.words.front).collect()
}

#[test]
fn a_card_is_there_after_quintray_was_closed() {
    let data = tempfile::tempdir().unwrap();
    let card = Card {
        words: Words {
            front: "What is a deadlock?\nName the four conditions.".into(),
            back: "মিউচুয়াল এক্সক্লুশন, hold & wait,\tno preemption, circular wait".into(),
            working: "Each one alone does no harm.".into(),
            tags: vec!["os".into(), "exam::week-5".into()],
            typed: Some(Typed::Text),
        },
        source: Some(Source {
            path: "D:/Notes/lecture-04.pdf".into(),
            place: quintray_core::find::index::Place::Page(18),
            hash: Some([7; 32]),
            asked: "deadlock".into(),
        }),
        id: 0,
    };
    let study = open(data.path());
    let id = study.add(&card.words, card.source.as_ref(), now()).unwrap();
    drop(study);

    let study = open(data.path());
    assert_eq!(study.card(id).unwrap(), Some(Card { id, ..card }));
    assert_eq!(study.card(id + 1).unwrap(), None);
}

#[test]
fn a_card_is_changed_deleted_and_brought_back() {
    let data = tempfile::tempdir().unwrap();
    let study = open(data.path());
    let a = study.add(&words("a", "1"), None, now()).unwrap();
    let b = study.add(&words("b", "2"), None, now()).unwrap();
    study.change(a, &words("a, better", "1")).unwrap();
    study.delete(b, now()).unwrap();
    assert_eq!(fronts(&study), ["a, better"]);
    assert_eq!(study.card(b).unwrap(), None);
    study.bring_back(b).unwrap();
    assert_eq!(fronts(&study), ["b", "a, better"], "the newest comes first");
    assert!(matches!(
        study.change(99, &words("x", "y")),
        Err(Error::Gone)
    ));
    assert!(matches!(study.delete(99, now()), Err(Error::Gone)));
}

#[test]
fn a_deleted_card_stays_for_a_month() {
    let data = tempfile::tempdir().unwrap();
    let study = open(data.path());
    let id = study.add(&words("a", "1"), None, now()).unwrap();
    study.delete(id, now()).unwrap();
    drop(study);
    let study = Study::open(data.path(), now() + Duration::days(29)).unwrap();
    study.bring_back(id).unwrap();
    study.delete(id, now()).unwrap();
    drop(study);
    let study = Study::open(data.path(), now() + Duration::days(31)).unwrap();
    assert!(matches!(study.bring_back(id), Err(Error::Gone)));
}

#[test]
fn a_card_needs_a_question_and_an_answer() {
    let data = tempfile::tempdir().unwrap();
    let study = open(data.path());
    let add = |front: &str, back: &str| study.add(&words(front, back), None, now());
    assert!(matches!(add(" \n", "x"), Err(Error::NoQuestion)));
    assert!(matches!(add("x", "\u{200b}\t"), Err(Error::NoAnswer)));
    assert!(matches!(add("x", &"y".repeat(10_001)), Err(Error::TooLong)));
    // What nobody sees is not kept.
    let id = add(" a\u{202e}b\u{0}\r\nc ", "x").unwrap();
    assert_eq!(study.card(id).unwrap().unwrap().words.front, "ab\nc");
}

#[test]
fn tags_are_single_words_and_stand_there_once() {
    let data = tempfile::tempdir().unwrap();
    let study = open(data.path());
    let given = Words {
        tags: vec![
            "Net works".into(),
            " os ".into(),
            "OS".into(),
            String::new(),
        ],
        ..words("a", "b")
    };
    let id = study.add(&given, None, now()).unwrap();
    let tags = study.card(id).unwrap().unwrap().words.tags;
    assert_eq!(tags, ["Net", "works", "os"]);
    assert_eq!(study.tags().unwrap(), ["Net", "os", "works"]);
}

#[test]
fn cards_are_looked_for_by_any_of_their_words() {
    let data = tempfile::tempdir().unwrap();
    let study = open(data.path());
    for (front, back, tag) in [
        ("What is a Semaphore?", "a counter", "os"),
        ("ব্যাংকার অ্যালগরিদম কী?", "a safe state", "os"),
        ("What is a port?", "a number", "networks"),
    ] {
        let words = Words {
            tags: vec![tag.into()],
            ..words(front, back)
        };
        study.add(&words, None, now()).unwrap();
    }
    let look = |asked: &str| {
        let found = study.list(asked, 0, 10).unwrap();
        assert_eq!(found.cards.len(), found.count as usize);
        assert_eq!(found.all, 3);
        found.count
    };
    assert_eq!(look("semaphore"), 1);
    assert_eq!(look("COUNTER what"), 1, "all words, in any order");
    assert_eq!(look("ব্যাংকার"), 1);
    assert_eq!(look("networks"), 1);
    assert_eq!(look("os"), 2);
    assert_eq!(look("%"), 0);
    assert_eq!(look(" "), 3);
    let second = study.list("", 1, 1).unwrap();
    assert_eq!((second.count, second.cards.len()), (3, 1));
    assert_eq!(second.cards[0].words.front, "ব্যাংকার অ্যালগরিদম কী?");
}

/// The other half of the next test. It runs in its own process, which ends without a goodbye.
#[test]
#[ignore = "started by another test"]
fn ends_in_the_middle() {
    let data = std::env::var("QUINTRAY_TEST_DATA").unwrap();
    let study = open(Path::new(&data));
    for n in 0..1_000_000 {
        study
            .add(&words(&format!("card {n}"), "x"), None, now())
            .unwrap();
        // Only what is promised is printed.
        println!("kept {n}");
    }
}

#[test]
fn a_crash_loses_no_card_that_was_kept() {
    use std::io::{BufRead as _, BufReader};
    let data = tempfile::tempdir().unwrap();
    let mut other = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "ends_in_the_middle", "--ignored", "--nocapture"])
        .env("QUINTRAY_TEST_DATA", data.path())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut said = BufReader::new(other.stdout.take().unwrap()).lines();
    let mut kept = 0;
    for line in &mut said {
        if line.unwrap().starts_with("kept ") {
            kept += 1;
        }
        if kept == 40 {
            break;
        }
    }
    other.kill().unwrap();
    other.wait().unwrap();
    kept += said
        .filter(|line| line.as_ref().is_ok_and(|line| line.starts_with("kept ")))
        .count();
    let study = open(data.path());
    let there = study.list("", 0, 1).unwrap().all as usize;
    assert!((kept..=kept + 1).contains(&there), "{there} of {kept}");
}

#[test]
fn a_copy_is_kept_before_another_version_opens_the_cards() {
    let data = tempfile::tempdir().unwrap();
    let study = open(data.path());
    study.add(&words("a", "1"), None, now()).unwrap();
    drop(study);
    let db = rusqlite::Connection::open(data.path().join("study.db")).unwrap();
    db.execute(
        "UPDATE about SET value = '0.4.9' WHERE name = 'version'",
        [],
    )
    .unwrap();
    drop(db);
    let study = open(data.path());
    study.add(&words("b", "2"), None, now()).unwrap();
    drop(study);

    // The copy is a file with cards like any other.
    let copy = data.path().join("study.db.from-0.4.9");
    let other = tempfile::tempdir().unwrap();
    fs::copy(&copy, other.path().join("study.db")).unwrap();
    assert_eq!(fronts(&open(other.path())), ["a"]);
}

#[test]
fn a_file_from_a_newer_quintray_is_left_alone() {
    let data = tempfile::tempdir().unwrap();
    let path = data.path().join("study.db");
    let db = rusqlite::Connection::open(&path).unwrap();
    db.execute_batch("CREATE TABLE new_things (a); PRAGMA user_version = 99;")
        .unwrap();
    drop(db);
    let before = fs::read(&path).unwrap();
    assert!(matches!(Study::open(data.path(), now()), Err(Error::Newer)));
    assert_eq!(before, fs::read(&path).unwrap());
}

#[test]
fn a_damaged_file_is_kept_and_the_last_copy_takes_its_place() {
    let data = tempfile::tempdir().unwrap();
    let study = open(data.path());
    study.add(&words("a", "1"), None, now()).unwrap();
    drop(study);
    // The next day, Quintray makes a copy when it opens them.
    let later = now() + Duration::days(1);
    drop(Study::open(data.path(), later).unwrap());
    let path = data.path().join("study.db");
    for harm in [
        &b"this is no database at all, but long enough to be one"[..],
        &[],
    ] {
        let mut bytes = fs::read(&path).unwrap();
        if harm.is_empty() {
            // Half of the pages are lost.
            let half = bytes.len() / 2;
            bytes[4096..half].fill(0xAA);
        } else {
            bytes = harm.to_vec();
        }
        fs::write(&path, &bytes).unwrap();
        let study = Study::open(data.path(), later).unwrap();
        let Some(Notice::FromCopy { broken }) = study.notice() else {
            unreachable!("{:?}", study.notice())
        };
        assert_eq!(fs::read(broken).unwrap(), bytes, "the damaged file is kept");
        assert_eq!(fronts(&study), ["a"]);
    }
}

#[test]
fn a_damaged_file_without_a_copy_is_kept_too() {
    let data = tempfile::tempdir().unwrap();
    fs::write(data.path().join("study.db"), "nothing that can be read").unwrap();
    let study = Study::open(data.path(), now()).unwrap();
    assert!(matches!(study.notice(), Some(Notice::Empty { broken }) if broken.exists()));
    study.add(&words("a", "1"), None, now()).unwrap();
    assert_eq!(fronts(&study), ["a"]);
}

#[test]
fn two_programs_can_write_cards_at_the_same_time() {
    let data = tempfile::tempdir().unwrap();
    let both = [open(data.path()), open(data.path())];
    std::thread::scope(|scope| {
        for study in &both {
            scope.spawn(move || {
                for n in 0..50 {
                    study
                        .add(&words(&format!("card {n}"), "x"), None, now())
                        .unwrap();
                }
            });
        }
    });
    assert_eq!(both[0].list("", 0, 1).unwrap().all, 100);
}
