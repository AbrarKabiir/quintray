//! Runs the commands that search in files.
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
    fn new() -> Self {
        Desk {
            folder: tempfile::tempdir().unwrap(),
            data: tempfile::tempdir().unwrap(),
        }
    }

    fn path(&self, name: &str) -> PathBuf {
        name.split('/')
            .fold(self.folder.path().to_owned(), |path, part| path.join(part))
    }

    fn write(&self, name: &str, bytes: impl AsRef<[u8]>) {
        let path = self.path(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }

    fn copy(&self, fixture: &str, name: &str) {
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures");
        self.write(name, fs::read(fixtures.join(fixture)).unwrap());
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

    fn good(&self, args: &[&str]) -> Said {
        let said = self.run(args);
        assert_eq!(said.code, Some(0), "{args:?}: {}", said.err);
        said
    }
}

#[test]
fn from_a_folder_to_the_sentence() {
    let desk = Desk::new();
    let none = desk.run(&["index"]);
    assert_eq!(none.code, Some(1));
    assert!(
        none.err.contains("No folder is searched yet"),
        "{}",
        none.err
    );

    desk.write(
        "notes/os.md",
        "# OS\n\nThe banker's algorithm avoids a deadlock.\n",
    );
    desk.write("notes/চিঠি.txt", "মেমোরি ব্যবস্থাপনা");
    desk.copy("locked.pdf", "notes/locked.pdf");
    let added = desk.good(&["folders", "add", "notes"]);
    assert_eq!(Path::new(added.out.trim()), desk.path("notes"));
    let index = desk.good(&["index"]);
    assert!(
        index
            .err
            .contains("3 read, 0 gone. 2 files can be searched."),
        "{}",
        index.err
    );
    assert!(index.err.contains("1 are left out"), "{}", index.err);

    let found = desk.good(&["find", "banker", "deadlock"]);
    let line: Vec<&str> = found.out.trim_end().split('\t').collect();
    assert_eq!(Path::new(line[0]), desk.path("notes/os.md"));
    assert_eq!(line[1], "line 3");
    assert_eq!(line[2], "# OS The banker's algorithm avoids a deadlock.");
    assert!(desk.good(&["find", "মেমোরি"]).out.contains("চিঠি.txt"));

    let list = desk.good(&["folders"]);
    assert!(list.out.contains("(2 files, 1 left out)"), "{}", list.out);
    let left_out = desk.good(&["index", "--left-out"]);
    assert!(
        left_out.out.contains("locked.pdf: It needs a password."),
        "{}",
        left_out.out
    );
}

#[test]
fn nothing_found_says_what_could_help() {
    let desk = Desk::new();
    desk.write("notes/a.txt", "The banker's algorithm.");
    desk.write("notes/b.txt", "A deadlock.");
    desk.good(&["folders", "add", "notes"]);
    desk.good(&["index"]);
    let said = desk.run(&["find", "algoritm"]);
    assert_eq!((said.code, said.out.as_str()), (Some(1), ""));
    assert!(said.err.contains("Did you mean algorithm?"), "{}", said.err);
    let said = desk.run(&["find", "algorithm", "deadlock"]);
    assert_eq!(said.code, Some(1));
    assert!(
        said.err.contains("algorithm (1), deadlock (1)"),
        "{}",
        said.err
    );
}

#[test]
fn folders_come_and_go() {
    let desk = Desk::new();
    desk.write("notes/a.txt", "anchor");
    desk.write("diary/b.txt", "anchor zebrafish");
    let said = desk.run(&["folders", "add", "notes", "diary", "nothing", "NOTES"]);
    assert_eq!(said.code, Some(1));
    assert!(
        said.err
            .contains("nothing: There is no such file or folder."),
        "{}",
        said.err
    );
    assert!(
        said.err.contains("NOTES: This one is searched already."),
        "{}",
        said.err
    );
    desk.good(&["index"]);
    assert_eq!(desk.good(&["find", "anchor"]).out.lines().count(), 2);
    desk.good(&["folders", "remove", "diary"]);
    assert_eq!(desk.good(&["find", "anchor"]).out.lines().count(), 1);
    let said = desk.run(&["folders", "remove", "diary"]);
    assert_eq!(said.code, Some(1));
    assert!(
        said.err.contains("This one is not searched."),
        "{}",
        said.err
    );
    desk.good(&["folders", "forget"]);
    assert_eq!(desk.run(&["find", "anchor"]).code, Some(1));
    assert!(desk.good(&["folders"]).out.is_empty());
    assert!(desk.path("diary/b.txt").is_file() && desk.path("notes/a.txt").is_file());
}

#[test]
fn a_chat_with_open_dates_asks() {
    let desk = Desk::new();
    desk.write(
        "chat.txt",
        "03/04/2026, 14:05 - Nadia: anchor\n04/04/2026, 14:05 - Rafi: ok\n",
    );
    desk.good(&["folders", "add", "chat.txt"]);
    let said = desk.good(&["index"]);
    assert!(said.err.contains("--day-first"), "{}", said.err);
    assert!(
        desk.good(&["find", "anchor"])
            .out
            .contains("\t3 April 2026\tNadia: anchor")
    );
    let said = desk.good(&["index", "--day-first", "no"]);
    assert!(!said.err.contains("--day-first"), "{}", said.err);
    assert!(
        desk.good(&["find", "anchor"])
            .out
            .contains("\t4 March 2026\t")
    );
}

#[test]
fn photos_only_when_somebody_asks() {
    let desk = Desk::new();
    desk.copy("page-photo.jpg", "photos/board.jpg");
    desk.good(&["folders", "add", "photos"]);
    desk.good(&["index"]);
    assert_eq!(desk.run(&["find", "\"shortest path\""]).code, Some(1));
    assert!(
        desk.good(&["folders"])
            .out
            .contains("1 photos and scans not read")
    );
    desk.good(&["folders", "remove", "photos"]);
    desk.good(&["folders", "add", "photos", "--photos"]);
    desk.good(&["index"]);
    assert!(
        desk.good(&["find", "\"shortest path\""])
            .out
            .contains("board.jpg")
    );
    let said = desk.run(&["index", "--language", "xyz"]);
    assert_eq!(said.code, Some(1));
    assert!(said.err.contains("reading xyz is missing"), "{}", said.err);
    // A slip of the finger is not kept for the next time.
    desk.good(&["index"]);
    assert_eq!(desk.good(&["find", "\"shortest path\""]).code, Some(0));
}

#[test]
fn letters_that_steer_a_terminal_are_taken_out() {
    let desk = Desk::new();
    let log = "The test has passed. ".repeat(20);
    desk.write("notes/a.txt", format!("anchor \u{1b}[31mred\u{7} {log}"));
    desk.good(&["folders", "add", "notes"]);
    desk.good(&["index"]);
    let out = desk.good(&["find", "anchor"]).out;
    assert!(
        out.contains("anchor") && !out.contains(['\u{1b}', '\u{7}']),
        "{out:?}"
    );
}

/// As if the power went, again and again, in the middle of reading.
#[test]
fn an_index_that_is_ended_by_force_is_whole_in_the_end() {
    let desk = Desk::new();
    for i in 0..600 {
        let filler = "words that say very little about anything ".repeat(200);
        desk.write(
            &format!("notes/{}/{i}.txt", i % 20),
            format!("{filler} anchor number{i:04}"),
        );
    }
    desk.good(&["folders", "add", "notes"]);
    let mut stopped = 0;
    for wait in [60, 120, 180, 240, 300, 360, 420] {
        let mut index = Command::new(env!("CARGO_BIN_EXE_quintray"))
            .arg("index")
            .env("QUINTRAY_DATA_DIR", desk.data.path())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();
        std::thread::sleep(std::time::Duration::from_millis(wait));
        stopped += u32::from(index.try_wait().unwrap().is_none());
        index.kill().unwrap();
        index.wait().unwrap();
        // What is there can be asked for at once.
        let said = desk.run(&["find", "anchor"]);
        assert!(matches!(said.code, Some(0 | 1)), "{}", said.err);
    }
    assert!(stopped > 0, "it was never in the middle");
    let index = desk.good(&["index"]);
    assert!(
        index.err.contains("600 files can be searched."),
        "{}",
        index.err
    );
    for i in [0, 1, 299, 598, 599] {
        let found = desk.good(&["find", &format!("number{i:04}")]);
        assert_eq!(found.out.lines().count(), 1, "{i}: {}", found.out);
    }
}
