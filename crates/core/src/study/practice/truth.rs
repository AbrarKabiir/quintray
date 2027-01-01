//! Truth tables. A formula is a tree, and each of its parts gets a column.

use super::{Dice, Exercise, Topic};
use crate::study::cards::Typed;

#[derive(Clone, PartialEq)]
enum Formula {
    Letter(usize),
    Not(Box<Formula>),
    Two(Box<Formula>, Sign, Box<Formula>),
}

#[derive(Clone, Copy, PartialEq)]
enum Sign {
    And,
    Or,
    Xor,
    Then,
    Same,
}

impl Sign {
    fn text(self) -> &'static str {
        match self {
            Sign::And => "∧",
            Sign::Or => "∨",
            Sign::Xor => "⊕",
            Sign::Then => "→",
            Sign::Same => "↔",
        }
    }

    /// When the result is 1, for somebody who has forgotten it.
    fn rule(self) -> &'static str {
        match self {
            Sign::And => "∧ is 1 only if both sides are 1.",
            Sign::Or => "∨ is 0 only if both sides are 0.",
            Sign::Xor => "⊕ is 1 if the two sides are different.",
            Sign::Then => "→ is 0 only if the left side is 1 and the right side is 0.",
            Sign::Same => "↔ is 1 if the two sides are the same.",
        }
    }

    fn of(self, left: bool, right: bool) -> bool {
        match self {
            Sign::And => left && right,
            Sign::Or => left || right,
            Sign::Xor => left != right,
            Sign::Then => !left || right,
            Sign::Same => left == right,
        }
    }
}

fn not(formula: Formula) -> Formula {
    Formula::Not(Box::new(formula))
}

fn two(left: Formula, sign: Sign, right: Formula) -> Formula {
    Formula::Two(Box::new(left), sign, Box::new(right))
}

impl Formula {
    fn text(&self) -> String {
        match self {
            Formula::Letter(i) => letter(*i).into(),
            Formula::Not(of) => format!("¬{}", of.inside()),
            Formula::Two(left, sign, right) => {
                format!("{} {} {}", left.inside(), sign.text(), right.inside())
            }
        }
    }

    /// With brackets, where it is a part of something larger.
    fn inside(&self) -> String {
        match self {
            Formula::Two(..) => format!("({})", self.text()),
            _ => self.text(),
        }
    }

    fn is_true(&self, letters: &[bool]) -> bool {
        match self {
            Formula::Letter(i) => letters.get(*i).copied().unwrap_or(false),
            Formula::Not(of) => !of.is_true(letters),
            Formula::Two(left, sign, right) => {
                sign.of(left.is_true(letters), right.is_true(letters))
            }
        }
    }

    /// The parts of it, the smallest first and itself last. Letters need no column.
    fn parts(&self, parts: &mut Vec<Formula>) {
        match self {
            Formula::Letter(_) => return,
            Formula::Not(of) => of.parts(parts),
            Formula::Two(left, _, right) => {
                left.parts(parts);
                right.parts(parts);
            }
        }
        if !parts.contains(self) {
            parts.push(self.clone());
        }
    }

    fn signs(&self, signs: &mut Vec<Sign>) {
        match self {
            Formula::Letter(_) => {}
            Formula::Not(of) => of.signs(signs),
            Formula::Two(left, sign, right) => {
                left.signs(signs);
                right.signs(signs);
                if !signs.contains(sign) {
                    signs.push(*sign);
                }
            }
        }
    }
}

fn letter(i: usize) -> &'static str {
    ["A", "B", "C"].get(i).copied().unwrap_or("A")
}

/// The values of a formula, from all letters 0 to all letters 1.
fn column(formula: &Formula, count: usize) -> String {
    let rows = 0..1_usize << count;
    let is_true = |row: usize| {
        let letters: Vec<bool> = (0..count)
            .map(|i| row >> (count - 1 - i) & 1 == 1)
            .collect();
        formula.is_true(&letters)
    };
    rows.map(|row| if is_true(row) { '1' } else { '0' })
        .collect()
}

fn spaced(column: &str) -> String {
    let digits: Vec<String> = column.chars().map(String::from).collect();
    digits.join(" ")
}

/// The rules of its signs, the letters, and one line for each part.
fn table(formula: &Formula, count: usize) -> Vec<String> {
    let mut signs = Vec::new();
    formula.signs(&mut signs);
    let mut lines: Vec<String> = signs.iter().map(|sign| sign.rule().into()).collect();
    for i in 0..count {
        lines.push(format!(
            "{}: {}",
            letter(i),
            spaced(&column(&Formula::Letter(i), count))
        ));
    }
    let mut parts = Vec::new();
    formula.parts(&mut parts);
    for part in parts {
        lines.push(format!(
            "{}: {}",
            part.text(),
            spaced(&column(&part, count))
        ));
    }
    lines
}

