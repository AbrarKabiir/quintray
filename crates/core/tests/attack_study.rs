//! Everything that a calendar or a card file with bad intentions, a clock that jumps or a sudden end
//! can do to the cards of a person. They stay, and nobody waits for long.
#![allow(clippy::unwrap_used, reason = "test code")]

use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use chrono::{DateTime, FixedOffset};
use quintray_core::study::cards::{Study, Words};
use quintray_core::study::deadlines::Home;
use quintray_core::study::schedule::Grade;

type Now = DateTime<FixedOffset>;

fn now() -> Now {
    "2027-01-11T18:00:00+01:00".parse().unwrap()
}

/// So long may the worst file of the allowed size take. A build for tests is about ten times slower
/// than the one that people get.
const PATIENCE: Duration = Duration::from_secs(20);

fn study(folder: &Path) -> Study {
    Study::open(folder, now()).unwrap()
}

/// Reads a calendar, and gives back how long that took.
fn import(text: &str) -> (Study, tempfile::TempDir, Duration) {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("calendar.ics");
    fs::write(&path, text).unwrap();
    let study = study(folder.path());
    let start = Instant::now();
    let home = Home::named("Europe/Berlin").unwrap();
    if let Err(problem) = study.import_deadlines(&path, &home, now()) {
        let text = problem.to_string();
        assert!(text.ends_with('.') && text.len() < 400, "{text:?}");
    }
    let took = start.elapsed();
    let shown = study.deadlines(&home, now()).unwrap();
    assert!(shown.len() <= 10_000, "{}", shown.len());
    (study, folder, took)
}

fn event(lines: &str) -> String {
    format!("BEGIN:VEVENT\nSUMMARY:x\n{lines}\nEND:VEVENT\n")
}

fn calendar(parts: &str) -> String {
    format!("BEGIN:VCALENDAR\nVERSION:2.0\n{parts}END:VCALENDAR\n")
}

/// The same part with another number each time, up to so many bytes.
fn many(bytes: usize, part: impl Fn(usize) -> String) -> String {
    let mut all = String::new();
    for n in 0.. {
        if all.len() >= bytes {
            break;
        }
        all += &part(n);
    }
    all
}

/// A quarter of what a file may have, so that this does not take minutes. What gets slower and slower
/// shows here too. A release was tried with 19 million.
const LARGE: usize = 5_000_000;

