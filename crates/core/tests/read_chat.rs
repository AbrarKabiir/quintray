//! Exported chats from WhatsApp and transcripts from Teams: every message is found on its day, and
//! every sentence at its second.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use common::library::{self, docx_of, paragraph, zip_of};
use common::{places, read_all};
use quintray_core::find::index::Place;
use quintray_core::find::read::{Answer, Found, Order, Skip, read};
use quintray_core::process::Cancel;
use tempfile::TempDir;

struct Desk(TempDir);

impl Desk {
    fn new() -> Self {
        Desk(tempfile::tempdir().unwrap())
    }

    fn file(&self, name: &str, bytes: impl AsRef<[u8]>) -> PathBuf {
        let path = self.0.path().join(name);
        fs::write(&path, bytes).unwrap();
        path
    }
}

fn one(path: &Path) -> Answer {
    read_all(&[path.to_owned()]).remove(0)
}

fn found(path: &Path) -> Found {
    match one(path) {
        Answer::Read(found) => found,
        other => panic!("{path:?}: {other:?}"),
    }
}

/// With an answer to the question whether the day comes first.
fn told(path: &Path, day_first: bool) -> Found {
    let order = Order {
        day_first: Some(day_first),
        ..Order::new(path)
    };
    let mut answer = None;
    read(
        &common::engines(),
        &[order],
        &Cancel::default(),
        &mut |_, a| answer = Some(a),
    )
    .unwrap();
    match answer {
        Some(Answer::Read(found)) => found,
        other => panic!("{path:?}: {other:?}"),
    }
}

fn day(text: &str) -> Vec<Place> {
    vec![Place::Day(text.to_owned())]
}

#[test]
fn both_phones_and_many_countries_are_understood() {
    let desk = Desk::new();
    // How the line before the message looks, and which day that is.
    let ways = [
        ("12/03/2026, 14:05 - ", "13/03/2026, 08:00 - "),
        ("12/03/26, 2:05 pm - ", "13/03/26, 8:00 am - "),
        ("3/12/26, 2:05\u{202f}PM - ", "3/13/26, 8:00\u{202f}AM - "),
        ("12.03.26, 14:05 - ", "13.03.26, 08:00 - "),
        ("12.3.2026 klo 14.05 - ", "13.3.2026 klo 8.00 - "),
        ("12-03-2026 14:05 - ", "13-03-2026 08:00 - "),
        ("2026-03-12 14:05 - ", "2026-03-13 08:00 - "),
        ("2026/3/12 下午2:05 - ", "2026/3/13 上午8:00 - "),
        ("2026. 3. 12. 오후 2:05 - ", "2026. 3. 13. 오전 8:00 - "),
        ("১২/০৩/২০২৬, ১৪:০৫ - ", "১৩/০৩/২০২৬, ০৮:০০ - "),
        ("12/3/2026, 2:05 p. m. - ", "13/3/2026, 8:00 a. m. - "),
        ("[12/03/2026, 14:05:33] ", "[13/03/2026, 08:00:01] "),
        (
            "[3/12/26, 2:05:33\u{202f}PM] ",
            "[3/13/26, 8:00:01\u{202f}AM] ",
        ),
        ("[12.03.26, 14:05:33] ", "[13.03.26, 08:00:01] "),
        ("[2026-03-12, 14:05:33] ", "[2026-03-13, 08:00:01] "),
        (
            "\u{200e}[12\u{200f}/3\u{200f}/2026, 2:05:33 م] ",
            "[13\u{200f}/3\u{200f}/2026, 8:00:01 ص] ",
        ),
    ];
    for (i, (first, second)) in ways.into_iter().enumerate() {
        let text = format!(
            "{first}Nadia: the banker's algorithm is in chapter 7\r\n\
             and the slides are online: see the portal\r\n\
             {second}Rafi Ahmed: ধন্যবাদ, কাল দেখা হবে\r\n"
        );
        let found = found(&desk.file(&format!("chat {i}.txt"), text));
        assert_eq!(
            places(&found, "banker's algorithm"),
            day("2026-03-12"),
            "{first}"
        );
        assert_eq!(places(&found, "portal"), day("2026-03-12"), "{first}");
        assert_eq!(places(&found, "কাল দেখা"), day("2026-03-13"), "{first}");
        assert_eq!(places(&found, "Rafi"), day("2026-03-13"), "{first}");
        assert!(!found.day_or_month, "{first}");
        // The clock is no text. Somebody who looks for "14" does not look for each afternoon.
        assert!(places(&found, "14").is_empty(), "{first}");
    }
}

