//! Numbers with a point, as a processor keeps them: IEEE 754 with 32 bits.

use super::numbers::bits;
use super::{Dice, Exercise, Topic};
use crate::study::cards::Typed;

/// So many bits stand behind the point.
const FRACTION: u32 = 23;
const BIAS: i32 = 127;

pub(super) fn exercise(dice: &mut Dice) -> Exercise {
    match dice.from(0, 9) {
        0..=3 => to_bits(&tidy(dice)),
        4 => to_bits(&short(dice)),
        5..=7 => from_bits(dice),
        8 => tiny(dice),
        _ => special(dice),
    }
}

/// A number whose bits come to an end, such as 6.25: some whole ones and some of 1/64.
fn tidy(dice: &mut Dice) -> Decimal {
    let whole = dice.from(0, 60);
    let parts = dice.from(1, 63);
    Decimal {
        minus: dice.from(0, 2) == 0,
        whole,
        // 1/64 is 0.015625.
        millionths: parts * 15_625,
    }
}

/// A number with one or two digits behind the point. Most of them have to be rounded.
fn short(dice: &mut Dice) -> Decimal {
    Decimal {
        minus: false,
        whole: dice.from(0, 9),
        millionths: dice.from(1, 99) * 10_000,
    }
}

struct Decimal {
    minus: bool,
    whole: u32,
    millionths: u32,
}

impl Decimal {
    fn text(&self) -> String {
        let behind = format!("{:06}", self.millionths);
        let behind = behind.trim_end_matches('0');
        let minus = if self.minus { "−" } else { "" };
        if behind.is_empty() {
            format!("{minus}{}", self.whole)
        } else {
            format!("{minus}{}.{behind}", self.whole)
        }
    }

    fn sign(&self) -> &'static str {
        if self.minus { "1" } else { "0" }
    }
}

/// By hand: the whole part, then doubling what is behind the point.
fn to_bits(number: &Decimal) -> Exercise {
    let before = if number.whole == 0 {
        String::new()
    } else {
        bits(number.whole, 1)
    };
    let mut behind = String::new();
    let mut rest = u64::from(number.millionths);
    // Until 24 digits follow after the first 1, and one more would say whether something is left.
    let enough = FRACTION as usize + 2;
    while rest > 0 && format!("{before}{behind}").trim_start_matches('0').len() < enough {
        rest *= 2;
        behind.push(if rest >= 1_000_000 { '1' } else { '0' });
        rest %= 1_000_000;
    }
    let all = format!("{before}{behind}");
    let first = all.find('1').unwrap_or(0);
    let digits = &all[first + 1..];
    let mut exponent = before.len() as i32 - 1 - first as i32;
    let fits = FRACTION as usize;
    let fraction = if digits.len() <= fits {
        format!("{digits:0<fits$}")
    } else {
        // More than half of the last place goes up. Exactly half goes to the even neighbour.
        let kept = u32::from_str_radix(&digits[..fits], 2).unwrap_or(0);
        let left = &digits[fits..];
        let is_more = left.starts_with('1') && (left[1..].contains('1') || rest > 0);
        let is_half = left.starts_with('1') && !is_more;
        let up = is_more || (is_half && kept % 2 == 1);
        let kept = kept + u32::from(up);
        if kept >> FRACTION == 1 {
            // 1.111… has become 10.000….
            exponent += 1;
        }
        bits(kept & ((1 << FRACTION) - 1), fits)
    };
    let stored = bits(u32::try_from(exponent + BIAS).unwrap_or(0), 8);
    let is_exact = rest == 0 && digits.len() <= fits;
    let shown = if is_exact {
        format!(
            "{}.{}",
            if before.is_empty() { "0" } else { &before },
            behind
        )
    } else {
        // Enough to see that it goes on.
        let some: String = behind.chars().take(16).collect();
        format!("{}.{some}…", if before.is_empty() { "0" } else { &before })
    };
    let after: String = if is_exact {
        digits.trim_end_matches('0').to_owned()
    } else {
        format!("{}…", &digits[..12])
    };
    let after = if after.is_empty() { "0".into() } else { after };
    let mut working = vec![
        format!("Without its sign, it is {shown} in binary."),
        format!(
            "Move the point behind the first 1: 1.{after} × 2^{}.",
            signed(exponent)
        ),
        format!(
            "The exponent is stored with 127 added: {} + 127 = {}, in binary {stored}.",
            signed(exponent),
            exponent + BIAS
        ),
    ];
    if !is_exact {
        working.push(format!(
            "The digits never end, so they are rounded to 23: {fraction}."
        ));
    }
    let answer = format!("{} {stored} {fraction}", number.sign());
    working.push(format!(
        "Sign, exponent, and the 23 digits behind the point: {answer}."
    ));
    Exercise {
        topic: Topic::Float,
        question: format!("Write {} as a 32-bit float (IEEE 754).", number.text()),
        form: "32 digits, each 0 or 1, or the same as 8 hexadecimal digits.".into(),
        answer,
        typed: Typed::Digits,
        working,
    }
}

