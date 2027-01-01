//! Deadlines from a calendar file. Every one of them has to show the right hour.
#![allow(clippy::unwrap_used, reason = "test code")]

use std::fs;

use chrono::{DateTime, Duration, FixedOffset};
use proptest::prelude::*;
use quintray_core::study::cards::Study;
use quintray_core::study::deadlines::{Deadline, Home, NewDates};

type Now = DateTime<FixedOffset>;

fn now() -> Now {
    "2027-01-11T18:00:00+01:00".parse().unwrap()
}

fn berlin() -> Home {
    Home::named("Europe/Berlin").unwrap()
}

struct Desk {
    folder: tempfile::TempDir,
    study: Study,
}

impl Desk {
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let study = Study::open(folder.path(), now()).unwrap();
        Desk { folder, study }
    }

    fn import(&self, lines: &str) -> NewDates {
        self.try_import(&calendar(lines)).unwrap()
    }

    fn try_import(&self, text: &str) -> Result<NewDates, String> {
        let path = self.folder.path().join("calendar.ics");
        fs::write(&path, text).unwrap();
        let result = self.study.import_deadlines(&path, &berlin(), now());
        assert_eq!(fs::read(&path).unwrap(), text.as_bytes());
        result.map_err(|error| error.to_string())
    }

    fn all(&self) -> Vec<Deadline> {
        self.study.deadlines(&berlin(), now()).unwrap()
    }

    /// "2027-01-14 23:59 Networks lab 3"
    fn lines(&self) -> Vec<String> {
        self.all().iter().map(line).collect()
    }
}

fn line(one: &Deadline) -> String {
    let time = one
        .time
        .map_or("all day".into(), |time| time.format("%H:%M").to_string());
    format!("{} {time} {}", one.day, one.title)
}

fn calendar(lines: &str) -> String {
    let text = format!(
        "BEGIN:VCALENDAR\nVERSION:2.0\nPRODID:-//test\n{}\nEND:VCALENDAR\n",
        lines.trim()
    );
    text.replace('\n', "\r\n")
}

fn event(uid: &str, title: &str, more: &str) -> String {
    format!("BEGIN:VEVENT\nUID:{uid}\nSUMMARY:{title}\n{more}\nEND:VEVENT\n")
}

#[test]
fn every_way_to_write_a_time_gives_the_right_hour() {
    for (start, hoped) in [
        // The world's time. Berlin is one hour ahead in winter and two in summer.
        ("DTSTART:20270114T225900Z", "2027-01-14 23:59"),
        ("DTSTART:20270714T215900Z", "2027-07-14 23:59"),
        // A named zone
        (
            "DTSTART;TZID=Europe/Berlin:20270114T235900",
            "2027-01-14 23:59",
        ),
        (
            "DTSTART;TZID=Asia/Dhaka:20270115T045900",
            "2027-01-14 23:59",
        ),
        (
            "DTSTART;TZID=\"America/New_York\":20270714T175900",
            "2027-07-14 23:59",
        ),
        // The names that Windows and Outlook use
        (
            "DTSTART;TZID=W. Europe Standard Time:20270714T235900",
            "2027-07-14 23:59",
        ),
        (
            "DTSTART;TZID=Bangladesh Standard Time:20270115T045900",
            "2027-01-14 23:59",
        ),
        // Names with something in front, as Evolution and Thunderbird write them
        (
            "DTSTART;TZID=/freeassociation.sourceforge.net/Asia/Dhaka:20270115T045900",
            "2027-01-14 23:59",
        ),
        // No zone at all: the clock on the wall
        ("DTSTART:20270114T235900", "2027-01-14 23:59"),
        // A whole day is the same day everywhere
        ("DTSTART;VALUE=DATE:20270114", "2027-01-14 all day"),
    ] {
        let desk = Desk::new();
        let said = desk.import(&event("1", "Lab", start));
        assert_eq!((said.added, said.unknown_zone), (1, 0), "{start}");
        assert_eq!(desk.lines(), [format!("{hoped} Lab")], "{start}");
    }
}