#[test]
fn all_lines_decide_which_number_is_the_month() {
    let desk = Desk::new();
    // The first dates fit both ways. Only the last one tells.
    let late = "3/4/26, 14:05 - Nadia: first\n3/5/26, 14:05 - Rafi: second\n3/15/26, 9:00 - Nadia: third\n";
    let chat = found(&desk.file("late.txt", late));
    assert_eq!(places(&chat, "first"), day("2026-03-04"));
    assert!(!chat.day_or_month);

    // Time does not run backwards, so here the day must come first.
    let order = "03/04/2026, 14:05 - Nadia: first\n01/05/2026, 14:05 - Rafi: second\n02/06/2026, 9:00 - Nadia: third\n";
    let chat = found(&desk.file("order.txt", order));
    assert_eq!(places(&chat, "second"), day("2026-05-01"));
    assert!(!chat.day_or_month);

    // Nobody can know this one.
    let open = "03/04/2026, 14:05 - Nadia: first\n04/04/2026, 14:05 - Rafi: second\n";
    let path = desk.file("open.txt", open);
    let chat = found(&path);
    assert!(chat.day_or_month);
    assert_eq!(places(&chat, "first"), day("2026-04-03"));
    let chat = told(&path, false);
    assert_eq!(places(&chat, "first"), day("2026-03-04"));
    assert!(chat.day_or_month, "somebody may want to change the answer");

    // An answer for one chat does not change another that is clear.
    let chat = told(&desk.file("clear.txt", late), true);
    assert_eq!(places(&chat, "third"), day("2026-03-15"));

    // It is the same day in both ways.
    let same = "04/04/2026, 14:05 - Nadia: first\n04/04/2026, 15:05 - Rafi: second\n";
    assert!(!found(&desk.file("same.txt", same)).day_or_month);
}

#[test]
fn what_the_program_wrote_itself_is_left_out() {
    let desk = Desk::new();
    let text = "[12/03/2026, 14:05:33] Lab group: \u{200e}Messages and calls are end-to-end encrypted.\r\n\
        [12/03/2026, 14:05:40] Nadia: \u{200e}image omitted\r\n\
        [12/03/2026, 14:06:00] Nadia: that was the image\r\n\
        [13/03/2026, 09:00:00] Rafi: see [1] and 12/03/2026, too\r\n";
    let chat = found(&desk.file("_chat.txt", text));
    assert!(places(&chat, "encrypted").is_empty());
    assert_eq!(chat.pieces.len(), 2);
    assert_eq!(places(&chat, "image"), day("2026-03-12"));
    let android = "12/03/2026, 14:05 - Nadia added you\n12/03/2026, 14:05 - Nadia: <Media omitted>\n\
        12/03/2026, 14:06 - Nadia: IMG-20260312-WA0001.jpg (file attached)\nthe board\n";
    let chat = found(&desk.file("android.txt", android));
    assert!(places(&chat, "omitted").is_empty());
    assert_eq!(places(&chat, "WA0001"), day("2026-03-12"));
}

