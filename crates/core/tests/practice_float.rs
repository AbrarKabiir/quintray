//! IEEE 754 with 32 bits. The processor of this PC knows the right answers.
#![allow(clippy::unwrap_used, clippy::panic, reason = "test code")]

mod common;

use std::collections::HashSet;

use common::steps::check_steps;
use proptest::prelude::*;
use quintray_core::study::answer::is_right;
use quintray_core::study::practice::{Exercise, Topic, exercise};

fn between<'a>(text: &'a str, before: &str, after: &str) -> Option<&'a str> {
    text.strip_prefix(before)?.strip_suffix(after)
}

fn bits_of(value: f32) -> String {
    format!("{:032b}", value.to_bits())
}

fn value_of(bits: &str) -> f32 {
    let digits: String = bits.chars().filter(|c| *c != ' ').collect();
    assert_eq!(digits.len(), 32);
    f32::from_bits(u32::from_str_radix(&digits, 2).unwrap())
}

/// The other solver.
fn answer(question: &str) -> String {
    if let Some(what) = between(question, "Write ", " as a 32-bit float (IEEE 754).") {
        bits_of(match what {
            "infinity" => f32::INFINITY,
            "minus infinity" => f32::NEG_INFINITY,
            "the largest number below infinity" => f32::MAX,
            "2^−126, the smallest normal number" => f32::MIN_POSITIVE,
            number => number.replace('−', "-").parse().unwrap(),
        })
    } else if let Some(bits) = between(question, "Which number is the 32-bit float ", "?") {
        value_of(bits).to_string()
    } else if let Some(bits) = between(
        question,
        "The 32-bit float ",
        " is a power of 2. What is the exponent?",
    ) {
        let value = f64::from(value_of(bits));
        let exponent = value.log2();
        assert!(exponent.fract() == 0.0 && (2_f64).powf(exponent) == value);
        exponent.to_string()
    } else {
        panic!("a new kind of question: {question}")
    }
}

fn is_correct(exercise: &Exercise) {
    let again = answer(&exercise.question);
    assert!(
        is_right(exercise.typed, &exercise.answer, &again),
        "{exercise:?}, but the processor says {again}"
    );
    check_steps(exercise);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(20_000))]
    #[test]
    fn the_processor_agrees(seed: u64) {
        is_correct(&exercise(Topic::Float, seed));
    }
}

fn find(question: &str) -> Exercise {
    (0..2_000_000)
        .map(|seed| exercise(Topic::Float, seed))
        .find(|exercise| exercise.question == question)
        .unwrap()
}

#[test]
fn the_famous_ones_are_right() {
    let tidy = find("Write 0.15625 as a 32-bit float (IEEE 754).");
    assert_eq!(tidy.answer, "0 01111100 01000000000000000000000");
    assert_eq!(
        tidy.working,
        [
            "Without its sign, it is 0.00101 in binary.",
            "Move the point behind the first 1: 1.01 × 2^−3.",
            "The exponent is stored with 127 added: −3 + 127 = 124, in binary 01111100.",
            "Sign, exponent, and the 23 digits behind the point: 0 01111100 01000000000000000000000."
        ]
    );
    // 0.1 has no end in binary, and its last digit is rounded up.
    let tenth = find("Write 0.1 as a 32-bit float (IEEE 754).");
    assert_eq!(tenth.answer, "0 01111011 10011001100110011001101");
    assert!(is_right(tenth.typed, &tenth.answer, "3DCCCCCD"));
    assert!(
        tenth.working[0].contains("0.0001100110011001…"),
        "{tenth:?}"
    );
    assert!(tenth.working.iter().any(|step| step.contains("rounded")));
}

#[test]
fn zero_and_very_small_numbers_come_too() {
    let all: HashSet<_> = (0..3000)
        .map(|seed| exercise(Topic::Float, seed).question)
        .collect();
    for part in [
        "Write 0 as",
        "Write −0 as",
        "infinity as",
        "a power of 2",
        "Which number",
        "Write 1 as",
    ] {
        assert!(all.iter().any(|question| question.contains(part)), "{part}");
    }
    let zero = find("Write −0 as a 32-bit float (IEEE 754).");
    assert!(is_right(zero.typed, &zero.answer, "80000000"));
}