#[test]
fn a_zone_that_only_the_file_explains_is_understood() {
    let zone = "BEGIN:VTIMEZONE
TZID:Our university
BEGIN:STANDARD
DTSTART:19701025T030000
RRULE:FREQ=YEARLY;BYDAY=-1SU;BYMONTH=10
TZOFFSETFROM:+0300
TZOFFSETTO:+0200
END:STANDARD
BEGIN:DAYLIGHT
DTSTART:19700329T020000
RRULE:FREQ=YEARLY;BYDAY=-1SU;BYMONTH=3
TZOFFSETFROM:+0200
TZOFFSETTO:+0300
END:DAYLIGHT
END:VTIMEZONE
";
    let desk = Desk::new();
    let winter = event("1", "Winter", "DTSTART;TZID=Our university:20270115T005900");
    let summer = event("2", "Summer", "DTSTART;TZID=Our university:20270715T005900");
    let said = desk.import(&format!("{zone}{winter}{summer}"));
    assert_eq!(said.unknown_zone, 0);
    assert_eq!(
        desk.lines(),
        ["2027-01-14 23:59 Winter", "2027-07-14 23:59 Summer"]
    );
    // Nobody explains this one, so the time counts as ours, and the page says so.
    let desk = Desk::new();
    let said = desk.import(&event(
        "1",
        "Lab",
        "DTSTART;TZID=Mars/Olympus:20270114T235900",
    ));
    assert_eq!(said.unknown_zone, 1);
    assert_eq!(desk.lines(), ["2027-01-14 23:59 Lab"]);
}

#[test]
fn a_calendar_as_moodle_writes_it() {
    let desk = Desk::new();
    let long = "BEGIN:VEVENT
UID:4711@moodle.example.edu
SUMMARY:Networks lab 3 is due
DESCRIPTION:Hand in one ZIP file.\\n\\nGroups of two\\, at most\\; see the for
 um.
CLASS:PUBLIC
LAST-MODIFIED:20270105T101112Z
DTSTAMP:20270106T080910Z
DTSTART:20270114T225900Z
DTEND:20270114T225900Z
CATEGORIES:NET-1
END:VEVENT";
    let said = desk.import(long);
    assert_eq!(said.added, 1);
    let one = &desk.all()[0];
    assert_eq!(line(one), "2027-01-14 23:59 Networks lab 3 is due");
    assert_eq!(
        one.note,
        "Hand in one ZIP file.\n\nGroups of two, at most; see the forum."
    );
    assert_eq!(one.subject, "NET-1");
    assert!(!one.is_done && !one.is_over && !one.repeats);
}

#[test]
fn dates_that_repeat_keep_their_hour_in_summer() {
    let desk = Desk::new();
    let said = desk.import(&event(
        "1",
        "Quiz",
        "DTSTART;TZID=Europe/Berlin:20270315T100000\nRRULE:FREQ=WEEKLY;UNTIL=20270412T080000Z\nEXDATE;TZID=Europe/Berlin:20270405T100000",
    ));
    assert_eq!(said.added, 4);
    // The clocks change on 28 March. The last Monday is included, and Easter Monday is not.
    assert_eq!(
        desk.lines(),
        [
            "2027-03-15 10:00 Quiz",
            "2027-03-22 10:00 Quiz",
            "2027-03-29 10:00 Quiz",
            "2027-04-12 10:00 Quiz"
        ]
    );
    assert!(desk.all()[0].repeats);
}

#[test]
fn whole_days_and_extra_dates_repeat_too() {
    let desk = Desk::new();
    desk.import(&event(
        "1",
        "Report",
        "DTSTART;VALUE=DATE:20270201\nRRULE:FREQ=MONTHLY;COUNT=3\nEXDATE;VALUE=DATE:20270301\nRDATE;VALUE=DATE:20270310",
    ));
    assert_eq!(
        desk.lines(),
        [
            "2027-02-01 all day Report",
            "2027-03-10 all day Report",
            "2027-04-01 all day Report"
        ]
    );
}

#[test]
fn a_date_without_an_end_stops_after_a_year() {
    let desk = Desk::new();
    let daily = event("1", "Walk", "DTSTART:20200101T080000Z\nRRULE:FREQ=DAILY");
    let said = desk.import(&daily);
    assert!((365..=450).contains(&said.added), "{said:?}");
    let all = desk.all();
    assert!(all[0].day >= now().date_naive() - Duration::days(8));
    // Every second would be 31 million.
    let desk = Desk::new();
    let mad = event("1", "Tick", "DTSTART:20270101T080000Z\nRRULE:FREQ=SECONDLY");
    assert!(desk.import(&mad).added <= 500);
}

#[test]
fn one_date_of_many_was_moved_or_cancelled() {
    let desk = Desk::new();
    let all = event(
        "1",
        "Quiz",
        "DTSTART;TZID=Europe/Berlin:20270201T100000\nRRULE:FREQ=WEEKLY;COUNT=4",
    );
    let moved = event(
        "1",
        "Quiz in room 5",
        "RECURRENCE-ID;TZID=Europe/Berlin:20270208T100000\nDTSTART;TZID=Europe/Berlin:20270209T140000",
    );
    let cancelled = event(
        "1",
        "Quiz",
        "RECURRENCE-ID:20270215T090000Z\nDTSTART:20270215T090000Z\nSTATUS:CANCELLED",
    );
    desk.import(&format!("{all}{moved}{cancelled}"));
    assert_eq!(
        desk.lines(),
        [
            "2027-02-01 10:00 Quiz",
            "2027-02-09 14:00 Quiz in room 5",
            "2027-02-22 10:00 Quiz"
        ]
    );
}

