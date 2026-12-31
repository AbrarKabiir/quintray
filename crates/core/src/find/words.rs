//! Cuts text into words, and makes words that look alike the same (ADR 23).
//!
//! The index, the question and the marks in the results all use this one way, so what is found can
//! always be marked. SQLite's own way cuts Bangla words apart at their vowel signs.

use std::ops::Range;

/// A longer "word" is a key, a hash or a picture written as text. Its beginning is enough.
const LONGEST: usize = 64;

/// One word in a text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Word {
    /// Where it stands, in bytes.
    pub at: Range<usize>,
    /// As it is compared: small letters, no accents.
    pub folded: String,
}

/// All words of a text, in their order.
pub fn words(text: &str) -> impl Iterator<Item = Word> {
    let mut letters = text.char_indices().peekable();
    std::iter::from_fn(move || {
        loop {
            let (start, first) = letters.find(|&(_, c)| starts_word(c))?;
            let mut end = start + first.len_utf8();
            // Without spaces between words, every sign is one.
            if !is_alone(first) {
                while let Some(&(at, c)) = letters.peek() {
                    if is_alone(c) || !(starts_word(c) || goes_on(c)) {
                        break;
                    }
                    end = at + c.len_utf8();
                    letters.next();
                }
            }
            let folded = fold(&text[start..end]);
            if !folded.is_empty() {
                let at = start..end;
                return Some(Word { at, folded });
            }
        }
    })
}

fn starts_word(c: char) -> bool {
    c.is_alphanumeric()
}

/// Signs that are inside of words, but are no letters: accents that stand alone, the dot and the
/// stroke below Bangla letters, and signs that nobody sees.
fn goes_on(c: char) -> bool {
    matches!(c,
        '\u{0300}'..='\u{036F}'
        | '\u{093C}' | '\u{094D}'
        | '\u{09BC}' | '\u{09CD}'
        | '\u{00AD}' | '\u{200B}'..='\u{200D}' | '\u{2060}')
}

/// Chinese, Japanese and Korean signs.
fn is_alone(c: char) -> bool {
    matches!(c, '\u{3040}'..='\u{30FF}' | '\u{3400}'..='\u{9FFF}' | '\u{AC00}'..='\u{D7AF}')
}

/// The form in which two words are compared.
pub fn fold(word: &str) -> String {
    let mut folded = String::with_capacity(word.len());
    for c in word.chars().take(LONGEST).flat_map(char::to_lowercase) {
        match c {
            '\u{0300}'..='\u{036F}' | '\u{00AD}' | '\u{200B}'..='\u{200D}' | '\u{2060}' => {}
            // Some fonts join these letters into one sign.
            '\u{FB00}' => folded.push_str("ff"),
            '\u{FB01}' => folded.push_str("fi"),
            '\u{FB02}' => folded.push_str("fl"),
            '\u{FB03}' => folded.push_str("ffi"),
            '\u{FB04}' => folded.push_str("ffl"),
            '\u{FB05}' | '\u{FB06}' => folded.push_str("st"),
            'ß' => folded.push_str("ss"),
            'æ' => folded.push_str("ae"),
            'œ' => folded.push_str("oe"),
            // Bangla letters with a dot, which can also be written as two signs.
            '\u{09DC}' => folded.push_str("\u{09A1}\u{09BC}"),
            '\u{09DD}' => folded.push_str("\u{09A2}\u{09BC}"),
            '\u{09DF}' => folded.push_str("\u{09AF}\u{09BC}"),
            // Two vowel signs that can be written as their two halves.
            '\u{09CB}' => folded.push_str("\u{09C7}\u{09BE}"),
            '\u{09CC}' => folded.push_str("\u{09C7}\u{09D7}"),
            '০'..='৯' => folded.push(digit(c, '০')),
            '०'..='९' => folded.push(digit(c, '०')),
            _ => folded.push(plain(c)),
        }
    }
    // Some signs have become two.
    if let Some((end, _)) = folded.char_indices().nth(LONGEST) {
        folded.truncate(end);
    }
    folded
}

fn digit(c: char, zero: char) -> char {
    u32::from(c)
        .checked_sub(u32::from(zero))
        .and_then(|n| char::from_digit(n, 10))
        .unwrap_or(c)
}