fn any_sign(dice: &mut Dice) -> Sign {
    match dice.from(0, 8) {
        0..=2 => Sign::And,
        3..=5 => Sign::Or,
        6 => Sign::Xor,
        7 => Sign::Then,
        _ => Sign::Same,
    }
}

/// Sometimes with a "not" in front.
fn maybe_not(dice: &mut Dice, formula: Formula) -> Formula {
    if dice.from(0, 2) == 0 {
        not(formula)
    } else {
        formula
    }
}

/// Every letter stands in it once.
fn any(dice: &mut Dice, count: usize) -> Formula {
    let mut formula = maybe_not(dice, Formula::Letter(0));
    for i in 1..count {
        let next = maybe_not(dice, Formula::Letter(i));
        let sign = any_sign(dice);
        formula = if dice.from(0, 1) == 0 {
            two(formula, sign, next)
        } else {
            two(next, sign, formula)
        };
        if i + 1 < count {
            formula = maybe_not(dice, formula);
        }
    }
    formula
}

/// Two formulas that look related. Often they are the same, and often it is a well-known mistake.
fn pair(dice: &mut Dice) -> (Formula, Formula) {
    let a = maybe_not(dice, Formula::Letter(0));
    let b = maybe_not(dice, Formula::Letter(1));
    let c = Formula::Letter(2);
    let (sign, other) = if dice.from(0, 1) == 0 {
        (Sign::And, Sign::Or)
    } else {
        (Sign::Or, Sign::And)
    };
    let is_right = dice.from(0, 1) == 0;
    match dice.from(0, 3) {
        // De Morgan
        0 => (
            not(two(a.clone(), sign, b.clone())),
            two(not(a), if is_right { other } else { sign }, not(b)),
        ),
        // Turning an implication around needs a "not" on both sides.
        1 => (
            two(a.clone(), Sign::Then, b.clone()),
            if is_right {
                two(not(b), Sign::Then, not(a))
            } else {
                two(not(a), Sign::Then, not(b))
            },
        ),
        // An implication without its arrow
        2 => (
            two(a.clone(), Sign::Then, b.clone()),
            two(if is_right { not(a) } else { a }, Sign::Or, b),
        ),
        // Multiplying out
        _ => (
            two(a.clone(), sign, two(b.clone(), other, c.clone())),
            if is_right {
                two(two(a.clone(), sign, b), other, two(a, sign, c))
            } else {
                two(two(a, sign, b), other, c)
            },
        ),
    }
}

/// How many letters a formula has.
fn letters(formula: &Formula) -> usize {
    match formula {
        Formula::Letter(i) => i + 1,
        Formula::Not(of) => letters(of),
        Formula::Two(left, _, right) => letters(left).max(letters(right)),
    }
}

pub(super) fn exercise(dice: &mut Dice) -> Exercise {
    let count = dice.from(2, 3) as usize;
    let (question, form, answer, typed, working) = match dice.from(0, 7) {
        0..=3 => {
            let formula = any(dice, count);
            let answer = spaced(&column(&formula, count));
            let last = "1 ".repeat(count);
            (
                format!(
                    "What is the column of {} in its truth table? The rows go from {} to {}.",
                    formula.text(),
                    "0 ".repeat(count).trim_end(),
                    last.trim_end()
                ),
                format!("{} digits from top to bottom, each 0 or 1.", 1 << count),
                answer,
                Typed::Digits,
                table(&formula, count),
            )
        }
        4 | 5 => {
            let formula = any(dice, count);
            let ones = column(&formula, count).matches('1').count();
            let mut working = table(&formula, count);
            working.push(format!("Count the ones in the last line: {ones}."));
            (
                format!(
                    "The truth table of {} has {} rows. In how many of them is it true?",
                    formula.text(),
                    1 << count
                ),
                "A number.".into(),
                ones.to_string(),
                Typed::Number,
                working,
            )
        }
        _ => {
            let (one, other) = pair(dice);
            let count = letters(&one).max(letters(&other));
            let mut working = table(&one, count);
            for line in table(&other, count) {
                if !working.contains(&line) {
                    working.push(line);
                }
            }
            let is_same = column(&one, count) == column(&other, count);
            let answer = if is_same { "yes" } else { "no" };
            working.push(if is_same {
                "The two columns are the same in every row, so the answer is yes.".into()
            } else {
                "The two columns are not the same in every row, so the answer is no.".into()
            });
            (
                format!(
                    "Do {} and {} always have the same value?",
                    one.text(),
                    other.text()
                ),
                "Yes or no.".into(),
                answer.into(),
                Typed::Text,
                working,
            )
        }
    };
    Exercise {
        topic: Topic::Truth,
        question,
        form,
        answer,
        typed,
        working,
    }
}