/// The way back, with so few digits that nobody needs a calculator.
fn from_bits(dice: &mut Dice) -> Exercise {
    let minus = dice.from(0, 1) == 1;
    let exponent = dice.from(0, 9) as i32 - 3;
    let eighths = dice.from(0, 7);
    let stored = bits(u32::try_from(exponent + BIAS).unwrap_or(0), 8);
    let fraction = format!("{:0<23}", bits(eighths, 3));
    let question = float(minus, &stored, &fraction);
    // Everything in 64ths, so there are only whole numbers: 1/8 of 2^−3 is the smallest part.
    let parts = u64::from(8 + eighths) << (exponent + 3);
    let sign = if minus { "−" } else { "" };
    let value = format!("{sign}{}", decimal(parts * 15_625));
    let first = if minus {
        "The first digit is 1, so the number is negative."
    } else {
        "The first digit is 0, so the number is positive."
    };
    Exercise {
        topic: Topic::Float,
        question: format!("Which number is the 32-bit float {question}?"),
        form: "A number as you write it every day, such as −0.75.".into(),
        answer: value.clone(),
        typed: Typed::Number,
        working: vec![
            first.into(),
            format!(
                "The exponent {stored} is {}. {} − 127 = {}",
                exponent + BIAS,
                exponent + BIAS,
                signed(exponent)
            ),
            format!(
                "With the 1 that is not stored, the digits are 1.{} in binary, which is {}.",
                bits(eighths, 3),
                decimal(u64::from(8 + eighths) * 125_000)
            ),
            format!(
                "{} × 2^{} is {}, so the answer is {value}.",
                decimal(u64::from(8 + eighths) * 125_000),
                signed(exponent),
                decimal(parts * 15_625)
            ),
        ],
    }
}

/// Below the smallest normal number, the 1 in front is missing.
fn tiny(dice: &mut Dice) -> Exercise {
    let place = dice.from(1, FRACTION);
    let fraction = bits(1 << (FRACTION - place), FRACTION as usize);
    let answer = signed(-126 - place as i32);
    Exercise {
        topic: Topic::Float,
        question: format!(
            "The 32-bit float {} is a power of 2. What is the exponent?",
            float(false, "00000000", &fraction)
        ),
        form: "The number behind 2^, with its minus.".into(),
        answer: answer.clone(),
        typed: Typed::Number,
        working: vec![
            "The stored exponent is 0. Then there is no 1 in front, and the power is 2^−126."
                .into(),
            format!(
                "The only 1 stands at place {place} behind the point, so it is worth 2^−{place}."
            ),
            format!("−126 − {place} = {answer}"),
        ],
    }
}

/// Zero, infinity, and the ends of the range.
fn special(dice: &mut Dice) -> Exercise {
    let nothing = "0".repeat(23);
    let all = "1".repeat(23);
    let (what, minus, stored, fraction, why) = match dice.from(0, 6) {
        0 => (
            "0",
            false,
            "00000000",
            &nothing,
            "Zero is the number with only zeros.",
        ),
        1 => (
            "−0",
            true,
            "00000000",
            &nothing,
            "A processor knows a zero with a minus. Only its first digit is another one.",
        ),
        2 => (
            "infinity",
            false,
            "11111111",
            &nothing,
            "The largest exponent is kept for infinity, with only zeros behind it.",
        ),
        3 => (
            "minus infinity",
            true,
            "11111111",
            &nothing,
            "The largest exponent is kept for infinity, with only zeros behind it.",
        ),
        4 => (
            "the largest number below infinity",
            false,
            "11111110",
            &all,
            "The exponent 11111111 means infinity, so the largest one for a number is one less, and all other digits are 1.",
        ),
        5 => (
            "2^−126, the smallest normal number",
            false,
            "00000001",
            &nothing,
            "The exponent 0 is kept for zero and for smaller numbers, so the smallest one is 1.",
        ),
        _ => (
            "1",
            false,
            "01111111",
            &nothing,
            "1 is 1.0 × 2^0, and the exponent 0 is stored as 127.",
        ),
    };
    let answer = float(minus, stored, fraction);
    Exercise {
        topic: Topic::Float,
        question: format!("Write {what} as a 32-bit float (IEEE 754)."),
        form: "32 digits, each 0 or 1, or the same as 8 hexadecimal digits.".into(),
        answer: answer.clone(),
        typed: Typed::Digits,
        working: vec![
            why.into(),
            format!("Sign, exponent, and the 23 digits behind the point: {answer}."),
        ],
    }
}

fn float(minus: bool, stored: &str, fraction: &str) -> String {
    format!("{} {stored} {fraction}", u8::from(minus))
}

fn signed(number: i32) -> String {
    let minus = if number < 0 { "−" } else { "" };
    format!("{minus}{}", number.unsigned_abs())
}

/// Millionths as people write them: 1_250_000 is 1.25.
fn decimal(millionths: u64) -> String {
    let behind = format!("{:06}", millionths % 1_000_000);
    let behind = behind.trim_end_matches('0');
    let point = if behind.is_empty() { "" } else { "." };
    format!("{}{point}{behind}", millionths / 1_000_000)
}
