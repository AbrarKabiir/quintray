//! What is written into the index is found again, in every way a person may ask for it.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::thread;

use quintray_core::find::index::{Index, Known, Note, Piece, Place, Results};
use tempfile::TempDir;

struct Shelf {
    data: TempDir,
    index: Index,
}

impl Shelf {
    fn new() -> Self {
        let data = tempfile::tempdir().unwrap();
        let index = Index::open(data.path()).unwrap();
        Shelf { data, index }
    }

    fn put(&self, path: &str, pieces: &[(Place, &str)]) {
        let pieces: Vec<Piece> = pieces
            .iter()
            .map(|(place, text)| Piece {
                place: place.clone(),
                text: (*text).to_owned(),
            })
            .collect();
        self.index.put(&known(path), &pieces).unwrap();
    }

    fn page(&self, path: &str, text: &str) {
        self.put(path, &[(Place::Page(1), text)]);
    }

    fn names(&self, asked: &str) -> Vec<String> {
        names(&self.index.search(asked, 50).unwrap())
    }
}

fn known(path: &str) -> Known {
    Known {
        root: 1,
        path: PathBuf::from(path),
        bytes: 100,
        changed: 1_767_000_000,
        hash: Some([7; 32]),
        note: Note::default(),
    }
}

fn names(results: &Results) -> Vec<String> {
    results
        .hits
        .iter()
        .map(|hit| hit.path.file_name().unwrap().to_string_lossy().into_owned())
        .collect()
}

#[test]
fn words_are_found_whatever_their_case_and_accents() {
    let shelf = Shelf::new();
    shelf.page("a.pdf", "The Banker's Algorithm avoids a deadlock.");
    shelf.page("b.pdf", "Le café de Zürich est fermé.");
    assert_eq!(shelf.names("banker"), ["a.pdf"]);
    assert_eq!(shelf.names("DEADLOCK avoids"), ["a.pdf"]);
    assert_eq!(shelf.names("cafe zurich"), ["b.pdf"]);
    assert_eq!(shelf.names("CAFÉ"), ["b.pdf"]);
    // Every word has to be there.
    assert!(shelf.names("deadlock zurich").is_empty());
}

#[test]
fn bangla_words_stay_whole() {
    let shelf = Shelf::new();
    shelf.page("পাঠ.pdf", "অপারেটিং সিস্টেম কীভাবে মেমোরি ভাগ করে। পৃষ্ঠা ৩৪।");
    shelf.page("other.pdf", "স টেম র ট");
    assert_eq!(shelf.names("সিস্টেম"), ["পাঠ.pdf"]);
    // Half of a word that ends before a vowel sign is only a beginning.
    assert_eq!(shelf.names("মেমো"), ["পাঠ.pdf"]);
    assert_eq!(shelf.names("\"মেমোরি ভাগ\""), ["পাঠ.pdf"]);
    // Numbers in both scripts mean the same.
    assert_eq!(shelf.names("34"), ["পাঠ.pdf"]);
}

#[test]
fn letters_that_can_be_written_in_two_ways_are_the_same() {
    let shelf = Shelf::new();
    // One letter, or a letter and a dot below. Both look alike.
    shelf.page(
        "one.pdf",
        "ব\u{09BE}\u{09DC}\u{09BF} \u{09B8}\u{09AE}\u{09DF}",
    );
    shelf.page(
        "two.pdf",
        "ব\u{09BE}\u{09A1}\u{09BC}\u{09BF} \u{09B8}\u{09AE}\u{09AF}\u{09BC}",
    );
    for asked in ["সম\u{09DF}", "সম\u{09AF}\u{09BC}"] {
        assert_eq!(shelf.names(asked).len(), 2, "{asked}");
    }
    // PDFs often have one sign for "fi", and invisible signs inside of words.
    shelf.page("three.pdf", "The \u{FB01}rst de\u{00AD}\u{FB01}nition");
    assert_eq!(shelf.names("first definition"), ["three.pdf"]);
}

#[test]
fn names_in_code_are_found_whole_and_in_parts() {
    let shelf = Shelf::new();
    shelf.put(
        "memory.c",
        &[(Place::Line(42), "static block *next_fit(size_t size) {")],
    );
    shelf.put("other.c", &[(Place::Line(7), "fit the next one")]);
    assert_eq!(shelf.names("next_fit"), ["memory.c"]);
    assert_eq!(shelf.names("next fit").len(), 2);
    assert_eq!(shelf.names("size_t"), ["memory.c"]);
}

#[test]
fn quotation_marks_ask_for_words_in_this_order() {
    let shelf = Shelf::new();
    shelf.page("a.pdf", "round robin scheduling");
    shelf.page("b.pdf", "scheduling with a robin that is round");
    assert_eq!(shelf.names("\"round robin\""), ["a.pdf"]);
    assert_eq!(shelf.names("“round robin”"), ["a.pdf"]);
    assert_eq!(shelf.names("robin round").len(), 2);
    // While it is written, the second mark is not there yet.
    assert_eq!(shelf.names("\"round rob"), ["a.pdf"]);
}

