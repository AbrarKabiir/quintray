//! Binary, hexadecimal and two's complement. The answers are worked out once more by the standard
//! library, only from the words of the question.
#![allow(clippy::unwrap_used, clippy::panic, reason = "test code")]

mod common;

use std::collections::HashSet;

use chrono::{DateTime, Duration, FixedOffset};
use common::steps::check_steps;
use proptest::prelude::*;
use quintray_core::study::answer::is_right;
use quintray_core::study::cards::{Study, Typed};
use quintray_core::study::practice::{Exercise, Missed, Topic, exercise};
use quintray_core::study::schedule::Grade;

/// What comes between two pieces of a text.
fn between<'a>(text: &'a str, before: &str, after: &str) -> Option<&'a str> {
    text.strip_prefix(before)?.strip_suffix(after)
}

/// The other solver.
fn answer(question: &str) -> String {
    let number = |text: &str, base| {
        let digits: String = text.chars().filter(|c| *c != ' ').collect();
        i64::from_str_radix(&digits, base).unwrap()
    };
    if let Some(n) = between(question, "Write −", " in 8-bit two’s complement.") {
        let n = i8::try_from(-number(n, 10)).unwrap();
        format!("{n:08b}")
    } else if let Some(bits) = between(
        question,
        "Which decimal number is ",
        " in 8-bit two’s complement?",
    ) {
        assert_eq!(bits.len(), 8);
        i8::from_ne_bytes([u8::from_str_radix(bits, 2).unwrap()]).to_string()
    } else if let Some(n) = between(question, "Write ", " (binary) in hexadecimal.") {
        format!("{:X}", number(n, 2))
    } else if let Some(n) = between(question, "Write ", " (hexadecimal) in binary.") {
        format!("{:b}", number(n, 16))
    } else if let Some(n) = between(question, "Write ", " in binary.") {
        format!("{:b}", number(n, 10))
    } else if let Some(n) = between(question, "Write ", " in hexadecimal.") {
        format!("{:X}", number(n, 10))
    } else if let Some(n) = between(question, "Which decimal number is ", " (binary)?") {
        number(n, 2).to_string()
    } else if let Some(n) = between(question, "Which decimal number is ", " (hexadecimal)?") {
        number(n, 16).to_string()
    } else {
        panic!("a new kind of question: {question}")
    }
}

fn is_correct(exercise: &Exercise) {
    let again = answer(&exercise.question);
    assert!(
        is_right(exercise.typed, &exercise.answer, &again),
        "{exercise:?}, but the other way gives {again}"
    );
    assert!(!is_right(
        exercise.typed,
        &exercise.answer,
        &format!("{again}1")
    ));
    check_steps(exercise);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(10_000))]
    #[test]
    fn two_ways_give_the_same_answer(seed: u64) {
        is_correct(&exercise(Topic::Numbers, seed));
    }
}

#[test]
fn every_kind_of_question_comes() {
    let kinds: HashSet<String> = (0..500)
        .map(|seed| exercise(Topic::Numbers, seed).question)
        // The words without the numbers.
        .map(|q| {
            q.split(' ')
                .filter(|w| !w.contains(|c: char| c.is_ascii_digit()))
                .collect()
        })
        .collect();
    assert!(kinds.len() >= 8, "{kinds:?}");
    // The same number gives the same question, and another number another one.
    assert_eq!(exercise(Topic::Numbers, 7), exercise(Topic::Numbers, 7));
    let all: HashSet<_> = (0..100)
        .map(|n| exercise(Topic::Numbers, n).question)
        .collect();
    assert!(all.len() > 90, "{}", all.len());
}

#[test]
fn the_steps_are_those_of_a_person() {
    let find = |question: &str| {
        (0..200_000)
            .map(|seed| exercise(Topic::Numbers, seed))
            .find(|exercise| exercise.question == question)
            .unwrap()
    };
    let minus = find("Write −18 in 8-bit two’s complement.");
    assert_eq!(minus.answer, "11101110");
    assert_eq!(
        minus.working,
        [
            "18 in 8 bits is 00010010.",
            "Flip every digit: 11101101.",
            "Add 1: 11101110."
        ]
    );
    let hex = find("Write 202 in hexadecimal.");
    assert_eq!(
        hex.working,
        ["12 × 16 + 10 = 202", "12 is C and 10 is A. So it is CA."]
    );
    // The smallest number has no positive brother in 8 bits.
    assert_eq!(
        find("Write −128 in 8-bit two’s complement.").answer,
        "10000000"
    );
}

#[test]
fn a_mistake_becomes_a_card_and_the_same_mistake_no_second_one() {
    let data = tempfile::tempdir().unwrap();
    let mut now: DateTime<FixedOffset> = "2027-01-11T18:00:00+01:00".parse().unwrap();
    let study = Study::open(data.path(), now).unwrap();
    let missed = exercise(Topic::Numbers, 1);
    let Missed::NewCard(id) = study.missed(&missed, now).unwrap() else {
        panic!("there was none before")
    };
    let words = study.card(id).unwrap().unwrap().words;
    assert_eq!(
        (&words.front, &words.back),
        (&missed.question, &missed.answer)
    );
    assert_eq!(words.working, missed.working.join("\n"));
    assert_eq!(words.tags, ["practice", "numbers"]);
    assert_eq!(words.typed, Some(missed.typed));
    assert_eq!(study.missed(&missed, now).unwrap(), Missed::OldCard(id));
    assert_eq!(study.today(now).unwrap().new, 1);

    // It was learned and would come back in weeks. Then the same mistake again: it comes today.
    study.answer(id, Grade::Easy, now).unwrap();
    now += Duration::days(2);
    assert_eq!(study.today(now).unwrap().due, 0);
    assert_eq!(study.missed(&missed, now).unwrap(), Missed::OldCard(id));
    assert_eq!(study.today(now).unwrap().due, 1);

    // A deleted card comes back too.
    study.delete(id, now).unwrap();
    assert_eq!(study.missed(&missed, now).unwrap(), Missed::OldCard(id));
    assert_eq!(study.list("", 0, 9).unwrap().all, 1);
    assert_ne!(words.typed, Some(Typed::Text));
}