#[test]
fn the_same_file_twice_changes_nothing() {
    let desk = Desk::new();
    let file = event("1", "Lab", "DTSTART:20270114T225900Z")
        + &event(
            "2",
            "Quiz",
            "DTSTART:20270120T090000Z\nRRULE:FREQ=WEEKLY;COUNT=3",
        );
    let said = desk.import(&file);
    assert_eq!((said.added, said.changed, said.already), (4, 0, 0));
    let before = desk.all();
    desk.study.finish(before[0].id, true).unwrap();
    let said = desk.import(&file);
    assert_eq!((said.added, said.changed, said.already), (0, 0, 4));
    let after = desk.all();
    assert!(after[0].is_done, "what is done stays done");
    let ids = |all: &[Deadline]| all.iter().map(|one| one.id).collect::<Vec<_>>();
    assert_eq!(ids(&before), ids(&after));
}

#[test]
fn a_newer_file_moves_and_cancels() {
    let desk = Desk::new();
    let old = event("1", "Lab", "DTSTART:20270114T225900Z")
        + &event("2", "Essay", "DTSTART:20270115T225900Z")
        + &event("3", "Talk", "DTSTART:20270116T090000Z");
    desk.import(&old);
    desk.study.finish(desk.all()[0].id, true).unwrap();
    // The portal shows only the next weeks, so what is missing was not cancelled.
    let new = event("1", "Lab", "SEQUENCE:1\nDTSTART:20270121T225900Z")
        + &event("2", "Essay", "DTSTART:20270115T225900Z\nSTATUS:CANCELLED");
    let said = desk.import(&new);
    assert_eq!((said.added, said.changed, said.cancelled), (0, 1, 1));
    assert_eq!(
        desk.lines(),
        ["2027-01-16 10:00 Talk", "2027-01-21 23:59 Lab"]
    );
    // A new date is a new chance to miss it.
    assert!(!desk.all()[1].is_done);
}

#[test]
fn what_is_over_stays_for_a_week_and_then_goes() {
    let desk = Desk::new();
    let said = desk.import(
        &(event("1", "Long ago", "DTSTART:20261201T090000Z")
            + &event("2", "Yesterday", "DTSTART:20270110T090000Z")
            + &event("3", "This morning", "DTSTART:20270111T090000Z")
            + &event("4", "Tonight", "DTSTART:20270111T225900Z")
            + &event("5", "Today", "DTSTART;VALUE=DATE:20270111")),
    );
    assert_eq!((said.added, said.over), (4, 1));
    let over: Vec<_> = desk
        .all()
        .iter()
        .map(|one| (one.title.clone(), one.is_over))
        .collect();
    let hoped = [
        ("Yesterday", true),
        ("This morning", true),
        ("Tonight", false),
        ("Today", false),
    ];
    assert_eq!(over, hoped.map(|(title, over)| (title.to_owned(), over)));
    assert_eq!(desk.study.deadlines_today(&berlin(), now()).unwrap(), 2);
    let tonight = desk.all()[2].id;
    desk.study.finish(tonight, true).unwrap();
    assert_eq!(desk.study.deadlines_today(&berlin(), now()).unwrap(), 1);
    desk.study.finish(tonight, false).unwrap();
    assert_eq!(desk.study.deadlines_today(&berlin(), now()).unwrap(), 2);
    let later = now() + Duration::days(9);
    assert!(desk.study.deadlines(&berlin(), later).unwrap().is_empty());
}

#[test]
fn a_date_that_is_no_deadline_can_be_left_out_for_good() {
    let desk = Desk::new();
    let file = event(
        "1",
        "Lecture",
        "DTSTART:20270112T090000Z\nRRULE:FREQ=WEEKLY;COUNT=5",
    ) + &event("2", "Lab", "DTSTART:20270114T225900Z");
    desk.import(&file);
    let lecture = desk.all()[0].id;
    // All of its dates go together.
    desk.study.leave_out(lecture, true).unwrap();
    assert_eq!(desk.lines(), ["2027-01-14 23:59 Lab"]);
    desk.import(&file);
    assert_eq!(
        desk.all().len(),
        1,
        "it does not come back with the next file"
    );
    desk.study.leave_out(lecture, false).unwrap();
    assert_eq!(desk.all().len(), 6);
    assert!(desk.study.finish(12345, true).is_err());
}