#[test]
fn no_calendar_keeps_anybody_waiting() {
    let rule = |start: &str, rule: &str| event(&format!("UID:a\nDTSTART:{start}\nRRULE:{rule}"));
    let zone = |part: &str| format!("BEGIN:VTIMEZONE\nTZID:Mine\n{part}END:VTIMEZONE\n");
    let part = |n: usize| {
        format!(
            "BEGIN:STANDARD\nDTSTART:{}0101T000000\nTZOFFSETFROM:+0100\nTZOFFSETTO:+0200\n\
             RRULE:FREQ=DAILY\nEND:STANDARD\n",
            1600 + n % 400
        )
    };
    let at_mine = |n: usize| {
        let day = 1 + n % 28;
        event(&format!("UID:{n}\nDTSTART;TZID=Mine:202702{day:02}T100000"))
    };
    let cases = [
        // Billions of dates lie between the first one and today.
        (
            "every second since 1601",
            rule("16010101T000000", "FREQ=SECONDLY"),
        ),
        (
            "a day that never comes",
            rule("20270101T000000", "FREQ=DAILY;BYMONTH=2;BYMONTHDAY=30"),
        ),
        (
            "a second that never comes",
            rule("20270101T000000", "FREQ=SECONDLY;BYMONTH=2;BYMONTHDAY=31"),
        ),
        (
            "a step without end",
            rule(
                "20270101T000000",
                "FREQ=YEARLY;INTERVAL=65535;COUNT=4294967295",
            ),
        ),
        (
            "many rules that never fit",
            many(LARGE, |n| {
                event(&format!(
                    "UID:{n}\nDTSTART:16010101T000000\nRRULE:FREQ=SECONDLY;BYMONTH=2;BYMONTHDAY=30"
                ))
            }),
        ),
        (
            "many rules for every minute",
            many(LARGE, |n| {
                event(&format!(
                    "UID:{n}\nDTSTART:20270110T000000\nRRULE:FREQ=MINUTELY"
                ))
            }),
        ),
        (
            "a million exceptions",
            event(&format!(
                "UID:a\nDTSTART:20270110T000000\nRRULE:FREQ=DAILY\nEXDATE:20270111T000000{}",
                many(LARGE, |n| format!(",202703{:02}T000000", 1 + n % 28))
            )),
        ),
        (
            "a zone that changes without end",
            zone(&many(LARGE / 2, part)) + &many(LARGE / 2, at_mine),
        ),
        (
            "many zones",
            many(LARGE, |n| zone(&part(n)).replace("Mine", &format!("Z{n}"))),
        ),
        (
            "one thing that was moved a hundred thousand times",
            many(LARGE, |n| {
                let day = 1 + n % 28;
                event(&format!(
                    "UID:a\nRECURRENCE-ID:202702{day:02}T10{:02}{:02}\nDTSTART:20270301T100000",
                    n / 60 % 60,
                    n % 60
                ))
            }),
        ),
        (
            "a line without end",
            event(&format!(
                "UID:a\nDTSTART:20270301\nDESCRIPTION:{}",
                "x".repeat(LARGE)
            )),
        ),
        (
            "only folded lines",
            event(&format!(
                "UID:a\nDTSTART:20270301\nDESCRIPTION:{}",
                "\n x".repeat(LARGE / 3)
            )),
        ),
        ("only beginnings", "BEGIN:VEVENT\n".repeat(LARGE / 13)),
        (
            "parts in parts",
            format!("BEGIN:VEVENT\n{}", "BEGIN:VALARM\n".repeat(LARGE / 13)),
        ),
        (
            "only backslashes",
            event(&format!(
                "UID:a\nDTSTART:20270301\nDESCRIPTION:{}",
                "\\".repeat(LARGE)
            )),
        ),
        (
            "many settings",
            event(&format!(
                "UID:a\nDTSTART{}:20270301",
                ";A=b".repeat(LARGE / 4)
            )),
        ),
    ];
    let mut slow = Vec::new();
    std::thread::scope(|scope| {
        let runs: Vec<_> = cases
            .iter()
            .map(|(name, text)| (name, scope.spawn(|| import(&calendar(text)).2)))
            .collect();
        for (name, run) in runs {
            let took = run.join().unwrap();
            println!("{:6.2} s  {name}", took.as_secs_f32());
            if took > PATIENCE {
                slow.push(name);
            }
        }
    });
    assert!(slow.is_empty(), "too slow: {slow:?}");
}

#[test]
fn a_calendar_is_only_words() {
    let title = "'); DROP TABLE cards; -- <script>alert(1)</script> \u{202e}fdp.exe \u{7}\u{1b}[2J";
    let (study, _folder, _) = import(&calendar(&event(&format!(
        "UID:' OR 1=1 --\nDTSTART:20270115T100000Z\nLOCATION:file:///C:/Windows/System32/calc.exe\n\
         ATTACH:\\\\\\\\server\\\\share\\\\x\nDESCRIPTION:{title}"
    ))));
    let home = Home::named("Europe/Berlin").unwrap();
    let all = study.deadlines(&home, now()).unwrap();
    assert_eq!(all.len(), 1);
    assert!(all[0].note.contains("DROP TABLE cards"));
    // Nothing in it can turn a line around or ring a bell.
    let bad = |c: char| (c.is_control() && c != '\n') || ('\u{202a}'..='\u{202e}').contains(&c);
    assert!(!all[0].note.contains(bad), "{:?}", all[0].note);
    study.add(&words("a", "b"), None, now()).unwrap();
    assert_eq!(study.count().unwrap(), 1);
}

fn words(front: &str, back: &str) -> Words {
    Words {
        front: front.into(),
        back: back.into(),
        ..Words::default()
    }
}

