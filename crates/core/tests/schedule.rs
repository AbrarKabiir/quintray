//! When a card comes back. The tests hold the clock.
#![allow(clippy::unwrap_used, reason = "test code")]

use std::path::Path;

use chrono::{DateTime, Duration, FixedOffset, NaiveDate};
use proptest::prelude::*;
use quintray_core::study::cards::{Study, Words};
use quintray_core::study::schedule::{Aim, Grade, Next, Today};

type Now = DateTime<FixedOffset>;

fn at(text: &str) -> Now {
    text.parse().unwrap()
}

fn date(text: &str) -> NaiveDate {
    text.parse().unwrap()
}

fn with_cards(data: &Path, count: usize, now: Now) -> (Study, Vec<i64>) {
    let study = Study::open(data, now).unwrap();
    let add = |n| {
        let words = Words {
            front: format!("card {n}"),
            back: "x".into(),
            ..Words::default()
        };
        study.add(&words, None, now).unwrap()
    };
    let ids = (0..count).map(add).collect();
    (study, ids)
}

/// Answers everything that is there today, and says which cards it was.
fn all_of_today(study: &Study, now: Now, grade: Grade) -> Vec<i64> {
    let mut seen = Vec::new();
    while let Some(next) = study.next(now).unwrap() {
        seen.push(next.card.id);
        study.answer(next.card.id, grade, now).unwrap();
        assert!(seen.len() < 1000, "it never ends");
    }
    seen
}

#[test]
fn a_new_card_comes_back_as_fsrs_says() {
    let data = tempfile::tempdir().unwrap();
    let now = at("2027-01-11T18:00:00+01:00");
    let (study, ids) = with_cards(data.path(), 4, now);
    let next = study.next(now).unwrap().unwrap();
    // The numbers are those in the documentation of the crate: 0.6, 4.8 and 53.9 days.
    assert_eq!(next.days, [0, 1, 5, 54]);
    let said: Vec<_> = ids
        .iter()
        .zip([Grade::Again, Grade::Hard, Grade::Good, Grade::Easy])
        .map(|(id, grade)| study.answer(*id, grade, now).unwrap())
        .collect();
    let day = date("2027-01-11");
    assert_eq!(said[0], day);
    assert_eq!(said[1], date("2027-01-12"));
    assert_eq!(said[2], date("2027-01-16"));
    assert_eq!(said[3], date("2027-03-06"));
}

#[test]
fn what_is_known_well_stays_away_longer_each_time() {
    let data = tempfile::tempdir().unwrap();
    let mut now = at("2027-01-11T18:00:00+01:00");
    let (study, ids) = with_cards(data.path(), 1, now);
    let mut waits = Vec::new();
    for _ in 0..5 {
        let back = study.answer(ids[0], Grade::Good, now).unwrap();
        let wait = (back - now.date_naive()).num_days();
        waits.push(wait);
        now += Duration::days(wait);
        assert_eq!(study.next(now).unwrap().unwrap().card.id, ids[0]);
    }
    assert!(waits.is_sorted_by(|a, b| a < b), "{waits:?}");
    // Forgetting makes the way shorter again, but not as short as for a new card.
    study.answer(ids[0], Grade::Again, now).unwrap();
    let after = study.next(now).unwrap().unwrap().days;
    assert!(after[2] < waits[4], "{after:?} after {waits:?}");
    // Never more than a year, so that nothing is lost out of sight.
    let mut last = 0;
    for _ in 0..20 {
        let back = study.answer(ids[0], Grade::Easy, now).unwrap();
        last = (back - now.date_naive()).num_days();
        now += Duration::days(last);
    }
    assert_eq!(last, 365);
}

#[test]
fn a_day_ends_at_four_in_the_morning() {
    let data = tempfile::tempdir().unwrap();
    let evening = at("2027-01-11T23:50:00+01:00");
    let (study, ids) = with_cards(data.path(), 2, evening);
    study.answer(ids[0], Grade::Hard, evening).unwrap();
    let night = at("2027-01-12T00:20:00+01:00");
    study.answer(ids[1], Grade::Hard, night).unwrap();
    // Both belong to Monday, so both are there on Tuesday, but not at half past three.
    assert!(
        study
            .next(at("2027-01-12T03:59:59+01:00"))
            .unwrap()
            .is_none()
    );
    let morning = at("2027-01-12T04:00:00+01:00");
    assert_eq!(study.today(morning).unwrap().due, 2);
}

#[test]
fn summer_time_moves_no_card() {
    // In Berlin the night of 28 March 2027 has 23 hours, and the one of 31 October 25.
    for (before, after) in [
        ("2027-03-27T22:00:00+01:00", "2027-03-28T04:00:00+02:00"),
        ("2027-10-30T22:00:00+02:00", "2027-10-31T04:00:00+01:00"),
    ] {
        let data = tempfile::tempdir().unwrap();
        let (study, ids) = with_cards(data.path(), 1, at(before));
        study.answer(ids[0], Grade::Hard, at(before)).unwrap();
        let early = at(after) - Duration::seconds(1);
        assert!(study.next(early).unwrap().is_none());
        assert!(study.next(at(after)).unwrap().is_some());
    }
}

