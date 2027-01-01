//! Binary, hexadecimal and two's complement.

use super::{Dice, Exercise, Topic};
use crate::study::cards::Typed;

const BINARY: &str = "Only the digits 0 and 1.";
const HEX: &str = "The digits 0 to 9 and A to F.";
const DECIMAL: &str = "A number as you write it every day.";

pub(super) fn exercise(dice: &mut Dice) -> Exercise {
    let kind = dice.from(0, 7);
    let n = dice.from(17, 255);
    let (question, form, answer, typed, working) = match kind {
        0 => (
            format!("Write {n} in binary."),
            BINARY.to_owned(),
            binary(n),
            Typed::Number,
            vec![
                format!("{n} = {}", sum(n)),
                format!("These places get a 1, and all others a 0: {}.", binary(n)),
            ],
        ),
        1 => (
            format!("Which decimal number is {} (binary)?", binary(n)),
            DECIMAL.to_owned(),
            n.to_string(),
            Typed::Number,
            vec![
                "From the right, the places are worth 1, 2, 4, 8 and so on.".to_owned(),
                format!("Add those with a 1: {} = {n}", sum(n)),
            ],
        ),
        2 => {
            let (high, low) = (n / 16, n % 16);
            (
                format!("Write {n} in hexadecimal."),
                HEX.to_owned(),
                hex(n),
                Typed::Number,
                vec![
                    format!("{high} × 16 + {low} = {n}"),
                    format!("{} So it is {}.", names(&[high, low]), hex(n)),
                ],
            )
        }
        3 => {
            let (high, low) = (n / 16, n % 16);
            (
                format!("Which decimal number is {} (hexadecimal)?", hex(n)),
                DECIMAL.to_owned(),
                n.to_string(),
                Typed::Number,
                vec![names(&[high, low]), format!("{high} × 16 + {low} = {n}")],
            )
        }
        4 | 5 => {
            // Four digits of the one are always one digit of the other.
            let n = dice.from(0x1000, 0xffff);
            let digits: Vec<u32> = (0..4).rev().map(|place| n >> (4 * place) & 15).collect();
            let pairs: Vec<_> = digits
                .iter()
                .map(|digit| format!("{} is {}", bits(*digit, 4), hex(*digit)))
                .collect();
            let pairs = format!("{}.", pairs.join(", "));
            if kind == 4 {
                (
                    format!("Write {} (binary) in hexadecimal.", spaced(&bits(n, 16))),
                    HEX.to_owned(),
                    hex(n),
                    Typed::Number,
                    vec![
                        "Four binary digits are one hexadecimal digit.".into(),
                        pairs,
                    ],
                )
            } else {
                (
                    format!("Write {} (hexadecimal) in binary.", hex(n)),
                    BINARY.to_owned(),
                    spaced(&bits(n, 16)),
                    Typed::Number,
                    vec!["One hexadecimal digit is four binary digits.".into(), pairs],
                )
            }
        }
        6 => {
            let n = dice.from(1, 128);
            let last = bits(256 - n, 8);
            (
                format!("Write −{n} in 8-bit two’s complement."),
                "8 digits, each 0 or 1.".to_owned(),
                last.clone(),
                Typed::Digits,
                vec![
                    format!("{n} in 8 bits is {}.", bits(n, 8)),
                    format!("Flip every digit: {}.", bits(255 - n, 8)),
                    format!("Add 1: {last}."),
                ],
            )
        }
        _ => {
            let n = dice.from(0, 255);
            let question = format!(
                "Which decimal number is {} in 8-bit two’s complement?",
                bits(n, 8)
            );
            let form = "With a minus in front, if it needs one.".to_owned();
            if n < 128 {
                let working = vec![
                    "The first digit is 0, so the number is not negative.".to_owned(),
                    format!("Read it as always: {} = {n}", sum(n)),
                ];
                (question, form, n.to_string(), Typed::Number, working)
            } else {
                let size = 256 - n;
                let working = vec![
                    "The first digit is 1, so the number is negative.".to_owned(),
                    format!("Flip every digit: {}.", bits(255 - n, 8)),
                    format!("Add 1: {}, and that is {size}.", bits(size, 8)),
                    format!("With the minus: −{size}."),
                ];
                (question, form, format!("−{size}"), Typed::Number, working)
            }
        }
    };
    Exercise {
        topic: Topic::Numbers,
        question,
        form,
        answer,
        typed,
        working,
    }
}

/// By dividing, as on paper.
fn digits(mut n: u32, base: u32) -> String {
    let mut digits = Vec::new();
    loop {
        digits.extend(char::from_digit(n % base, base));
        n /= base;
        if n == 0 {
            break;
        }
    }
    digits.iter().rev().collect::<String>().to_uppercase()
}

fn binary(n: u32) -> String {
    digits(n, 2)
}

fn hex(n: u32) -> String {
    digits(n, 16)
}

/// With zeros in front.
pub(super) fn bits(n: u32, width: usize) -> String {
    format!("{:0>width$}", binary(n))
}

/// Groups of four are easier to read.
fn spaced(bits: &str) -> String {
    let mut text = String::new();
    for (i, digit) in bits.chars().enumerate() {
        if i > 0 && i % 4 == 0 {
            text.push(' ');
        }
        text.push(digit);
    }
    text
}

/// 202 becomes "128 + 64 + 8 + 2".
fn sum(n: u32) -> String {
    let places = (0..32).rev().map(|place| 1_u32 << place);
    let parts: Vec<_> = places
        .filter(|place| n & place != 0)
        .map(|place| place.to_string())
        .collect();
    if parts.is_empty() {
        "0".into()
    } else {
        parts.join(" + ")
    }
}

/// "12 is C and 10 is A." Digits that look the same in both are not worth a word.
fn names(digits: &[u32]) -> String {
    let letters: Vec<_> = digits
        .iter()
        .filter(|digit| **digit > 9)
        .map(|digit| format!("{digit} is {}", hex(*digit)))
        .collect();
    if letters.is_empty() {
        "Digits up to 9 look the same in both.".into()
    } else {
        format!("{}.", letters.join(" and "))
    }
}