#[test]
fn no_card_file_keeps_anybody_waiting() {
    let cases = [
        (
            "cards without end",
            many(LARGE, |n| format!("question {n}\tanswer {n}\tos exam\n")),
        ),
        (
            "the same card without end",
            "what is this?\ta card\n".repeat(LARGE / 21),
        ),
        (
            "one card",
            format!("what?\t{}\n", "long ".repeat(LARGE / 5)),
        ),
        ("only tabs", "\t".repeat(LARGE)),
        ("only new lines", "\n".repeat(LARGE)),
        (
            "a quote that never ends",
            format!("\"{}", "a\tb\n".repeat(LARGE / 4)),
        ),
        ("only quotes", "\"".repeat(LARGE)),
        (
            "tags in tags",
            format!("#html:true\nwhat?\t{}\n", "<div ".repeat(LARGE / 5)),
        ),
        (
            "only smaller-than",
            format!("#html:true\nwhat?\t{}\n", "<".repeat(LARGE)),
        ),
        (
            "only ampersands",
            format!("#html:true\nwhat?\t{}\n", "&".repeat(LARGE)),
        ),
        (
            "only sounds",
            format!("#html:true\nwhat?\t{}\n", "[sound:".repeat(LARGE / 7)),
        ),
        (
            "many tags",
            format!(
                "#tags column:3\na\tb\t{}\n",
                many(LARGE, |n| format!("t{n} "))
            ),
        ),
        ("many orders", "#separator:tab\n".repeat(LARGE / 15)),
        (
            "a long separator",
            format!("#separator:{}\na\tb\n", "x".repeat(LARGE)),
        ),
    ];
    let mut slow = Vec::new();
    std::thread::scope(|scope| {
        let runs: Vec<_> = cases
            .iter()
            .map(|(name, text)| {
                let run = scope.spawn(move || {
                    let folder = tempfile::tempdir().unwrap();
                    let path = folder.path().join("cards.txt");
                    fs::write(&path, text).unwrap();
                    let study = study(folder.path());
                    let start = Instant::now();
                    let result = study.import(&path, now()).map(|cards| cards.added);
                    let took = start.elapsed();
                    // Whatever came in can be asked and looked for.
                    study.next(now()).unwrap();
                    study.list("exam", 0, 40).unwrap();
                    (result.map_err(|problem| problem.to_string()), took)
                });
                (name, run)
            })
            .collect();
        for (name, run) in runs {
            let (result, took) = run.join().unwrap();
            println!("{:6.2} s  {name}: {result:?}", took.as_secs_f32());
            if took > PATIENCE {
                slow.push(name);
            }
        }
    });
    assert!(slow.is_empty(), "too slow: {slow:?}");
}

#[test]
fn files_that_only_have_the_name() {
    let folder = tempfile::tempdir().unwrap();
    let study = study(folder.path());
    let home = Home::ThisPc;
    fs::create_dir(folder.path().join("folder.ics")).unwrap();
    fs::write(folder.path().join("empty.ics"), "").unwrap();
    fs::write(
        folder.path().join("program.ics"),
        b"MZ\x90\0\x03\0\0\0\x04\0\0\0\xff\xff\0\0",
    )
    .unwrap();
    for name in [
        "folder.ics",
        "empty.ics",
        "program.ics",
        "missing.ics",
        "NUL",
        "a:b.ics",
    ] {
        let path = folder.path().join(name);
        let dates = study.import_deadlines(&path, &home, now()).unwrap_err();
        let cards = study.import(&path, now()).unwrap_err();
        for text in [dates.to_string(), cards.to_string()] {
            assert!(
                text.ends_with('.') && !text.contains("os error"),
                "{text:?}"
            );
        }
    }
}