/// Letters of European languages without their accents.
fn plain(c: char) -> char {
    match c {
        'à'..='å' | 'ā' | 'ă' | 'ą' | 'ǎ' => 'a',
        'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' => 'c',
        'ď' | 'đ' | 'ð' => 'd',
        'è'..='ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' => 'e',
        'ĝ' | 'ğ' | 'ġ' | 'ģ' => 'g',
        'ĥ' | 'ħ' => 'h',
        'ì'..='ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' | 'ı' => 'i',
        'ĵ' => 'j',
        'ķ' => 'k',
        'ĺ' | 'ļ' | 'ľ' | 'ŀ' | 'ł' => 'l',
        'ñ' | 'ń' | 'ņ' | 'ň' => 'n',
        'ò'..='ö' | 'ø' | 'ō' | 'ŏ' | 'ő' => 'o',
        'ŕ' | 'ŗ' | 'ř' => 'r',
        'ś' | 'ŝ' | 'ş' | 'š' | 'ș' | 'ſ' => 's',
        'ţ' | 'ť' | 'ŧ' | 'ț' => 't',
        'ù'..='ü' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' => 'u',
        'ŵ' => 'w',
        'ý' | 'ÿ' | 'ŷ' => 'y',
        'ź' | 'ż' | 'ž' => 'z',
        _ => c,
    }
}

/// Whether the Bangla in a text is not what a person sees. Word writes the wrong letters into its
/// PDFs, so that "মেমোরি" becomes "দিলিামি". Nothing can be found in that, but the page can be read
/// like a photo. In such a text, signs follow each other that never do so in a word.
pub fn is_garbled(text: &str) -> bool {
    let is_vowel_sign = |c| matches!(c, '\u{09BE}'..='\u{09CC}' | '\u{09D7}');
    let is_bangla = |c| matches!(c, '\u{0980}'..='\u{09FF}');
    let mut all = 0;
    let mut wrong = 0;
    for word in text
        .split(|c| !is_bangla(c))
        .filter(|word| !word.is_empty())
    {
        all += 1;
        let letters: Vec<char> = word.chars().collect();
        let starts_wrong = is_vowel_sign(letters[0]);
        let is_wrong = |pair: &[char]| {
            let (first, second) = (pair[0], pair[1]);
            // One vowel sign may be written as its two halves.
            let is_whole = first == '\u{09C7}' && matches!(second, '\u{09BE}' | '\u{09D7}');
            is_vowel_sign(second) && (is_vowel_sign(first) || first == '\u{09CD}') && !is_whole
        };
        wrong += usize::from(starts_wrong || letters.windows(2).any(is_wrong));
    }
    wrong >= 3 && wrong * 10 >= all
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn folded(text: &str) -> Vec<String> {
        words(text).map(|word| word.folded).collect()
    }

    #[test]
    fn words_end_where_people_think_they_end() {
        for (text, wanted) in [
            ("Don't stop, now!", &["don", "t", "stop", "now"][..]),
            ("next_fit(size_t)", &["next", "fit", "size", "t"]),
            ("192.168.0.1/24", &["192", "168", "0", "1", "24"]),
            (
                "কীভাবে মেমোরি।",
                &["কীভাবে", "মেমোরি"].map(fold).each_ref().map(|w| w.as_str()),
            ),
            ("র\u{200D}্যাব", &["র্যাব"]),
            ("e\u{301}te\u{301}", &["ete"]),
            ("漢字 test", &["漢", "字", "test"]),
            ("\u{301}\u{200D}", &[]),
            ("", &[]),
        ] {
            assert_eq!(folded(text), wanted, "{text}");
        }
    }

    #[test]
    fn bangla_with_the_wrong_letters_is_noticed() {
        // What Word 2024 wrote into a PDF for the sentence below.
        let from_word = "আমি প্রমিমিন সকালে বই পম়ি। বাাংোলিশ একটি সুন্দি দিশ। দিলিামি বযবস্থাপনা ও \
                         প্রলসস মশমিউমোং, ১২টি অধ্যায়। ক্রিটিকযাে দসকশন সিসযা সিাধ্ান কিলি দসিাল াি";
        let right = "আমি প্রতিদিন সকালে বই পড়ি। বাংলাদেশ একটি সুন্দর দেশ। মেমোরি ব্যবস্থাপনা ও \
                     প্রসেস শিডিউলিং, ১২টি অধ্যায়। ক্রিটিক্যাল সেকশন সমস্যা সমাধান করতে সেমাফোর";
        assert!(is_garbled(from_word));
        assert!(!is_garbled(right));
        let halves = right.replace('\u{09CB}', "\u{09C7}\u{09BE}");
        assert!(!is_garbled(&halves.repeat(5)));
        assert!(!is_garbled("Only English, and one stray sign \u{09BE}"));
        assert!(!is_garbled(""));
    }

    proptest! {
        #[test]
        fn every_word_can_be_cut_out_again(text in any::<String>()) {
            let mut end = 0;
            for word in words(&text) {
                prop_assert!(word.at.start >= end);
                end = word.at.end;
                prop_assert_eq!(fold(&text[word.at.clone()]), word.folded.clone());
                // SQLite must not cut it once more.
                prop_assert!(word.folded.chars().all(|c| !c.is_ascii() || c.is_ascii_alphanumeric()));
            }
        }

        #[test]
        fn a_folded_word_stays_as_it_is(text in any::<String>()) {
            for word in words(&text) {
                prop_assert_eq!(fold(&word.folded), word.folded);
            }
        }
    }
}
