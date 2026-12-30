//! Joining, splitting, ordering and turning pages.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::ffi::OsString;
use std::fs;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};

use common::{Workplace, engines, fixture, qpdf};
use quintray_core::convert::{Done, Problem, Stage};
use quintray_core::pages::{Arrange, Leaf, Parts, Split};
use quintray_core::pdf::{self, Depth, Pdf};
use quintray_core::process::Cancel;

fn look(path: &Path) -> Pdf {
    pdf::look(
        &engines(),
        path,
        Depth::Whole,
        &Cancel::default(),
        &mut |_| {},
    )
    .unwrap()
}

/// The first line of every page.
fn titles(path: &Path) -> Vec<String> {
    let pages = look(path).pages;
    let first = |text: &str| text.lines().next().unwrap_or_default().trim().to_owned();
    pages.iter().map(|page| first(&page.text)).collect()
}

fn join(work: &Workplace, inputs: &[PathBuf], leaves: Option<Vec<Leaf>>) -> Result<Done, Problem> {
    work.run(&Arrange {
        inputs: inputs.to_vec(),
        leaves,
        folder: work.folder().to_owned(),
    })
}

fn split(work: &Workplace, input: &Path, parts: Parts) -> Result<Done, Problem> {
    work.run(&Split {
        input: input.to_owned(),
        parts,
        folder: work.folder().to_owned(),
    })
}

fn leaf(file: usize, page: usize, turn: u16) -> Leaf {
    Leaf { file, page, turn }
}