#[test]
fn other_texts_with_dates_are_no_chats() {
    let desk = Desk::new();
    for (name, text) in [
        (
            "server.log",
            "2026-03-12 14:05:33 - INFO: started\n2026-03-12 14:05:34 - INFO: ready\n",
        ),
        ("diary.txt", "12/03/2026\nToday was long: ready at last.\n"),
        (
            "plan.txt",
            "12/03/2026, 14:05 the exam\n13/03/2026, 14:05 ready\n",
        ),
        (
            "99.txt",
            "99/99/2026, 14:05 - Nadia: ready\n98/99/2026, 14:05 - Nadia: no\n",
        ),
    ] {
        let found = found(&desk.file(name, text));
        let line = 1 + text[..text.find("ready").unwrap()].matches('\n').count() as u32;
        assert_eq!(places(&found, "ready")[0], Place::Line(line), "{name}");
    }
}

#[test]
fn a_chat_is_found_inside_its_zip() {
    let desk = Desk::new();
    let text =
        "[12/03/2026, 14:05:33] Nadia: the banker's algorithm\n[13/03/2026, 14:05:33] Rafi: ok\n";
    let zip = desk.file(
        "WhatsApp Chat - Lab group.zip",
        zip_of(&[("00001-PHOTO-2026.jpg", "no photo"), ("_chat.txt", text)]),
    );
    let inside = found(&zip);
    assert_eq!(places(&inside, "banker's algorithm"), day("2026-03-12"));
    // The same chat without its photos is the same chat.
    assert_eq!(inside.hash, found(&desk.file("_chat.txt", text)).hash);
    let again = Order {
        known: Some(inside.hash),
        ..Order::new(&zip)
    };
    let mut answer = None;
    read(
        &common::engines(),
        &[again],
        &Cancel::default(),
        &mut |_, a| answer = Some(a),
    )
    .unwrap();
    assert_eq!(answer, Some(Answer::Same));

    let project = zip_of(&[("readme.txt", "How to build it"), ("main.c", "int main;")]);
    assert_eq!(
        one(&desk.file("project.zip", project)),
        Answer::Skipped(Skip::OtherKind)
    );
}

#[test]
fn every_sentence_of_a_transcript_has_its_second() {
    let desk = Desk::new();
    let mut vtt = "\u{feff}WEBVTT\r\n\r\nNOTE made by Teams\r\n\r\n".to_owned();
    for i in 0..200 {
        let (from, to) = (i * 7, i * 7 + 6);
        let clock = |s: u32| format!("{:02}:{:02}:{:02}.480", s / 3600, s / 60 % 60, s % 60);
        write!(
            vtt,
            "0b1e/{i}-0\r\n{} --> {} align:start\r\n<v Nadia Islam>sentence{i} about R&amp;D and\r\nmore</v>\r\n\r\n",
            clock(from),
            clock(to)
        )
        .unwrap();
    }
    let teams = found(&desk.file("Lab meeting.vtt", &vtt));
    for i in [0, 1, 8, 9, 100, 199] {
        assert_eq!(
            places(&teams, &format!("sentence{i}")),
            [Place::Second(i * 7)],
            "{i}"
        );
    }
    assert!(!places(&teams, "R&D and more").is_empty());
    assert!(places(&teams, "align").is_empty() && places(&teams, "NOTE made").is_empty());
    assert!(!places(&teams, "Nadia Islam").is_empty());

    // Hours may be missing, and names too.
    let short = "WEBVTT - a title\n\n00:05.000 --> 00:07.000\nhello there\n\n01:10.000 --> 01:12.000\n- goodbye\n";
    let found = found(&desk.file("short.vtt", short));
    assert_eq!(places(&found, "hello"), [Place::Second(5)]);
    assert_eq!(places(&found, "goodbye"), [Place::Second(70)]);
}

