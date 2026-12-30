//! Which Office is on this PC? These tests need Microsoft Office, as the PC they were written on
//! has it.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::process::Command;

use quintray_core::office::{App, Office};

fn running() -> usize {
    let said = Command::new("tasklist")
        .args(["/fo", "csv", "/nh"])
        .output();
    let text = String::from_utf8_lossy(&said.unwrap().stdout).to_uppercase();
    let programs = ["WINWORD.EXE", "EXCEL.EXE", "POWERPNT.EXE", "SOFFICE."];
    text.lines()
        .filter(|line| programs.iter().any(|p| line.contains(p)))
        .count()
}

#[test]
fn office_is_found_and_not_started() {
    let before = running();
    let office = Office::find();
    for app in App::ALL {
        let path = office
            .microsoft(app)
            .unwrap_or_else(|| panic!("no {}", app.name()));
        assert!(path.is_file());
        let version = office.version(app).unwrap();
        let first: u32 = version.split('.').next().unwrap().parse().unwrap();
        assert!(first >= 14, "{version}");
    }
    assert_eq!(running(), before);
}

#[test]
fn nothing_is_nothing() {
    let none = Office::default();
    for app in App::ALL {
        assert_eq!(none.microsoft(app), None);
        assert!(none.version(app).is_err());
    }
}
