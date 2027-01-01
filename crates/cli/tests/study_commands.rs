//! Runs the commands for studying.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use quintray_core::study::practice::{Topic, exercise};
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

    fn write(&self, name: &str, text: &str) -> PathBuf {
        let path = self.folder.path().join(name);
        fs::write(&path, text).unwrap();
        path
    }

    /// `typed` is what the person types while it runs.
    fn run(&self, args: &[&str], typed: &str) -> Said {
        let mut child = Command::new(env!("CARGO_BIN_EXE_quintray"))
            .args(args)
            .current_dir(self.folder.path())
            .env("QUINTRAY_DATA_DIR", self.data.path())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        // A program that has ended reads nothing any more.
        let _ = child.stdin.take().unwrap().write_all(typed.as_bytes());
        let output = child.wait_with_output().unwrap();
        Said {
            code: output.status.code(),
            out: String::from_utf8(output.stdout).unwrap(),
            err: String::from_utf8(output.stderr).unwrap(),
        }
    }

    fn good(&self, args: &[&str], typed: &str) -> Said {
        let said = self.run(args, typed);
        assert_eq!(said.code, Some(0), "{args:?}: {}{}", said.out, said.err);
        said
    }

    fn bad(&self, args: &[&str], why: &str) {
        let said = self.run(args, "");
        assert_ne!(said.code, Some(0), "{args:?}: {}", said.out);
        assert!(said.err.contains(why), "{args:?}: {}", said.err);
    }
}

#[test]
fn a_card_is_made_answered_and_comes_back_another_day() {
    let desk = Desk::new();
    let none = desk.good(&["cards"], "");
    assert!(none.err.contains("No cards yet"), "{}", none.err);

    let add = [
        "cards",
        "add",
        "What is a deadlock?",
        "Two that wait\nfor each other",
    ];
    desk.good(&add, "");
    let typed = [
        "cards",
        "add",
        "Which port has HTTPS?",
        "443",
        "--typed",
        "number",
    ];
    desk.good(&typed, "");
    let today = desk.good(&["cards"], "");
    assert!(today.err.contains("2 cards today"), "{}", today.err);

    // A line for each card, also when the answer has several.
    let list = desk.good(&["cards", "list"], "");
    let lines: Vec<Vec<&str>> = list.out.lines().map(|l| l.split('\t').collect()).collect();
    assert_eq!(lines.len(), 2, "{}", list.out);
    assert_eq!(
        lines[1][1..3],
        ["What is a deadlock?", "Two that wait for each other"]
    );
    assert_eq!(
        desk.good(&["cards", "list", "https"], "")
            .out
            .lines()
            .count(),
        1
    );

    // Enter turns the first one over, 3 says it was good. The other one is typed.
    let study = desk.good(&["cards", "study"], "\n3\n0443\n\n");
    assert!(
        study.out.contains("Two that wait\nfor each other"),
        "{}",
        study.out
    );
    assert!(study.out.contains("Right."), "{}", study.out);
    assert!(study.err.contains("Done for today"), "{}", study.err);
    let after = desk.good(&["cards"], "");
    assert!(
        after.err.contains("Done for today. 2 answered"),
        "{}",
        after.err
    );
    assert!(
        after.err.contains("The next ones come on 20"),
        "{}",
        after.err
    );
}

#[test]
fn a_wrong_answer_is_asked_again_today_and_q_stops() {
    let desk = Desk::new();
    desk.good(&["cards", "add", "2 + 2", "4", "--typed", "number"], "");
    // Wrong, so Enter means "again". Then nonsense where a number from 1 to 4 belongs.
    let study = desk.good(&["cards", "study"], "5\n\n4\n9\nq\n");
    assert!(study.out.contains("Not 5."), "{}", study.out);
    assert_eq!(study.out.matches("2 + 2").count(), 2, "{}", study.out);
    assert!(
        study.err.contains("1 card is left for today"),
        "{}",
        study.err
    );
}

#[test]
fn cards_are_deleted_and_brought_back() {
    let desk = Desk::new();
    desk.good(&["cards", "add", "a", "b", "--tag", "os,exam"], "");
    let list = desk.good(&["cards", "list"], "").out;
    assert!(list.trim_end().ends_with("\tos, exam"), "{list}");
    let id = list.split('\t').next().unwrap();
    desk.good(&["cards", "delete", id], "");
    assert_eq!(desk.good(&["cards", "list"], "").out, "");
    desk.good(&["cards", "bring-back", id], "");
    assert_eq!(desk.good(&["cards", "list"], "").out, list);
    desk.bad(&["cards", "delete", "999"], "not there any more");
    desk.bad(&["cards", "add", " ", "b"], "needs a question");
}