#[test]
fn a_flight_to_another_country_loses_no_card() {
    let data = tempfile::tempdir().unwrap();
    let dhaka = at("2027-01-11T20:00:00+06:00");
    let (study, ids) = with_cards(data.path(), 1, dhaka);
    study.answer(ids[0], Grade::Hard, dhaka).unwrap();
    // Ten hours later it is still the same day in New York.
    let new_york = at("2027-01-11T19:00:00-05:00");
    let today = study.today(new_york).unwrap();
    assert!(!today.clock_is_behind);
    assert_eq!((today.due, today.next), (0, Some(date("2027-01-12"))));
    assert!(
        study
            .next(at("2027-01-12T08:00:00-05:00"))
            .unwrap()
            .is_some()
    );
}

#[test]
fn a_card_that_was_wrong_comes_back_the_same_day_but_not_at_once() {
    let data = tempfile::tempdir().unwrap();
    let now = at("2027-01-11T18:00:00+01:00");
    let (study, ids) = with_cards(data.path(), 3, now);
    let next = |now: Now| study.next(now).unwrap().map(|next| next.card.id);
    assert_eq!(next(now), Some(ids[0]));
    study.answer(ids[0], Grade::Again, now).unwrap();
    assert_eq!(next(now), Some(ids[1]), "the others come first");
    // After ten minutes it is more important than a card that is new.
    assert_eq!(next(now + Duration::minutes(10)), Some(ids[0]));
    study.answer(ids[1], Grade::Good, now).unwrap();
    study.answer(ids[2], Grade::Good, now).unwrap();
    assert_eq!(
        next(now),
        Some(ids[0]),
        "nothing else is left, so nobody waits"
    );
    let today = study.today(now).unwrap();
    assert_eq!((today.due, today.new, today.answered), (1, 0, 2));
    study.answer(ids[0], Grade::Good, now).unwrap();
    assert_eq!(next(now), None);
    assert_eq!(study.today(now).unwrap().answered, 3);
}

#[test]
fn not_too_many_new_cards_come_on_one_day() {
    let data = tempfile::tempdir().unwrap();
    let mut now = at("2027-01-11T18:00:00+01:00");
    let (study, ids) = with_cards(data.path(), 50, now);
    let today = study.today(now).unwrap();
    assert_eq!((today.new, today.new_later), (20, 30));
    assert_eq!(all_of_today(&study, now, Grade::Easy), ids[..20]);
    let done = study.today(now).unwrap();
    assert_eq!((done.new, done.answered, done.new_later), (0, 20, 30));
    assert_eq!(
        done.next,
        Some(date("2027-01-12")),
        "new ones come tomorrow"
    );
    now += Duration::days(1);
    study
        .set_aim(Aim {
            new_a_day: 5,
            ..study.aim().unwrap()
        })
        .unwrap();
    assert_eq!(all_of_today(&study, now, Grade::Easy), ids[20..25]);
    study
        .set_aim(Aim {
            new_a_day: 0,
            ..study.aim().unwrap()
        })
        .unwrap();
    now += Duration::days(1);
    assert!(study.next(now).unwrap().is_none());
}

#[test]
fn whoever_wants_to_know_more_sees_the_cards_more_often() {
    let data = tempfile::tempdir().unwrap();
    let now = at("2027-01-11T18:00:00+01:00");
    let (study, _) = with_cards(data.path(), 1, now);
    let mut waits = Vec::new();
    for known in [95, 90, 80] {
        study
            .set_aim(Aim {
                known,
                ..study.aim().unwrap()
            })
            .unwrap();
        waits.push(study.next(now).unwrap().unwrap().days[2]);
    }
    assert!(waits.is_sorted_by(|a, b| a < b), "{waits:?}");
    // Nonsense is moved to the next number that makes sense.
    study
        .set_aim(Aim {
            known: 100,
            new_a_day: 100_000,
        })
        .unwrap();
    let aim = study.aim().unwrap();
    assert_eq!(
        aim,
        Aim {
            known: 97,
            new_a_day: 999
        }
    );
}

