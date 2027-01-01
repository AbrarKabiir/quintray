//! Looks over the steps of an exercise. A right answer with a wrong way to it teaches nothing.

use quintray_core::study::practice::Exercise;

/// Works out "3 × 16 + 10", without brackets, times before plus. `None` when it is no calculation.
fn work_out(text: &str) -> Option<i128> {
    let mut sum = 0;
    let mut product = 1;
    let mut last_sign = "+";
    let mut minus = false;
    let mut is_sign = false;
    for word in text.split_whitespace() {
        if is_sign {
            match word {
                "+" | "−" => {
                    sum += if minus { -product } else { product };
                    product = 1;
                    minus = word == "−";
                }
                "×" => {}
                _ => return None,
            }
            last_sign = word;
        } else {
            let number = match word.strip_prefix('−') {
                Some(digits) => -digits.parse::<i128>().ok()?,
                None => word.parse().ok()?,
            };
            product = if last_sign == "×" {
                product * number
            } else {
                number
            };
        }
        is_sign = !is_sign;
    }
    is_sign.then(|| if minus { sum - product } else { sum + product })
}

/// Every "a = b" with only numbers in it has to be true, and the last step has to give the answer.
pub fn check_steps(exercise: &Exercise) {
    for step in &exercise.working {
        for part in step.split(": ").flat_map(|part| part.split(". ")) {
            let part = part.trim_end_matches('.');
            let sides: Vec<_> = part.split(" = ").map(work_out).collect();
            if sides.len() > 1 && sides.iter().all(Option::is_some) {
                assert!(sides.windows(2).all(|two| two[0] == two[1]), "{exercise:?}");
            }
        }
    }
    let plain = |text: &str| -> String { text.chars().filter(|c| *c != ' ').collect() };
    let last = exercise.working.last().unwrap();
    // Bits and hexadecimal digits stand side by side there, so the answer is not in one piece.
    if !last.contains(" is ") || last.contains("So it is") {
        assert!(
            plain(last).contains(&plain(&exercise.answer)),
            "{exercise:?}"
        );
    }
    assert!(!exercise.form.is_empty() && exercise.question.ends_with(['.', '?']));
}

#[test]
fn the_check_itself_is_right() {
    assert_eq!(work_out("3 × 16 + 10"), Some(58));
    assert_eq!(work_out("10 + 3 × 16 − 2 × 2"), Some(54));
    assert_eq!(work_out("−3 + 127"), Some(124));
    assert_eq!(work_out("3 +"), None);
    assert_eq!(work_out("three"), None);
}
