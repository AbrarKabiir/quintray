//! Packing an assignment, and proving it.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::{Workplace, made};
use quintray_core::convert::{NextStep, Problem, Stage};
use quintray_core::pack::{NameError, Pack, fill};
use quintray_core::process::Cancel;

fn pack(work: &Workplace, root: &Path) -> Pack {
    Pack {
        root: root.to_owned(),
        name: "2211043_CSE321_Lab3".to_owned(),
        put_back: BTreeSet::new(),
        most: None,
        folder: work.folder().to_owned(),
    }
}

/// Every file below a folder with its content.
fn everything(root: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut all = Vec::new();
    let mut open = vec![root.to_owned()];
    while let Some(folder) = open.pop() {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                open.push(path);
            } else {
                let inside = path.strip_prefix(root).unwrap().to_owned();
                all.push((inside, fs::read(&path).unwrap()));
            }
        }
    }
    all.sort();
    all
}

/// Windows unpacks it, and not the code that packed it.
fn unpack(zip: &Path, to: &Path) {
    let said = Command::new("powershell")
        .args(["-NoProfile", "-Command"])
        .arg("Add-Type -A System.IO.Compression.FileSystem; [IO.Compression.ZipFile]::ExtractToDirectory($env:FROM, $env:TO)")
        .env("FROM", zip)
        .env("TO", to)
        .output()
        .unwrap();
    assert!(
        said.status.success(),
        "{}",
        String::from_utf8_lossy(&said.stderr)
    );
}

#[test]
fn windows_unpacks_exactly_the_files_that_were_listed() {
    let work = Workplace::new();
    let place = tempfile::tempdir().unwrap();
    let root = made::project(place.path());
    let before = everything(&root);
    let done = work.run(&pack(&work, &root)).unwrap();
    assert_eq!(done.path, work.folder().join("2211043_CSE321_Lab3.zip"));
    assert!(done.proof.starts_with("Checked. 6 files"), "{}", done.proof);
    assert_eq!(done.notes, ["8 things were left out."]);
    assert_eq!(everything(&root), before, "the project was changed");

    let to = place.path().join("unpacked");
    unpack(&done.path, &to);
    let packed = [
        ".env.example",
        "empty.txt",
        "report.pdf",
        "src/Main.java",
        "src/deep/er/Käse.java",
        "আমার নোট.md",
    ];
    let packed: BTreeSet<PathBuf> = packed
        .iter()
        .map(|name| name.split('/').collect())
        .collect();
    let hoped: Vec<_> = before
        .into_iter()
        .filter(|(path, _)| packed.contains(path))
        .collect();
    assert_eq!(hoped.len(), 6);
    assert_eq!(everything(&to), hoped);
}

#[test]
fn a_pack_above_the_limit_is_not_saved_and_names_the_largest_files() {
    let work = Workplace::new();
    let place = tempfile::tempdir().unwrap();
    let root = made::project(place.path());
    // Cannot be packed any smaller.
    fs::write(root.join("film.mp4"), &made::photo()[..2_000_000]).unwrap();
    let wish = Pack {
        most: Some(1_000_000),
        ..pack(&work, &root)
    };
    let problem = work.run(&wish).unwrap_err();
    let said = problem.to_string();
    assert!(
        said.contains("film.mp4 (2 MB)") && said.contains("1.9 MB") || said.contains("2 MB"),
        "{said}"
    );
    assert!(
        matches!(problem, Problem::PackTooLarge { .. }),
        "{problem:?}"
    );
    assert!(work.files().is_empty());
    let enough = Pack {
        most: Some(2_100_000),
        ..pack(&work, &root)
    };
    let done = work.run(&enough).unwrap();
    assert!(fs::metadata(done.path).unwrap().len() <= 2_100_000);
}

#[test]
fn a_file_that_changes_while_it_is_packed_is_noticed() {
    let work = Workplace::new();
    let place = tempfile::tempdir().unwrap();
    let root = made::project(place.path());
    let report = root.join("report.pdf");
    let result = quintray_core::queue::Task::run(
        &pack(&work, &root),
        &work.engines,
        &Cancel::default(),
        &mut |stage| {
            if stage == Stage::Checking {
                fs::write(&report, "%PDF-1.8\n").unwrap();
            }
        },
    );
    let problem = result.unwrap_err();
    assert_eq!(
        problem.to_string(),
        "report.pdf was changed while it was packed. Try again."
    );
    assert_eq!(problem.next(), NextStep::Again);
    assert!(work.files().is_empty());
}

#[test]
fn an_empty_folder_is_no_assignment() {
    let work = Workplace::new();
    let place = tempfile::tempdir().unwrap();
    let problem = work.run(&pack(&work, place.path())).unwrap_err();
    assert!(matches!(problem, Problem::NothingToPack), "{problem:?}");
}

#[test]
fn a_name_that_is_taken_gets_a_number() {
    let work = Workplace::new();
    let place = tempfile::tempdir().unwrap();
    let root = made::project(place.path());
    // Next to the folder is the usual place, and also inside it nothing is lost.
    let wish = Pack {
        folder: root.clone(),
        ..pack(&work, &root)
    };
    let first = work.run(&wish).unwrap();
    let second = work.run(&wish).unwrap();
    assert!(first.path.ends_with("2211043_CSE321_Lab3.zip"));
    assert!(second.path.ends_with("2211043_CSE321_Lab3 (2).zip"));
}

#[test]
fn it_can_be_stopped() {
    let work = Workplace::new();
    let place = tempfile::tempdir().unwrap();
    let root = made::project(place.path());
    fs::write(root.join("film.mp4"), made::photo()).unwrap();
    for at in [Stage::Converting(0.0), Stage::Checking] {
        let cancel = Cancel::default();
        let result = work.run_until(&pack(&work, &root), &cancel, &mut |stage| {
            if stage == at {
                cancel.cancel();
            }
        });
        assert!(
            matches!(result, Err(Problem::Cancelled)),
            "{at:?}: {result:?}"
        );
        assert!(work.files().is_empty());
    }
}

#[test]
fn a_pattern_is_filled_in() {
    let mine = |word: &str| {
        let value = match word {
            "id" => "2211043",
            "course" => " CSE 321 ",
            "task" => "Lab 3: B+ trees?",
            "name" => "আমার নাম",
            _ => return None,
        };
        Some(value.to_owned())
    };
    let filled = |pattern: &str| fill(pattern, &mine);
    assert_eq!(
        filled("{id}_{course}_{task}").unwrap(),
        "2211043_CSE 321_Lab 3- B+ trees-"
    );
    assert_eq!(filled("{name}").unwrap(), "আমার নাম");
    assert_eq!(filled("only words. ").unwrap(), "only words");
    assert_eq!(filled("../{id}").unwrap(), "..-2211043");
    let missing = filled("{id} {date}").unwrap_err();
    assert_eq!(missing.to_string(), "The name still needs your date.");
    assert_eq!(filled("{colour}"), Err(NameError::Unknown("colour".into())));
    assert_eq!(filled("{id"), Err(NameError::Open));
    assert_eq!(filled(" . "), Err(NameError::Empty));
    assert!(matches!(filled("com1.lab"), Err(NameError::Device(_))));
    assert_eq!(filled("{id}}").unwrap(), "2211043}");
}