#[test]
fn the_last_word_may_be_unfinished() {
    let shelf = Shelf::new();
    shelf.page("a.pdf", "preemptive scheduling");
    assert_eq!(shelf.names("sched"), ["a.pdf"]);
    assert_eq!(shelf.names("preemptive sched"), ["a.pdf"]);
    assert!(shelf.names("preem scheduling").is_empty());
    // One letter would find nearly everything.
    assert!(shelf.names("s").is_empty());
}

#[test]
fn nothing_that_is_typed_breaks_it() {
    let shelf = Shelf::new();
    shelf.page("a.pdf", "NOT and OR and NEAR are words here");
    for asked in [
        "",
        " ",
        "\"",
        "\"\"",
        "*",
        "a*b",
        "NEAR(a b, 5)",
        "text:words",
        "^and",
        "- + ( )",
        "'; DROP TABLE files; --",
        "\0",
        "\u{202E}abc",
        "%_",
        &"long ".repeat(5000),
        &"x".repeat(100_000),
    ] {
        shelf.index.search(asked, 50).unwrap();
    }
    assert_eq!(shelf.names("NOT words"), ["a.pdf"]);
    assert_eq!(shelf.names("near OR"), ["a.pdf"]);
}

#[test]
fn the_best_file_comes_first_and_only_once() {
    let shelf = Shelf::new();
    let filler = "many other words about memory and paging ".repeat(30);
    shelf.page("mentions.pdf", &format!("{filler} deadlock {filler}"));
    shelf.put(
        "about.pdf",
        &[
            (
                Place::Page(3),
                "deadlock deadlock and how to avoid a deadlock",
            ),
            (Place::Page(4), &format!("{filler} deadlock")),
            (Place::Page(9), &format!("deadlock {filler}")),
        ],
    );
    let results = shelf.index.search("deadlock", 50).unwrap();
    assert_eq!(names(&results), ["about.pdf", "mentions.pdf"]);
    let best = &results.hits[0];
    assert_eq!(best.place, Place::Page(3));
    let others: Vec<_> = best
        .others
        .iter()
        .map(|other| other.place.clone())
        .collect();
    assert_eq!(others.len(), 2);
    assert!(others.contains(&Place::Page(9)));
}

#[test]
fn a_long_file_full_of_the_word_hides_no_other() {
    let shelf = Shelf::new();
    let line = "deadlock ".repeat(20);
    let log: Vec<_> = (1..=1_500).map(|i| (Place::Line(i), &*line)).collect();
    shelf.put("log.txt", &log);
    let filler = "many other words about memory and paging ".repeat(30);
    for i in 0..5 {
        shelf.page(&format!("lecture {i}.pdf"), &format!("{filler} deadlock"));
    }
    let results = shelf.index.search("deadlock", 50).unwrap();
    assert_eq!(results.hits.len(), 6);
    assert!(!results.more);
    assert_eq!(results.hits[0].others.len(), 20);
    let results = shelf.index.search("deadlock", 3).unwrap();
    assert_eq!((results.hits.len(), results.more), (3, true));
}

#[test]
fn a_file_is_found_by_its_name_too() {
    let shelf = Shelf::new();
    shelf.page("D:/uni/Lab3_CSE321-report.pdf", "Nothing about its name.");
    shelf.page(
        "D:/uni/other.pdf",
        "The report of lab3 for CSE321 is somewhere else.",
    );
    let results = shelf.index.search("cse321 lab3", 50).unwrap();
    assert_eq!(names(&results)[0], "Lab3_CSE321-report.pdf");
    assert_eq!(results.hits[0].place, Place::Name);
    assert_eq!(results.hits.len(), 2);
    // Its folder is not its name.
    assert!(shelf.names("uni").is_empty());
}

#[test]
fn the_words_are_marked_in_their_sentence() {
    let shelf = Shelf::new();
    let before = "Some sentences come first and they are long. ".repeat(10);
    let text = format!("{before}\n\n  The BANKER\u{2019}s   algorithm\tis safe. {before}");
    shelf.page("a.pdf", &text);
    let results = shelf.index.search("banker algo", 50).unwrap();
    let snippet = &results.hits[0].snippet;
    let marked: Vec<_> = snippet
        .iter()
        .filter(|part| part.marked)
        .map(|part| part.text.as_str())
        .collect();
    assert_eq!(marked, ["BANKER", "algorithm"]);
    let whole: String = snippet.iter().map(|part| part.text.as_str()).collect();
    assert!(
        whole.contains("The BANKER\u{2019}s algorithm is safe."),
        "{whole}"
    );
    assert!(whole.starts_with('…') && whole.ends_with('…'), "{whole}");
    assert!(whole.chars().count() < 240, "{whole}");
}

