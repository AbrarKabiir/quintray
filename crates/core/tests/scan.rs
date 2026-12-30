//! Reading scans and photos of pages.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::{Workplace, each, engines, fixture, magick};
use quintray_core::convert::{Done, Problem, Stage};
use quintray_core::engines::Engine;
use quintray_core::languages::languages;
use quintray_core::process::Cancel;
use quintray_core::scan::{Scan, ScanTo};

fn scan(work: &Workplace, inputs: &[PathBuf], languages: &[&str]) -> Scan {
    Scan {
        inputs: inputs.to_vec(),
        languages: languages.iter().map(ToString::to_string).collect(),
        own_languages: None,
        to: ScanTo::Text,
        folder: work.folder().to_owned(),
    }
}

fn read(work: &Workplace, input: &Path) -> Result<Done, Problem> {
    work.run(&scan(work, &[input.to_owned()], &["eng", "ben"]))
}

/// What stands on the two pages of `scan.pdf`.
fn truth() -> [String; 2] {
    let all = fs::read_to_string(fixture("scan.txt")).unwrap();
    let all = all.replace("\r\n", "\n");
    let (first, second) = all.split_once("\n\n").unwrap();
    [first.to_owned(), second.to_owned()]
}

/// How many letters are wrong, missing or too many, for each hundred. Spaces do not count.
fn wrong(read: &str, truth: &str) -> usize {
    let letters =
        |text: &str| -> Vec<char> { text.chars().filter(|c| !c.is_whitespace()).collect() };
    let (read, truth) = (letters(read), letters(truth));
    let mut costs: Vec<usize> = (0..=truth.len()).collect();
    for (i, a) in read.iter().enumerate() {
        let mut corner = costs[0];
        costs[0] = i + 1;
        for (j, b) in truth.iter().enumerate() {
            let change = corner + usize::from(a != b);
            corner = costs[j + 1];
            costs[j + 1] = change.min(corner + 1).min(costs[j] + 1);
        }
    }
    costs[truth.len()] * 100 / truth.len()
}

#[test]
fn both_pages_of_a_scan_are_read() {
    let work = Workplace::new();
    let done = read(&work, &fixture("scan.pdf")).unwrap();
    assert_eq!(done.path, work.folder().join("scan.txt"));
    assert!(done.proof.starts_with("2 pages read"), "{}", done.proof);
    let reading = done.reading.unwrap();
    let truth = truth();
    assert_eq!(reading.pages.len(), 2);
    let plain = reading.plain();
    assert!(wrong(&plain, &truth.concat()) <= 2, "{plain}");
    let file = fs::read_to_string(&done.path).unwrap();
    assert_eq!(file, reading.marked());
    assert!(
        file.starts_with("[page 1]\r\n\r\nGraphs and trees\r\n"),
        "{file}"
    );
    assert!(file.contains("[page 2]\r\n\r\nআমার খাতা"), "{file}");
    assert!(!plain.contains("[page"), "{plain}");
}

/// Crooked, on a dark table, with a shadow. And then the same photo however it was held.
#[test]
fn a_photo_is_read_whichever_way_it_was_held() {
    let truth = &truth()[0];
    each(&["0", "90", "180", "270"], |turn| {
        let work = Workplace::new();
        let photo = magick(
            &["jpg:-", "-rotate", turn, "jpg:-"],
            &fixture("page-photo.jpg"),
        );
        let photo = work.input("photo.jpg", &photo);
        let done = read(&work, &photo).unwrap();
        let plain = done.reading.unwrap().plain();
        assert!(wrong(&plain, truth) <= 3, "{turn}: {plain}");
        assert_eq!(done.path, work.folder().join("photo.txt"));
    });
}

#[test]
fn unclear_words_are_marked_in_the_file_and_not_in_the_text() {
    let work = Workplace::new();
    let blurred = magick(
        &["jpg:-", "-resize", "55%", "-blur", "0x2.6", "png:-"],
        &fixture("page-photo.jpg"),
    );
    let done = read(&work, &work.input("blurred.png", &blurred)).unwrap();
    let reading = done.reading.unwrap();
    let file = fs::read_to_string(&done.path).unwrap();
    let marks = file.matches("(?)").count();
    let all = reading.pages[0].lines.iter().flat_map(|line| &line.words);
    assert!(marks > 0, "{file}");
    assert_eq!(marks, all.filter(|word| word.unclear()).count());
    assert!(!reading.plain().contains("(?)"));
    assert!(
        done.proof.contains(&format!(". {marks} of ")),
        "{}",
        done.proof
    );
    assert!(done.notes[0].contains("(?)"), "{:?}", done.notes);
}

