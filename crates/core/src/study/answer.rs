//! Is what somebody typed the answer? How it is written does not matter, what it says does.

use super::cards::Typed;

/// Compares what was typed with the answer of a card or an exercise.
pub fn is_right(typed: Typed, answer: &str, said: &str) -> bool {
    let (answer, said) = (plain(answer), plain(said));
    if said.is_empty() {
        return false;
    }
    answer == said
        || match typed {
            Typed::Text => same_address(&answer, &said),
            Typed::Number => same_number(&answer, &said),
            Typed::Digits => same_digits(&answer, &said),
        }
}

/// Small letters, no spaces, and one kind of minus and of digits.
fn plain(text: &str) -> String {
    let same = |c: char| match c {
        '−' | '–' | '—' | '‐' | '‑' => '-',
        // Somebody may type with a Bangla keyboard.
        '০'..='৯' => char::from_digit(c as u32 - '০' as u32, 10).unwrap_or(c),
        _ => c,
    };
    let letters = text.chars().filter(|c| !c.is_whitespace()).map(same);
    letters.flat_map(char::to_lowercase).collect()
}

/// "192.168.10.64" is enough where the answer is "192.168.10.64/26", and the other way round.
fn same_address(answer: &str, said: &str) -> bool {
    let without = |text: &str| -> Option<String> {
        let (address, prefix) = text.split_once('/').unwrap_or((text, ""));
        let is_prefix = prefix.is_empty() || prefix.parse::<u8>().is_ok_and(|n| n <= 32);
        let is_address = address.parse::<std::net::Ipv4Addr>().is_ok();
        (is_prefix && is_address).then(|| address.to_owned())
    };
    let one_has_none = !answer.contains('/') || !said.contains('/');
    one_has_none && without(answer).is_some_and(|answer| Some(answer) == without(said))
}

fn same_number(answer: &str, said: &str) -> bool {
    let has_point = answer.contains('.');
    // In 65,534 the comma divides thousands. In 0,5 it is the point, as in most of Europe.
    let said = match said.split_once(',') {
        Some((whole, rest)) if has_point && !rest.contains([',', '.']) => format!("{whole}.{rest}"),
        _ => said.replace([',', '_'], ""),
    };
    let answer = shortest(answer);
    shortest(&said) == answer
        || ["0x", "0b", "#", "/"]
            .iter()
            .filter_map(|front| said.strip_prefix(front))
            .any(|rest| shortest(rest) == answer)
}

/// Without a plus, zeros in front, and zeros after the point.
fn shortest(number: &str) -> String {
    let (minus, digits) = match number.strip_prefix('-') {
        Some(digits) => ("-", digits),
        None => ("", number.strip_prefix('+').unwrap_or(number)),
    };
    let mut digits = digits.trim_start_matches('0');
    if digits.contains('.') {
        digits = digits.trim_end_matches('0').trim_end_matches('.');
    }
    if digits.is_empty() {
        // There is only one zero for people.
        return if number.contains('0') { "0" } else { "" }.into();
    }
    format!("{minus}{digits}")
}

fn same_digits(answer: &str, said: &str) -> bool {
    let is_binary = !answer.is_empty() && answer.chars().all(|c| matches!(c, '0' | '1'));
    let said = said.replace(['_', ','], "");
    if said == answer {
        return true;
    }
    if !is_binary {
        return false;
    }
    // "T F T" for a row of a table.
    let truth: Option<String> = said
        .chars()
        .map(|c| match c {
            't' => Some('1'),
            'f' => Some('0'),
            _ => None,
        })
        .collect();
    if truth.as_deref() == Some(answer) {
        return true;
    }
    if said.strip_prefix("0b") == Some(answer) {
        return true;
    }
    // Hexadecimal is the short way to write the same bits.
    let hex = said.strip_prefix("0x").unwrap_or(&said);
    let bits: Option<String> = hex
        .chars()
        .map(|c| c.to_digit(16).map(|digit| format!("{digit:04b}")))
        .collect();
    answer.len() >= 16 && bits.as_deref() == Some(answer)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn how_it_is_written_does_not_matter() {
        for (typed, answer, said) in [
            (Typed::Text, "A safe state", "a  SAFE state "),
            (Typed::Text, "192.168.10.64/26", "192.168.10.64"),
            (Typed::Text, "192.168.10.64/26", "192.168.10.64 / 26"),
            (Typed::Text, "10.0.0.1", "10.0.0.1/8"),
            (Typed::Number, "−18", "-18"),
            (Typed::Number, "−18", "– 18"),
            (Typed::Number, "65534", "65,534"),
            (Typed::Number, "62", "৬২"),
            (Typed::Number, "CA", "0xca"),
            (Typed::Number, "CA", "#CA"),
            (Typed::Number, "B1", "0b1"),
            (Typed::Number, "26", "/26"),
            (Typed::Number, "11001010", "0b1100_1010"),
            (Typed::Number, "11001010", "0 1100 1010"),
            (Typed::Number, "0.15625", ".15625"),
            (Typed::Number, "0.15625", "0,156250"),
            (Typed::Number, "6.5", "+6.50"),
            (Typed::Number, "0", "00"),
            (Typed::Number, "3", "3.0"),
            (Typed::Digits, "0110", "0 1 1 0"),
            (Typed::Digits, "0110", "F T T F"),
            (
                Typed::Digits,
                "00111110001000000000000000000000",
                "3E20 0000",
            ),
            (
                Typed::Digits,
                "00111110001000000000000000000000",
                "0x3e200000",
            ),
        ] {
            assert!(is_right(typed, answer, said), "{answer} and {said}");
        }
    }

    #[test]
    fn what_it_says_does() {
        for (typed, answer, said) in [
            (Typed::Text, "A safe state", ""),
            (Typed::Text, "A safe state", "a safe stat"),
            (Typed::Text, "192.168.10.64/26", "192.168.10.64/27"),
            (Typed::Text, "192.168.10.64/26", "192.168.10.6"),
            (Typed::Number, "−18", "18"),
            (Typed::Number, "0", "x"),
            (Typed::Number, "0", "-"),
            (Typed::Number, "100", "1"),
            (Typed::Number, "0.5", "0.05"),
            (Typed::Number, "6.5", "65"),
            (Typed::Digits, "00010010", "10010"),
            (Typed::Digits, "11101110", "EE"),
            (Typed::Digits, "0110", "0111"),
            (Typed::Digits, "0110", " "),
        ] {
            assert!(!is_right(typed, answer, said), "{answer} and {said}");
        }
    }
}