#[test]
fn things_to_do_count_by_their_due_date() {
    let desk = Desk::new();
    let said = desk.import(
        "BEGIN:VTODO\nUID:1\nSUMMARY:Essay\nDTSTART:20270101T090000Z\nDUE:20270115T225900Z\nEND:VTODO\nBEGIN:VTODO\nUID:2\nSUMMARY:Some day\nEND:VTODO\nBEGIN:VTODO\nUID:3\nSUMMARY:Done already\nDUE:20270116T225900Z\nSTATUS:COMPLETED\nEND:VTODO",
    );
    assert_eq!((said.added, said.unclear), (2, 1));
    assert_eq!(
        desk.lines(),
        ["2027-01-15 23:59 Essay", "2027-01-16 23:59 Done already"]
    );
    assert!(desk.all()[1].is_done);
}

#[test]
fn a_damaged_entry_does_not_spoil_the_others() {
    let desk = Desk::new();
    let bad = [
        event("a", "No date", ""),
        event("b", "Nonsense", "DTSTART:tomorrow"),
        event("c", "31 February", "DTSTART:20270231T090000Z"),
        "BEGIN:VEVENT\nUID:d\nSUMMARY:Cut o".to_owned(),
    ];
    let good = event("1", "Lab", "DTSTART:20270114T225900Z");
    let rule = event(
        "2",
        "Odd rule",
        "DTSTART:20270115T225900Z\nRRULE:FREQ=SOMETIMES",
    );
    let nameless = "BEGIN:VEVENT\nDTSTART:20270116T225900Z\nEND:VEVENT\n";
    let said = desk.import(&format!(
        "{}{}{}{good}{rule}{nameless}{}",
        bad[0], bad[1], bad[2], bad[3]
    ));
    assert_eq!((said.added, said.unclear), (3, 5), "{said:?}");
    assert_eq!(
        desk.lines(),
        [
            "2027-01-14 23:59 Lab",
            "2027-01-15 23:59 Odd rule",
            "2027-01-16 23:59 A date without a name"
        ]
    );
}

#[test]
fn a_file_that_is_no_calendar_says_so() {
    let desk = Desk::new();
    for text in [
        "",
        "just a text",
        "BEGIN:VCALENDAR\nEND:VCALENDAR",
        "PK\u{3}\u{4}\0\0\0",
    ] {
        let error = desk.try_import(text).unwrap_err();
        assert!(error.contains("no dates"), "{error}");
    }
    // Lines that end as on Linux, a mark at the start, and small letters are fine.
    let text = format!(
        "\u{feff}{}",
        calendar(&event("1", "Lab", "DTSTART:20270114T225900Z")).replace("\r\n", "\n")
    );
    assert_eq!(desk.try_import(&text).unwrap().added, 1);
}

#[test]
fn a_time_that_does_not_exist_is_moved_and_one_that_exists_twice_is_the_first() {
    let desk = Desk::new();
    let skipped = event("1", "Skipped", "DTSTART;TZID=Europe/Berlin:20270328T023000");
    let twice = event("2", "Twice", "DTSTART;TZID=Europe/Berlin:20271031T023000");
    desk.import(&(skipped + &twice));
    assert_eq!(
        desk.lines(),
        ["2027-03-28 03:30 Skipped", "2027-10-31 02:30 Twice"]
    );
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(300))]

    /// Whatever stands in the file: it is read or refused, but nothing breaks.
    #[test]
    fn odd_files_do_no_harm(
        lines in prop::collection::vec(prop_oneof![
            Just("BEGIN:VEVENT".to_owned()), Just("END:VEVENT".to_owned()),
            Just("BEGIN:VALARM".to_owned()), Just("END:VALARM".to_owned()),
            Just("BEGIN:VTIMEZONE".to_owned()), Just("END:VTIMEZONE".to_owned()),
            Just("DTSTART:20270114T225900Z".to_owned()),
            "DTSTART(;TZID=[A-Za-z/]{0,9})?:[0-9TZ]{0,16}",
            "RRULE:FREQ=(DAILY|YEARLY|MINUTELY);(INTERVAL|COUNT|BYDAY|BYMONTH|UNTIL|BYSETPOS)=[-0-9A-Z,]{0,9}",
            "(EXDATE|RDATE|RECURRENCE-ID):[0-9TZ,]{0,20}",
            "(UID|SUMMARY|SEQUENCE|STATUS):.{0,12}",
            ".{0,30}",
        ], 0..25)
    ) {
        let desk = Desk::new();
        let _ = desk.try_import(&calendar(&lines.join("\n")));
        let all = desk.all();
        prop_assert!(all.len() <= 10_000);
    }
}