#[test]
fn a_page_without_words_is_no_success() {
    let work = Workplace::new();
    let white = magick(
        &["jpg:-", "-fill", "white", "-colorize", "100", "png:-"],
        &fixture("page-photo.jpg"),
    );
    let white = work.input("white.png", &white);
    let problem = read(&work, &white).unwrap_err();
    assert_eq!(
        problem.to_string(),
        "No printed words were found. Quintray cannot read handwriting."
    );
    assert_eq!(work.files(), Vec::<PathBuf>::new());

    // Between other pages it is only worth a note.
    let inputs = [fixture("page-photo.jpg"), white];
    let done = work.run(&scan(&work, &inputs, &["eng"])).unwrap();
    let note = "Nothing was found on page 2.".to_owned();
    assert!(done.notes.contains(&note), "{:?}", done.notes);
    assert_eq!(done.path, work.folder().join("page-photo and 1 more.txt"));
}

#[test]
fn a_person_can_add_a_language() {
    let work = Workplace::new();
    let codes = |own| -> Vec<_> {
        let all = languages(&engines(), own);
        all.into_iter().map(|one| (one.name, one.code)).collect()
    };
    let ours = [("Bangla", "ben"), ("English", "eng")].map(|(a, b)| (a.to_owned(), b.to_owned()));
    assert_eq!(codes(None), ours);

    let own = tempfile::tempdir().unwrap();
    let built_in = engines().path(Engine::Tesseract);
    let english = built_in.with_file_name("tessdata").join("eng.traineddata");
    fs::copy(english, own.path().join("lat.traineddata")).unwrap();
    // A name that would be two languages for Tesseract, and a file that is none.
    fs::write(own.path().join("a+b.traineddata"), "").unwrap();
    fs::write(own.path().join("notes.txt"), "").unwrap();
    let all = codes(Some(own.path()));
    assert_eq!(all.len(), 3, "{all:?}");
    assert_eq!(all[2], ("Latin".to_owned(), "lat".to_owned()));

    let mut job = scan(&work, &[fixture("page-photo.jpg")], &["lat", "ben"]);
    let problem = work.run(&job).unwrap_err();
    assert_eq!(
        problem.to_string(),
        "The file for reading Latin is missing."
    );
    job.own_languages = Some(own.path().to_owned());
    let plain = work.run(&job).unwrap().reading.unwrap().plain();
    assert!(wrong(&plain, &truth()[0]) <= 3, "{plain}");

    job.languages = vec!["../eng".into()];
    assert!(work.run(&job).is_err());
}

#[test]
fn what_cannot_be_read_is_named() {
    let work = Workplace::new();
    let whole = fs::read(fixture("page-photo.jpg")).unwrap();
    let half = work.input("half.jpg", &whole[..whole.len() / 2]);
    let good = fixture("page-photo.jpg");
    for (bad, hoped) in [
        (
            fixture("locked.pdf"),
            "locked.pdf: This PDF needs a password.",
        ),
        (fixture("guarded.pdf"), "guarded.pdf: The owner of this PDF"),
        (half, "half.jpg: This file is damaged"),
        (
            fixture("letter.docx"),
            "letter.docx: Quintray does not know",
        ),
    ] {
        let problem = work.run(&scan(&work, &[good.clone(), bad], &["eng"]));
        let problem = problem.unwrap_err().to_string();
        assert!(problem.starts_with(hoped), "{problem}");
    }
    assert!(work.run(&scan(&work, &[good], &[])).is_err());
    assert_eq!(work.files(), Vec::<PathBuf>::new());
}

#[test]
fn a_cancel_leaves_nothing_whenever_it_comes() {
    let inputs = vec![fixture("scan.pdf"); 2];
    each(&[0, 1, 2, 3, 4], |stop_at| {
        let work = Workplace::new();
        let cancel = Cancel::default();
        let mut heard = 0;
        let result = work.run_until(
            &scan(&work, &inputs, &["eng", "ben"]),
            &cancel,
            &mut |stage| {
                if heard == *stop_at {
                    cancel.cancel();
                }
                heard += usize::from(!matches!(stage, Stage::Checking));
            },
        );
        assert!(
            matches!(result, Err(Problem::Cancelled)),
            "{stop_at}: {:?}",
            result.map(|done| done.path)
        );
        assert_eq!(work.files(), Vec::<PathBuf>::new());
    });
}