fn names(folder: &Path) -> Vec<String> {
    let files = fs::read_dir(folder).unwrap();
    let mut names: Vec<_> = files
        .map(|file| file.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[test]
fn files_are_joined_in_this_order() {
    let work = Workplace::new();
    let inputs = ["notes.pdf", "bangla.pdf", "turned.pdf"].map(fixture);
    let done = join(&work, &inputs, None).unwrap();
    assert_eq!(done.path, work.folder().join("notes and 2 more.pdf"));
    assert_eq!(done.proof, "7 pages compared with the originals.");
    assert!(done.notes.is_empty(), "{:?}", done.notes);
    let titles = titles(&done.path);
    assert_eq!(titles[0], "Operating systems, week three");
    assert_eq!(titles[4..], ["Page One", "Page Two", "Page Three"]);
}

#[test]
fn pages_are_ordered_turned_left_out_and_used_twice() {
    let work = Workplace::new();
    let inputs = ["turned.pdf", "notes.pdf"].map(fixture);
    let leaves = vec![
        leaf(1, 2, 0),
        leaf(0, 2, 90),
        // Stored on its side already. This turn puts it upright.
        leaf(0, 1, 270),
        leaf(0, 0, 180),
        leaf(1, 2, 0),
    ];
    let done = join(&work, &inputs, Some(leaves)).unwrap();
    let hoped = [
        "Memory in pages",
        "Page Three",
        "Page Two",
        "Page One",
        "Memory in pages",
    ];
    // PDFium reads the letters of a page that lies upside down from its other end.
    let letters = |title: &str| {
        let mut letters: Vec<_> = title.chars().collect();
        letters.sort_unstable();
        letters
    };
    let found: Vec<_> = titles(&done.path).iter().map(|t| letters(t)).collect();
    assert_eq!(found, hoped.map(letters));
    let new = look(&done.path);
    let turns: Vec<_> = new.pages.iter().map(|page| page.turn).collect();
    assert_eq!(turns, [0, 90, 0, 180, 0]);
}

#[test]
fn one_file_gets_a_new_order_and_keeps_its_name_in_front() {
    let work = Workplace::new();
    let leaves = vec![leaf(0, 2, 0), leaf(0, 0, 0)];
    let done = join(&work, &[fixture("notes.pdf")], Some(leaves)).unwrap();
    assert_eq!(done.path, work.folder().join("notes edited.pdf"));
    assert_eq!(look(&done.path).count, 2);
}

#[test]
fn links_and_words_stay_real() {
    let work = Workplace::new();
    let input = fixture("bangla.pdf");
    let done = join(&work, &[input.clone(), input.clone()], None).unwrap();
    let (new, old) = (look(&done.path), look(&input));
    assert_eq!(new.pages[1].text, old.pages[0].text);
}

#[test]
fn a_file_is_cut_into_single_pages() {
    let work = Workplace::new();
    let done = split(&work, &fixture("notes.pdf"), Parts::Every(1)).unwrap();
    assert_eq!(done.path, work.folder().join("notes in parts"));
    assert_eq!(done.proof, "3 parts, 3 pages compared with the original.");
    let hoped = ["notes page 1.pdf", "notes page 2.pdf", "notes page 3.pdf"];
    assert_eq!(names(&done.path), hoped);
    assert_eq!(titles(&done.path.join(hoped[2])), ["Memory in pages"]);
}

#[test]
fn a_file_is_cut_where_the_person_says() {
    let work = Workplace::new();
    let (notes, twelve) = (fixture("notes.pdf"), work.input("long.pdf", b""));
    let (notes, long) = (notes.to_str().unwrap(), twelve.to_str().unwrap());
    qpdf(&[notes, "--pages", notes, notes, notes, notes, "--", long]);
    let done = split(&work, &twelve, Parts::Every(5)).unwrap();
    let hoped = [
        "long pages 01-05.pdf",
        "long pages 06-10.pdf",
        "long pages 11-12.pdf",
    ];
    assert_eq!(names(&done.path), hoped);

    let ranges = Parts::Ranges(vec![(0, 0), (2, 4), (2, 2)]);
    let done = split(&work, &twelve, ranges).unwrap();
    assert_eq!(done.path, work.folder().join("long in parts (2)"));
    let hoped = [
        "long page 01.pdf",
        "long page 03.pdf",
        "long pages 03-05.pdf",
    ];
    assert_eq!(names(&done.path), hoped);
}

#[test]
fn what_a_person_should_know_is_said() {
    let work = Workplace::new();
    let inputs = ["signed.pdf", "repairable.pdf"].map(fixture);
    let done = join(&work, &inputs, None).unwrap();
    assert_eq!(
        done.notes,
        [
            "signed.pdf is signed. The signature counts only in the original.",
            "The original had a small fault. It is repaired in the new file.",
        ]
    );
    let done = split(&work, &fixture("signed.pdf"), Parts::Every(1)).unwrap();
    assert_eq!(done.notes.len(), 1);
}

#[test]
fn a_file_that_cannot_be_used_is_named() {
    let work = Workplace::new();
    let notes = fixture("notes.pdf");
    let whole = fs::read(&notes).unwrap();
    let cut = work.input("cut.pdf", &whole[..whole.len() / 3]);
    let empty = work.input("empty.pdf", b"");
    for (bad, hoped) in [
        (
            fixture("locked.pdf"),
            "locked.pdf: This PDF needs a password. Save a copy without one, and bring that.",
        ),
        (
            fixture("guarded.pdf"),
            "guarded.pdf: The owner of this PDF does not allow that.",
        ),
        (empty, "empty.pdf: This file is empty."),
        (cut, "cut.pdf: This file is damaged or cut off."),
        (
            fixture("photo.jpg"),
            "photo.jpg: Quintray does not know this kind of file.",
        ),
    ] {
        let problem = join(&work, &[notes.clone(), bad.clone()], None).unwrap_err();
        assert_eq!(problem.to_string(), hoped);
        // Alone it needs no name.
        let alone = split(&work, &bad, Parts::Every(1)).unwrap_err();
        assert!(hoped.ends_with(&alone.to_string()), "{alone}");
    }
    let nothing = join(&work, std::slice::from_ref(&notes), Some(vec![])).unwrap_err();
    assert_eq!(nothing.to_string(), "Choose at least one page.");
    let beyond = join(
        &work,
        std::slice::from_ref(&notes),
        Some(vec![leaf(0, 3, 0)]),
    )
    .unwrap_err();
    assert_eq!(beyond.to_string(), "This PDF does not have that page.");
    assert!(split(&work, &notes, Parts::Ranges(vec![(1, 3)])).is_err());
    assert_eq!(work.files(), Vec::<PathBuf>::new());
}

#[test]
fn odd_names_and_long_paths_work() {
    let work = Workplace::new();
    let whole = fs::read(fixture("notes.pdf")).unwrap();
    let mut deep = work.folder().to_owned();
    while deep.as_os_str().len() < 300 {
        deep.push("a folder with a rather long name, as people have them");
    }
    fs::create_dir_all(&deep).unwrap();
    for name in [
        "নোট খাতা 📓.pdf",
        "@list.pdf",
        "--empty.pdf",
        "a, b & c %d.pdf",
        "z.pdf",
    ] {
        let input = deep.join(name);
        fs::write(&input, &whole).unwrap();
        let done = work.run(&Arrange {
            inputs: vec![input.clone(), input.clone()],
            leaves: None,
            folder: deep.clone(),
        });
        assert_eq!(look(&done.unwrap().path).count, 6, "{name}");
        let done = work.run(&Split {
            input: input.clone(),
            parts: Parts::Every(2),
            folder: deep.clone(),
        });
        assert_eq!(names(&done.unwrap().path).len(), 2, "{name}");
    }
    let long = work.input(&format!("{}.pdf", "খাতা".repeat(60)), &whole);
    let done = split(&work, &long, Parts::Every(1)).unwrap();
    for name in names(&done.path) {
        assert!(name.encode_utf16().count() <= 255 && name.ends_with(".pdf"));
    }
}

/// Windows allows half a letter in a name. qpdf cannot be told such a name.
#[test]
fn a_name_with_half_a_letter_is_refused_in_words() {
    let work = Workplace::new();
    let mut name: Vec<u16> = "half .pdf".encode_utf16().collect();
    name.insert(4, 0xd83d);
    let input = work.folder().join(OsString::from_wide(&name));
    fs::copy(fixture("notes.pdf"), &input).unwrap();
    let problem = split(&work, &input, Parts::Every(1)).unwrap_err();
    assert_eq!(
        problem.to_string(),
        "The name of this file has broken letters. Rename it first."
    );
    assert_eq!(work.files(), [input]);
}

#[test]
fn a_cancel_leaves_nothing_whenever_it_comes() {
    let work = Workplace::new();
    let inputs = vec![fixture("notes.pdf"); 3];
    for stop_at in 0..6 {
        let cancel = Cancel::default();
        let mut stages = 0;
        let task = Split {
            input: inputs[0].clone(),
            parts: Parts::Every(1),
            folder: work.folder().to_owned(),
        };
        let result = work.run_until(&task, &cancel, &mut |_: Stage| {
            if stages == stop_at {
                cancel.cancel();
            }
            stages += 1;
        });
        assert!(
            matches!(result, Err(Problem::Cancelled)),
            "{stop_at}: {result:?}"
        );
        assert_eq!(work.files(), Vec::<PathBuf>::new(), "{stop_at}");
    }
}