#[test]
fn a_transcript_from_teams_in_word_is_understood_in_both_forms() {
    let desk = Desk::new();
    let lines = |lines: &[&str]| -> String {
        let runs = lines
            .iter()
            .map(|line| format!("<w:t xml:space=\"preserve\">{line}</w:t>"));
        format!(
            "<w:p><w:r>{}</w:r></w:p>",
            runs.collect::<Vec<_>>().join("<w:br/>")
        )
    };
    let first = [
        lines(&[
            "0:0:0.0 --&gt; 0:0:3.520",
            "Nadia Islam",
            "Good morning everybody.",
        ]),
        lines(&[
            "0:0:4.10 --&gt; 0:0:9.0",
            "Rafi Ahmed",
            "Today the banker's algorithm.",
        ]),
        lines(&["0:1:14.0 --&gt; 0:1:19.0", "Nadia Islam", "Any questions?"]),
    ];
    let second = [
        paragraph("Lab meeting-20260312_100000-Meeting Recording"),
        paragraph("March 12, 2026, 10:00AM"),
        paragraph("1m 20s"),
        lines(&["Nadia Islam   0:00", "Good morning everybody."]),
        lines(&["Rafi Ahmed   0:04", "Today the banker's algorithm."]),
        lines(&["Nadia Islam   1:14", "Any questions?"]),
    ];
    let third = [
        paragraph("Nadia Islam   0:00"),
        paragraph("Good morning everybody."),
        paragraph("Rafi Ahmed   0:04"),
        paragraph("Today the banker's algorithm."),
        paragraph("Nadia Islam   1:14"),
        paragraph("Any questions?"),
    ];
    for (i, body) in [&first[..], &second[..], &third[..]]
        .into_iter()
        .enumerate()
    {
        let found = found(&desk.file(&format!("meeting {i}.docx"), docx_of(&body.concat())));
        assert_eq!(
            places(&found, "banker's algorithm"),
            [Place::Second(4)],
            "{i}"
        );
        assert_eq!(places(&found, "Any questions"), [Place::Second(74)], "{i}");
        assert!(!places(&found, "Rafi Ahmed").is_empty(), "{i}");
    }
    // A timetable has times too.
    let plan = [
        "Lunch  12:30",
        "in the hall",
        "Exam  14:00",
        "in room 4",
        "Tea  16:15",
        "outside",
    ];
    let body: String = plan.map(paragraph).concat();
    let found = found(&desk.file("plan.docx", docx_of(&body)));
    assert_eq!(places(&found, "room"), [Place::Paragraph(4)]);
}

#[test]
fn the_planted_words_are_found_on_their_day_and_at_their_second() {
    let folder = tempfile::tempdir().unwrap();
    let all = library::fill(folder.path(), 200);
    let mut seen = 0;
    for planted in all {
        let Some((word, place)) = &planted.word else {
            continue;
        };
        if matches!(place, Place::Day(_) | Place::Second(_)) {
            assert_eq!(
                places(&found(&planted.path), word),
                std::slice::from_ref(place)
            );
            seen += 1;
        }
    }
    assert_eq!(seen, 16);
}

#[test]
fn strange_and_damaged_ones_do_no_harm() {
    let desk = Desk::new();
    let head = "12/03/2026, 14:05 - Nadia: ";
    let long = "word ".repeat(100_000);
    let endless = format!("{head}{long}\n{head}the end of it\n");
    let chat = found(&desk.file("long.txt", endless));
    assert_eq!(places(&chat, "the end of it"), day("2026-03-12"));
    for (name, text) in [
        ("a.vtt", "WEBVTT"),
        ("b.vtt", "WEBVTT\n\n99:99:99.999 --> x\n\n"),
        ("c.vtt", "WEBVTT\n\n00:00:01.000 --> 00:00:02.000\n<v \n"),
        (
            "d.txt",
            "12/03/2026, 14:05 - Nadia: \u{200e}image omitted\n",
        ),
    ] {
        assert_eq!(
            one(&desk.file(name, text)),
            Answer::Skipped(Skip::NoWords),
            "{name}"
        );
    }
    let huge = "WEBVTT\n\n99999999999:59:59.000 --> 00:00:02.000\nstill here\n";
    assert_eq!(
        places(&found(&desk.file("e.vtt", huge)), "still here").len(),
        1
    );
}