#[test]
fn an_answer_can_be_taken_back() {
    let data = tempfile::tempdir().unwrap();
    let now = at("2027-01-11T18:00:00+01:00");
    let (study, ids) = with_cards(data.path(), 2, now);
    let before: (Today, Option<Next>) = (study.today(now).unwrap(), study.next(now).unwrap());
    study.answer(ids[0], Grade::Again, now).unwrap();
    study
        .answer(ids[0], Grade::Easy, now + Duration::minutes(1))
        .unwrap();
    let later = now + Duration::minutes(2);
    assert_eq!(study.take_back(later).unwrap(), Some(ids[0]));
    assert_eq!(study.next(later).unwrap().unwrap().card.id, ids[1]);
    assert_eq!(study.take_back(later).unwrap(), Some(ids[0]));
    assert_eq!(
        (study.today(now).unwrap(), study.next(now).unwrap()),
        before
    );
    assert_eq!(study.take_back(later).unwrap(), None);
    // Yesterday stays as it was.
    study.answer(ids[0], Grade::Good, now).unwrap();
    assert_eq!(study.take_back(now + Duration::days(1)).unwrap(), None);
}

#[test]
fn a_deleted_card_is_not_asked() {
    let data = tempfile::tempdir().unwrap();
    let now = at("2027-01-11T18:00:00+01:00");
    let (study, ids) = with_cards(data.path(), 2, now);
    study.answer(ids[0], Grade::Again, now).unwrap();
    study.delete(ids[0], now).unwrap();
    assert_eq!(study.today(now).unwrap().due, 0);
    assert_eq!(study.next(now).unwrap().unwrap().card.id, ids[1]);
    assert!(study.answer(ids[0], Grade::Good, now).is_err());
    // Its answer cannot be taken back, because nobody would see it.
    assert_eq!(study.take_back(now).unwrap(), None);
}

#[test]
fn a_clock_that_is_wrong_is_noticed_and_does_no_harm() {
    let data = tempfile::tempdir().unwrap();
    let now = at("2027-01-11T18:00:00+01:00");
    let (study, ids) = with_cards(data.path(), 2, now);
    study.answer(ids[0], Grade::Good, now).unwrap();
    // The battery on the board is empty, and the PC believes that it is 2020.
    let wrong = at("2020-01-01T00:05:00+01:00");
    let today = study.today(wrong).unwrap();
    assert!(today.clock_is_behind);
    // Looking changes nothing.
    assert_eq!(study.today(now).unwrap().next, Some(date("2027-01-16")));

    // The other way: the clock was a year ahead, and somebody learned.
    let ahead = at("2028-06-01T12:00:00+01:00");
    study.answer(ids[0], Grade::Good, ahead).unwrap();
    study.answer(ids[1], Grade::Good, ahead).unwrap();
    let today = study.today(now).unwrap();
    assert!(today.clock_is_behind);
    // The cards do not disappear until 2028.
    assert_eq!(today.due, 2);
    for _ in 0..2 {
        let next = study.next(now).unwrap().unwrap();
        study.answer(next.card.id, Grade::Good, now).unwrap();
    }
    let today = study.today(now).unwrap();
    assert!(!today.clock_is_behind && today.due == 0);
    assert!(today.next.unwrap() < date("2028-01-12"));
}

#[test]
fn cards_can_be_gone_through_once_more() {
    let data = tempfile::tempdir().unwrap();
    let now = at("2027-01-11T18:00:00+01:00");
    let (study, ids) = with_cards(data.path(), 3, now);
    study.answer(ids[1], Grade::Again, now).unwrap();
    study.answer(ids[0], Grade::Good, now).unwrap();
    study.answer(ids[1], Grade::Good, now).unwrap();
    let again: Vec<_> = study.answered_today(now).unwrap();
    let again: Vec<_> = again.iter().map(|card| card.id).collect();
    assert_eq!(again, [ids[1], ids[0]], "in the order of the first answers");
    assert!(
        study
            .answered_today(now + Duration::days(1))
            .unwrap()
            .is_empty()
    );
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(60))]

    /// Whatever somebody answers, and whenever: every card stays in the game.
    #[test]
    fn no_card_is_ever_lost(
        steps in prop::collection::vec((0_i64..3_000_000, 1_u8..=4, -720_i32..=840), 1..60)
    ) {
        let data = tempfile::tempdir().unwrap();
        let mut now = at("2027-01-11T18:00:00+01:00");
        let (study, ids) = with_cards(data.path(), 3, now);
        for (seconds, grade, minutes) in steps {
            now += Duration::seconds(seconds);
            now = now.with_timezone(&FixedOffset::east_opt(minutes * 60).unwrap());
            if let Some(next) = study.next(now).unwrap() {
                prop_assert!(next.days.is_sorted(), "{:?}", next.days);
                let grade = Grade::from_number(grade).unwrap();
                let back = study.answer(next.card.id, grade, now).unwrap();
                let today = study.today(now).unwrap();
                prop_assert!(back >= today.day && back <= today.day + Duration::days(365));
                prop_assert_eq!(today.due > 0 || today.new > 0, study.next(now).unwrap().is_some());
            }
        }
        let much_later = now + Duration::days(400);
        prop_assert_eq!(all_of_today(&study, much_later, Grade::Good).len(), ids.len());
    }
}
