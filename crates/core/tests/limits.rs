//! The limits a person can choose from when a file has to fit.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::fs;
use std::path::Path;

use quintray_core::limits::{self, Limit, LimitError, NAME};

fn limit(name: &str, bytes: Option<u64>, width: Option<u32>) -> Limit {
    Limit {
        name: name.to_owned(),
        bytes,
        width,
    }
}

fn names(limits: &[Limit]) -> Vec<&str> {
    limits.iter().map(|limit| limit.name.as_str()).collect()
}

#[test]
fn the_first_time_the_usual_places_are_there() {
    let data = tempfile::tempdir().unwrap();
    let limits = limits::load(data.path());
    let usual = [
        "University portal",
        "WhatsApp",
        "Instagram",
        "Facebook",
        "Teams",
        "Email",
    ];
    assert_eq!(names(&limits), usual);
    assert_eq!(limits, limits::built_in());
    // Looking writes nothing.
    assert_eq!(fs::read_dir(data.path()).unwrap().count(), 0);
    // What Quintray brings along has to pass its own rules.
    limits::save(data.path(), &limits).unwrap();
}

#[test]
fn a_changed_list_comes_back_in_its_order() {
    let data = tempfile::tempdir().unwrap();
    // The folder is made when it is needed.
    let data = data.path().join("Quintray");
    let mine = [
        limit("Lab server", Some(4_000_000), None),
        limit("ছবি 🏖️", None, Some(800)),
        limit("Both", Some(500_000), Some(1920)),
    ];
    limits::save(&data, &mine).unwrap();
    assert_eq!(limits::load(&data), mine);
    assert_eq!(fs::read_dir(&data).unwrap().count(), 1);
}

#[test]
fn starting_over_brings_the_usual_places_back() {
    let data = tempfile::tempdir().unwrap();
    limits::reset(data.path()).unwrap();
    limits::save(data.path(), &[limit("Mine", Some(1_000_000), None)]).unwrap();
    limits::reset(data.path()).unwrap();
    assert_eq!(limits::load(data.path()), limits::built_in());
}

#[test]
fn an_empty_list_is_a_choice_too() {
    let data = tempfile::tempdir().unwrap();
    limits::save(data.path(), &[]).unwrap();
    assert_eq!(limits::load(data.path()), []);
}

#[test]
fn a_file_that_makes_no_sense_means_the_usual_places() {
    let data = tempfile::tempdir().unwrap();
    let written = |text: &str| {
        fs::write(data.path().join(NAME), text).unwrap();
        limits::load(data.path())
    };
    for text in [
        "",
        "{",
        "null",
        r#"[{"name":"No limit at all"}]"#,
        r#"[{"name":"","bytes":1000000}]"#,
        r#"[{"name":"Nothing fits","bytes":0}]"#,
        r#"[{"name":"Below zero","bytes":-5}]"#,
    ] {
        assert_eq!(written(text), limits::built_in(), "{text}");
    }
    // From a later version, with something that is unknown here.
    let later = written(r#"[{"name":"Portal","bytes":5000000,"colour":"red"}]"#);
    assert_eq!(later, [limit("Portal", Some(5_000_000), None)]);
}

#[test]
fn what_cannot_be_meant_is_refused_and_the_old_list_stays() {
    let data = tempfile::tempdir().unwrap();
    let mine = [limit("Mine", Some(1_000_000), None)];
    limits::save(data.path(), &mine).unwrap();
    let refused = |list: &[Limit]| limits::save(data.path(), list).unwrap_err();

    let error = refused(&[limit("   ", Some(1_000_000), None)]);
    assert!(matches!(error, LimitError::NoName), "{error:?}");
    let error = refused(&[limit("Portal", None, None)]);
    assert_eq!(
        error.to_string(),
        "Portal needs a size or a width, or it is no limit."
    );
    let error = refused(&[limit("Portal", Some(9_999), None)]);
    assert!(matches!(error, LimitError::TooSmall(_)), "{error:?}");
    let error = refused(&[limit("Portal", None, Some(15))]);
    assert!(matches!(error, LimitError::TooSmall(_)), "{error:?}");
    let twice = [
        limit("Portal", Some(1_000_000), None),
        limit(" portal ", Some(2_000_000), None),
    ];
    assert!(matches!(refused(&twice), LimitError::Twice(_)));
    let long = "x".repeat(41);
    assert!(matches!(
        refused(&[limit(&long, Some(1_000_000), None)]),
        LimitError::LongName
    ));
    assert_eq!(limits::load(data.path()), mine);
}

#[test]
fn a_folder_that_cannot_be_written_to_says_so() {
    let data = tempfile::tempdir().unwrap();
    let file = data.path().join("a file");
    fs::write(&file, "in the way").unwrap();
    let error = limits::save(Path::new(&file), &[]).unwrap_err();
    assert!(matches!(error, LimitError::Windows(_)), "{error:?}");
}
