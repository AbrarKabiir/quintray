//! The commands that use Microsoft Office. These tests need Word.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use tempfile::TempDir;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name)
}

fn quintray(desk: &TempDir, args: &[&str]) -> (Option<i32>, String) {
    let data = desk.path().join("data");
    let Output { status, stderr, .. } = Command::new(env!("CARGO_BIN_EXE_quintray"))
        .args(args)
        .current_dir(desk.path())
        .env("QUINTRAY_DATA_DIR", data)
        .output()
        .unwrap();
    (status.code(), String::from_utf8(stderr).unwrap())
}

#[test]
fn office_is_used_only_after_a_yes() {
    let desk = tempfile::tempdir().unwrap();
    for file in ["letter.docx", "notes.pdf", "scan.pdf"] {
        fs::copy(fixture(file), desk.path().join(file)).unwrap();
    }
    for args in [["to-pdf", "letter.docx"], ["to-word", "notes.pdf"]] {
        let (code, said) = quintray(&desk, &args);
        assert_eq!(code, Some(1), "{said}");
        assert!(
            said.contains("may connect to Microsoft by itself"),
            "{said}"
        );
        assert!(said.contains("add --allow-microsoft"), "{said}");

        let (code, said) = quintray(&desk, &[args[0], args[1], "--allow-microsoft"]);
        assert_eq!(code, Some(0), "{said}");
    }
    assert!(desk.path().join("letter.pdf").is_file() && desk.path().join("notes.docx").is_file());

    let (code, said) = quintray(&desk, &["to-word", "scan.pdf", "--allow-microsoft"]);
    assert_eq!(code, Some(1));
    assert!(said.contains("Try: quintray read \"scan.pdf\""), "{said}");
}