#[test]
fn cards_go_out_and_in_again() {
    let desk = Desk::new();
    desk.bad(&["cards", "export"], "no cards to export");
    desk.good(&["cards", "add", "Was ist \"DNS\"?", "নাম\tও ঠিকানা"], "");
    let out = desk.good(&["cards", "export"], "").out;
    let file = Path::new(out.trim());
    assert_eq!(file, desk.folder.path().join("Quintray cards.txt"));

    let other = Desk::new();
    let news = other.good(&["cards", "import", out.trim()], "");
    assert!(news.err.contains("1 card added"), "{}", news.err);
    let again = other.good(&["cards", "import", out.trim()], "");
    assert!(again.err.contains("1 was there already"), "{}", again.err);
    let list = other.good(&["cards", "list", "dns"], "").out;
    assert!(list.contains("Was ist \"DNS\"?\tনাম ও ঠিকানা"), "{list}");
    other.bad(&["cards", "import", "nothing.txt"], "could not be read");
}

#[test]
fn practice_says_right_and_shows_the_steps_of_a_mistake() {
    let desk = Desk::new();
    let (first, second) = (exercise(Topic::Subnet, 7), exercise(Topic::Subnet, 8));
    let args = ["practise", "subnets", "--count", "2", "--seed", "7"];
    let said = desk.good(&args, &format!("{}\nno idea\n", first.answer));
    assert!(said.out.contains(&first.question), "{}", said.out);
    assert!(said.out.contains("Right."), "{}", said.out);
    assert!(said.out.contains(&second.answer), "{}", said.out);
    for step in &second.working {
        assert!(said.out.contains(step), "{step}: {}", said.out);
    }
    assert!(said.err.contains("1 of 2 right"), "{}", said.err);
    assert!(said.err.contains("1 is a card now"), "{}", said.err);

    // The mistake is a card. The same one again makes no second.
    desk.good(&args, "no idea\nno idea\n");
    assert_eq!(
        desk.good(&["cards", "list", "subnets"], "")
            .out
            .lines()
            .count(),
        2
    );
    desk.bad(
        &["practise", "cooking"],
        "numbers, floats, subnets or truth-tables",
    );
    // Without a topic, all of them.
    let stopped = desk.good(&["practise"], "q\n");
    assert!(stopped.err.contains("0 of 0 right"), "{}", stopped.err);
}

#[test]
fn deadlines_come_from_a_calendar_file() {
    let desk = Desk::new();
    desk.good(&["deadlines"], "");
    // Far enough away for a few hundred years.
    let event = |uid: &str, start: &str, title: &str| {
        format!("BEGIN:VEVENT\r\nUID:{uid}\r\nDTSTART{start}\r\nSUMMARY:{title}\r\nEND:VEVENT\r\n")
    };
    let text = format!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\n{}{}END:VCALENDAR\r\n",
        event("b", ";VALUE=DATE:23000302", "Exam"),
        event("a", ":23000301T225900", "OS lab 3\x1b[2J"),
    );
    desk.write("portal.ics", &text);
    let news = desk.good(&["deadlines", "import", "portal.ics"], "");
    assert!(news.err.contains("2 added"), "{}", news.err);

    let list = desk.good(&["deadlines"], "").out;
    let lines: Vec<Vec<&str>> = list
        .lines()
        .map(|line| line.split('\t').collect())
        .collect();
    assert_eq!(lines[0][1], "2300-03-01 22:59");
    assert!(lines[0][2].starts_with("OS lab 3"), "{list}");
    assert!(!list.contains('\x1b'), "a file steers the terminal");
    assert_eq!(lines[1][1..3], ["2300-03-02", "Exam"]);

    desk.good(&["deadlines", "done", lines[0][0]], "");
    let list = desk.good(&["deadlines"], "").out;
    assert!(list.lines().next().unwrap().ends_with("\tdone"), "{list}");
    desk.good(&["deadlines", "done", lines[0][0], "--not-yet"], "");
    desk.good(&["deadlines", "leave-out", lines[1][0]], "");
    let list = desk.good(&["deadlines"], "").out;
    assert_eq!(list.lines().count(), 1, "{list}");
    assert!(!list.contains("done"), "{list}");
    desk.bad(&["deadlines", "done", "999"], "not there any more");
    desk.bad(&["deadlines", "import", "nothing.ics"], "could not be read");
}

/// The cards are somebody's work, so a damaged file is put aside and never overwritten.
#[test]
fn a_damaged_file_with_cards_is_named() {
    let desk = Desk::new();
    fs::write(desk.data.path().join("study.db"), vec![7; 9000]).unwrap();
    let said = desk.good(&["cards"], "");
    assert!(said.err.contains("study.db.broken-"), "{}", said.err);
}