#[test]
fn a_file_that_is_read_again_leaves_nothing_of_the_old_one() {
    let shelf = Shelf::new();
    shelf.page("a.pdf", "giraffe");
    shelf.page("a.pdf", "elephant");
    assert!(shelf.names("giraffe").is_empty());
    assert_eq!(shelf.names("elephant"), ["a.pdf"]);
    shelf.index.remove(Path::new("a.pdf")).unwrap();
    assert!(shelf.names("elephant").is_empty());
    assert!(shelf.names("pdf").is_empty(), "its name is gone too");
}

#[test]
fn it_is_there_again_after_a_restart() {
    let shelf = Shelf::new();
    shelf.page("a.pdf", "elephant");
    let Shelf { data, index } = shelf;
    drop(index);
    let index = Index::open(data.path()).unwrap();
    assert_eq!(names(&index.search("elephant", 50).unwrap()), ["a.pdf"]);
}

#[test]
fn a_damaged_index_is_made_again() {
    let shelf = Shelf::new();
    shelf.page("a.pdf", "elephant");
    let Shelf { data, index } = shelf;
    let file = index.path().to_owned();
    drop(index);
    for damage in [&b"this is no database"[..], &[0; 5000]] {
        fs::write(&file, damage).unwrap();
        let index = Index::open(data.path()).unwrap();
        assert!(names(&index.search("elephant", 50).unwrap()).is_empty());
        index.put(&known("b.pdf"), &[]).unwrap();
        assert_eq!(names(&index.search("b.pdf", 50).unwrap()), ["b.pdf"]);
    }
}

#[test]
fn a_search_does_not_wait_for_the_writer() {
    let shelf = Shelf::new();
    shelf.page("a.pdf", "elephant");
    thread::scope(|scope| {
        scope.spawn(|| {
            for i in 0..200 {
                shelf.page(&format!("{i}.pdf"), &"giraffe lion zebra ".repeat(50));
            }
        });
        for _ in 0..100 {
            assert_eq!(shelf.names("elephant"), ["a.pdf"]);
        }
    });
    assert_eq!(
        shelf.names("zebra").len(),
        50,
        "at most as many as were asked for"
    );
}

/// The window and the command line may both be at work.
#[test]
fn two_writers_wait_for_each_other() {
    let shelf = Shelf::new();
    let other = Index::open(shelf.data.path()).unwrap();
    thread::scope(|scope| {
        scope.spawn(|| {
            for i in 0..200 {
                other.put(&known(&format!("other {i}.pdf")), &[]).unwrap();
            }
        });
        for i in 0..200 {
            shelf.page(&format!("{i}.pdf"), "giraffe");
        }
    });
    assert_eq!(shelf.index.search("giraffe", 500).unwrap().hits.len(), 200);
    assert_eq!(shelf.index.search("other", 500).unwrap().hits.len(), 200);
}

#[test]
fn when_nothing_is_found_it_says_what_there_is_instead() {
    let shelf = Shelf::new();
    shelf.page("a.pdf", "the banker's algorithm");
    shelf.page("b.pdf", "deadlock and starvation, starvation and deadlock");
    let instead = |asked: &str| shelf.index.search(asked, 50).unwrap().instead;
    assert_eq!(
        instead("bankir algorithm").as_deref(),
        Some("banker algorithm")
    );
    assert_eq!(
        instead("starvashun"),
        None,
        "that is too far away for a guess"
    );
    assert_eq!(instead("starvetion").as_deref(), Some("starvation"));
    // Both are there, but never on one page.
    let results = shelf.index.search("banker deadlock", 50).unwrap();
    assert_eq!(results.instead, None);
    assert_eq!(
        results.alone,
        [("banker".to_owned(), 1), ("deadlock".to_owned(), 1)]
    );
    // What is found needs no suggestion.
    assert_eq!(instead("deadlock"), None);
}

#[test]
fn everything_can_be_forgotten() {
    let shelf = Shelf::new();
    shelf.page("a.pdf", &"elephant ".repeat(10_000));
    let file = shelf.index.path().to_owned();
    shelf.index.forget().unwrap();
    assert!(shelf.names("elephant").is_empty());
    for entry in fs::read_dir(file.parent().unwrap()).unwrap() {
        let bytes = fs::read(entry.unwrap().path()).unwrap();
        let found = bytes.windows(8).any(|part| part == b"elephant");
        assert!(!found, "its words are still on the drive");
    }
    // It goes on with an empty one.
    shelf.page("b.pdf", "giraffe");
    assert_eq!(shelf.names("giraffe"), ["b.pdf"]);
}
