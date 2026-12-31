//! Runs the commands that make files ready to be sent.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use tempfile::TempDir;

/// A folder to work in, and the data folder of these runs.
struct Desk {
    folder: TempDir,
    data: TempDir,
}

struct Said {
    code: Option<i32>,
    out: String,
    err: String,
}

impl Desk {
    fn with(files: &[&str]) -> Self {
        let desk = Desk {
            folder: tempfile::tempdir().unwrap(),
            data: tempfile::tempdir().unwrap(),
        };
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures");
        for name in files {
            fs::copy(fixtures.join(name), desk.path(name)).unwrap();
        }
        desk
    }

    fn path(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    fn write(&self, name: &str, text: &str) {
        let path = self.path(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn run(&self, args: &[&str]) -> Said {
        let output = Command::new(env!("CARGO_BIN_EXE_quintray"))
            .args(args)
            .current_dir(self.folder.path())
            .env("QUINTRAY_DATA_DIR", self.data.path())
            .output()
            .unwrap();
        Said {
            code: output.status.code(),
            out: String::from_utf8(output.stdout).unwrap(),
            err: String::from_utf8(output.stderr).unwrap(),
        }
    }
}

#[test]
fn a_file_is_made_to_fit_under_a_size_or_a_known_limit() {
    let desk = Desk::with(&["notes.pdf", "photo.jpg"]);
    let said = desk.run(&["fit", "notes.pdf", "--under", "60kb"]);
    assert_eq!(said.code, Some(0), "{}", said.err);
    let made = desk.path("notes small.pdf");
    assert_eq!(Path::new(said.out.trim()), made);
    assert!(fs::metadata(made).unwrap().len() <= 60_000);

    // A part of the name is enough, as long as it means only one.
    let said = desk.run(&["fit", "photo.jpg", "--under", "insta"]);
    assert_eq!(said.code, Some(1), "{}", said.err);
    assert!(said.err.contains("This fits already."), "{}", said.err);
}

#[test]
fn the_smallest_size_is_offered_and_can_be_taken() {
    let desk = Desk::with(&["photo.jpg"]);
    let args = ["fit", "photo.jpg", "--under", "1000"];
    let said = desk.run(&args);
    assert_eq!(said.code, Some(1));
    assert!(
        said.err.contains("The smallest Quintray can make is"),
        "{}",
        said.err
    );
    assert!(said.err.contains("--or-smallest"), "{}", said.err);
    let said = desk.run(&[&args[..], &["--or-smallest"]].concat());
    assert_eq!(said.code, Some(0), "{}", said.err);
    assert!(said.err.contains("larger than the limit"), "{}", said.err);
}

#[test]
fn a_limit_that_nobody_knows_is_a_mistake() {
    let desk = Desk::with(&["photo.jpg"]);
    for (limit, answer) in [
        ("myspace", "quintray limits"),
        ("a", "could be"),
        ("0mb", "too small"),
    ] {
        let said = desk.run(&["fit", "photo.jpg", "--under", limit]);
        assert_eq!(said.code, Some(2), "{limit}: {}", said.err);
        assert!(said.err.contains(answer), "{limit}: {}", said.err);
    }
}

#[test]
fn the_limits_are_listed_with_the_changes_of_the_person() {
    let desk = Desk::with(&[]);
    let said = desk.run(&["limits"]);
    assert!(
        said.out.contains("WhatsApp") && said.out.contains("64 MB"),
        "{}",
        said.out
    );
    assert!(said.out.contains("1080 pixels wide"), "{}", said.out);
    let own = r#"[{ "name": "My portal", "bytes": 5000000 }]"#;
    fs::write(desk.data.path().join("limits.json"), own).unwrap();
    let said = desk.run(&["limits"]);
    assert_eq!(said.out.trim(), "My portal             5 MB");
}

#[test]
fn place_and_camera_are_taken_out() {
    let desk = Desk::with(&["photo.jpg", "notes.pdf"]);
    let said = desk.run(&["clean", "photo.jpg"]);
    assert_eq!(said.code, Some(0), "{}", said.err);
    let made = fs::read(desk.path("photo without place.jpg")).unwrap();
    assert!(!made.windows(11).any(|part| part == b"Test Camera"));
    let said = desk.run(&["clean", "notes.pdf"]);
    assert_eq!(said.code, Some(1));
    assert!(said.err.contains("photos and videos only"), "{}", said.err);
}

#[test]
fn an_assignment_is_packed_under_its_name() {
    let desk = Desk::with(&[]);
    desk.write("lab/Main.java", "class Main {}\n");
    desk.write("lab/bin/Main.class", "x");
    desk.write("lab/.env", "PASSWORD=made-up\n");

    let said = desk.run(&["pack", "lab", "--list"]);
    assert_eq!(said.code, Some(0), "{}", said.err);
    assert_eq!(said.out.trim(), "Main.java");
    assert!(
        said.err
            .contains(".env: A file with this name holds passwords"),
        "{}",
        said.err
    );
    assert!(
        said.err.contains("bin: A program makes this again"),
        "{}",
        said.err
    );
    assert!(!desk.path("lab.zip").exists());

    let said = desk.run(&[
        "pack",
        "lab",
        "--name",
        "2211043_CSE321_Lab3",
        "--put-back",
        "bin",
    ]);
    assert_eq!(said.code, Some(0), "{}", said.err);
    assert_eq!(
        Path::new(said.out.trim()),
        desk.path("2211043_CSE321_Lab3.zip")
    );
    assert!(said.err.contains(".env: "), "{}", said.err);
    assert!(!said.err.contains("bin: "), "{}", said.err);

    // Without a name it is called like the folder.
    let said = desk.run(&["pack", "lab"]);
    assert_eq!(Path::new(said.out.trim()), desk.path("lab.zip"));

    for (name, answer) in [("con", "Windows does not allow"), ("{id}", "your id")] {
        let said = desk.run(&["pack", "lab", "--name", name]);
        assert_eq!(said.code, Some(1), "{name}");
        assert!(said.err.contains(answer), "{name}: {}", said.err);
    }
    let said = desk.run(&["pack", "gone"]);
    assert!(said.err.contains("not there any more"), "{}", said.err);
}
