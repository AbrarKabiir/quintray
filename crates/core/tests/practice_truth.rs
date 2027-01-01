//! Truth tables. The other solver has no tree. It puts the digits of a row into the text of the
//! formula and makes the text shorter until one digit is left.
#![allow(clippy::unwrap_used, clippy::panic, reason = "test code")]

mod common;

use proptest::prelude::*;
use quintray_core::study::answer::is_right;
use quintray_core::study::practice::{Exercise, Topic, exercise};

/// The rules as a table, and not as Rust's own `&&` and `||`.
const RULES: [(&str, &str); 24] = [
    ("(0)", "0"),
    ("(1)", "1"),
    ("¬0", "1"),
    ("¬1", "0"),
    ("0∧0", "0"),
    ("0∧1", "0"),
    ("1∧0", "0"),
    ("1∧1", "1"),
    ("0∨0", "0"),
    ("0∨1", "1"),
    ("1∨0", "1"),
    ("1∨1", "1"),
    ("0⊕0", "0"),
    ("0⊕1", "1"),
    ("1⊕0", "1"),
    ("1⊕1", "0"),
    ("0→0", "1"),
    ("0→1", "1"),
    ("1→0", "0"),
    ("1→1", "1"),
    ("0↔1", "0"),
    ("1↔0", "0"),
    ("0↔0", "1"),
    ("1↔1", "1"),
];

fn value(formula: &str, row: &[char]) -> char {
    let mut text: String = formula.chars().filter(|c| *c != ' ').collect();
    for (letter, digit) in ["A", "B", "C"].iter().zip(row) {
        text = text.replace(letter, &digit.to_string());
    }
    while text.len() > 1 {
        let before = text.clone();
        // A "not" and the brackets come first, so that no sign takes a digit that is not ready.
        let (first, then) = RULES.split_at(4);
        for (from, to) in first {
            text = text.replace(from, to);
        }
        if text == before {
            for (from, to) in then {
                text = text.replace(from, to);
            }
        }
        assert_ne!(text, before, "{formula} cannot be worked out");
    }
    text.chars().next().unwrap()
}

fn letters(formula: &str) -> usize {
    ["A", "B", "C"]
        .iter()
        .filter(|letter| formula.contains(**letter))
        .count()
}

fn column(formula: &str, letters: usize) -> String {
    let rows = 0..1_usize << letters;
    rows.map(|row| {
        let digits: Vec<char> = format!("{row:0letters$b}").chars().collect();
        value(formula, &digits)
    })
    .collect()
}

fn answer(question: &str) -> String {
    if let Some(rest) = question.strip_prefix("What is the column of ") {
        let formula = rest.split(" in its truth table?").next().unwrap();
        column(formula, letters(formula))
    } else if let Some(rest) = question.strip_prefix("The truth table of ") {
        let formula = rest.split(" has ").next().unwrap();
        let rows = 1 << letters(formula);
        assert!(rest.contains(&format!(" has {rows} rows.")));
        column(formula, letters(formula))
            .matches('1')
            .count()
            .to_string()
    } else if let Some(rest) = question.strip_prefix("Do ") {
        let both = rest.strip_suffix(" always have the same value?").unwrap();
        let (one, other) = both.split_once(" and ").unwrap();
        let count = letters(both);
        if column(one, count) == column(other, count) {
            "yes"
        } else {
            "no"
        }
        .into()
    } else {
        panic!("a new kind of question: {question}")
    }
}

fn is_correct(exercise: &Exercise) {
    let again = answer(&exercise.question);
    assert!(
        is_right(exercise.typed, &exercise.answer, &again),
        "{exercise:?}, not {again}"
    );
    // Every line of the table is checked, not only the last one.
    let lines: Vec<_> = exercise
        .working
        .iter()
        .filter_map(|line| line.split_once(": "))
        .collect();
    let count = lines
        .iter()
        .filter(|(part, _)| part.chars().count() == 1)
        .count();
    let mut checked = 0;
    for (part, digits) in lines {
        if digits.starts_with(['0', '1']) && digits.contains(' ') {
            assert_eq!(
                digits.replace(' ', ""),
                column(part, count),
                "{part} in {exercise:?}"
            );
            checked += 1;
        }
    }
    assert!(checked > count, "{exercise:?}");
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(5_000))]
    #[test]
    fn both_evaluators_agree(seed: u64) {
        is_correct(&exercise(Topic::Truth, seed));
    }
}

#[test]
fn every_kind_comes_and_no_answer_is_the_usual_one() {
    let all: Vec<_> = (0..4000).map(|seed| exercise(Topic::Truth, seed)).collect();
    for sign in ["¬", "∧", "∨", "⊕", "→", "↔"] {
        assert!(all.iter().any(|e| e.question.contains(sign)), "{sign}");
    }
    let of = |start: &str| {
        all.iter()
            .filter(|e| e.question.starts_with(start))
            .collect::<Vec<_>>()
    };
    let same = of("Do ");
    let yes = same.iter().filter(|e| e.answer == "yes").count();
    assert!(
        (same.len() / 4..same.len() * 3 / 4).contains(&yes),
        "{yes} of {}",
        same.len()
    );
    assert!(of("What is the column").len() > 1000 && of("The truth table").len() > 500);
}

#[test]
fn a_table_is_shown_part_by_part() {
    let one = (0..)
        .map(|seed| exercise(Topic::Truth, seed))
        .find(|e| {
            e.question
                .starts_with("What is the column of (A ∨ B) ∧ ¬C in")
        })
        .unwrap();
    assert_eq!(one.answer, "0 0 1 0 1 0 1 0");
    assert_eq!(
        one.working,
        [
            "∨ is 0 only if both sides are 0.",
            "∧ is 1 only if both sides are 1.",
            "A: 0 0 0 0 1 1 1 1",
            "B: 0 0 1 1 0 0 1 1",
            "C: 0 1 0 1 0 1 0 1",
            "A ∨ B: 0 0 1 1 1 1 1 1",
            "¬C: 1 0 1 0 1 0 1 0",
            "(A ∨ B) ∧ ¬C: 0 0 1 0 1 0 1 0",
        ]
    );
}