/// Whatever the clock says, no card is lost, and none is asked without end.
#[test]
fn a_clock_that_jumps_loses_no_card() {
    let folder = tempfile::tempdir().unwrap();
    let study = study(folder.path());
    for n in 0..5 {
        study
            .add(&words(&format!("card {n}"), "x"), None, now())
            .unwrap();
    }
    let jumps = [
        "2027-01-11T18:00:00+01:00",
        // The battery of the clock is empty.
        "1970-01-01T00:00:00+00:00",
        "2027-01-11T19:00:00+01:00",
        // Somebody has typed a wrong year.
        "2099-12-31T23:59:59+14:00",
        "2027-01-12T18:00:00-12:00",
        "0001-01-01T00:00:00+00:00",
        "9999-12-30T00:00:00+00:00",
        "2027-01-13T18:00:00+01:00",
    ];
    for text in jumps {
        let now: Now = text.parse().unwrap();
        let mut answers = 0;
        while let Some(next) = study.next(now).unwrap() {
            assert!(
                next.days.iter().all(|days| (0..=36_500).contains(days)),
                "{text}: {next:?}"
            );
            study.answer(next.card.id, Grade::Good, now).unwrap();
            answers += 1;
            assert!(answers <= 50, "{text}: it asks without end");
        }
        study.today(now).unwrap();
        study.answered_today(now).unwrap();
        assert_eq!(study.count().unwrap(), 5, "{text}");
    }
    // The right time again. The cards come back in days, and not in the year 9999.
    let mut later: Now = "2027-01-13T18:00:00+01:00".parse().unwrap();
    let mut seen = 0;
    for _ in 0..120 {
        later += chrono::Duration::days(1);
        while let Some(next) = study.next(later).unwrap() {
            study.answer(next.card.id, Grade::Good, later).unwrap();
            seen += 1;
        }
    }
    assert!(seen >= 5, "only {seen} answers in four months");
}

const VICTIM: &str = "QUINTRAY_TEST_VICTIM";

/// Not a test: the program that is ended in the middle of its work by the next one.
#[test]
#[ignore = "it is started by the test below"]
fn answers_until_it_is_ended() {
    let Some(data) = std::env::var_os(VICTIM) else {
        return;
    };
    let study = study(Path::new(&data));
    println!("ready");
    for n in 0..=u32::MAX {
        let id = study
            .add(
                &words(&format!("{n} {}", std::process::id()), "x"),
                None,
                now(),
            )
            .unwrap();
        study.answer(id, Grade::Good, now()).unwrap();
        println!("kept {id}");
    }
}

#[test]
fn an_answer_that_was_kept_survives_a_sudden_end() {
    let folder = tempfile::tempdir().unwrap();
    let mut last = 0;
    for round in 0..12_u64 {
        let mut victim = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "answers_until_it_is_ended",
                "--ignored",
                "--nocapture",
            ])
            .env(VICTIM, folder.path())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        std::thread::sleep(Duration::from_millis(250 + round * 37));
        victim.kill().unwrap();
        let output = victim.wait_with_output().unwrap();
        let said = String::from_utf8_lossy(&output.stdout).into_owned();
        // The last line may be cut in the middle.
        let whole = said.rsplit_once('\n').map_or("", |(whole, _)| whole);
        let kept = whole
            .lines()
            .filter_map(|line| line.trim().strip_prefix("kept "));
        let kept: Vec<i64> = kept.map(|id| id.parse().unwrap()).collect();

        let study = study(folder.path());
        assert!(
            study.notice().is_none(),
            "round {round}: {:?}",
            study.notice()
        );
        let answered = study.answered_today(now()).unwrap();
        let mut about = String::new();
        for id in &kept {
            if !answered.iter().any(|card| card.id == *id) {
                write!(about, "{id} ").unwrap();
            }
        }
        assert!(
            about.is_empty(),
            "round {round}: these answers are gone: {about}"
        );
        // At most one card came in without its answer, and it is asked now.
        let today = study.today(now()).unwrap();
        assert!(
            today.new + today.new_later <= u32::try_from(round).unwrap() + 1,
            "{today:?}"
        );
        last = last.max(kept.last().copied().unwrap_or(0));
    }
    assert!(last > 12, "nothing was going on");
}
