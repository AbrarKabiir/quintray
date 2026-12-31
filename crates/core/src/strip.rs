//! Takes the notes out of a picture without saving the picture again: when, where and with which
//! camera it was taken. The picture itself is copied byte for byte, so nothing gets worse.

use crate::formats::Format::{self, Jpg, Png, Webp};

/// The file without its notes. `None` when it is built in a way that this code does not know.
pub(crate) fn without_notes(bytes: &[u8], format: Format) -> Option<Vec<u8>> {
    match format {
        Jpg => jpg(bytes),
        Png => png(bytes),
        Webp => webp(bytes),
        _ => None,
    }
}

/// A JPG is a row of parts. Each starts with FF, a letter and its length. Only these stay: what is
/// needed to draw the picture, its colour profile, and which way is up.
fn jpg(bytes: &[u8]) -> Option<Vec<u8>> {
    const START: u8 = 0xd8;
    const END: u8 = 0xd9;
    const SCAN: u8 = 0xda;
    let mut new = bytes
        .strip_prefix(&[0xff, START])
        .map(|_| vec![0xff, START])?;
    let mut at = 2;
    let mut turn = None;
    let mut turn_goes_to = new.len();
    loop {
        // Any number of FF may stand before a part.
        while bytes.get(at..at + 2)? == [0xff, 0xff] {
            at += 1;
        }
        let &[0xff, kind] = bytes.get(at..)?.first_chunk()? else {
            return None;
        };
        if kind == END {
            new.extend([0xff, END]);
            break;
        }
        let long = usize::from(u16::from_be_bytes(*bytes.get(at + 2..)?.first_chunk()?));
        let part = bytes.get(at..at + 2 + long)?;
        let data = part.get(4..)?;
        let stays = match kind {
            // JFIF. One with a small preview has it behind the 14 bytes that everybody writes.
            0xe0 => data.starts_with(b"JFIF\0") && data.len() == 14,
            0xe1 => {
                if let Some(tiff) = data.strip_prefix(b"Exif\0\0") {
                    turn = turn.or_else(|| turn_of(tiff));
                }
                false
            }
            0xe2 => data.starts_with(b"ICC_PROFILE\0"),
            // Says how the colours are stored. Without it they come out wrong.
            0xee => data.starts_with(b"Adobe"),
            0xe3..=0xef | 0xfe => false,
            _ => true,
        };
        if stays {
            new.extend(part);
        }
        if kind == 0xe0 && stays {
            turn_goes_to = new.len();
        }
        at += 2 + long;
        if kind == SCAN {
            // The picture itself has no length. It goes on until a letter that is none of its own.
            let picture = bytes.get(at..)?;
            let inside = |pair: &[u8]| pair[0] != 0xff || matches!(pair[1], 0 | 0xd0..=0xd7 | 0xff);
            let end = picture.windows(2).position(|pair| !inside(pair))?;
            new.extend(picture.get(..end)?);
            at += end;
        }
    }
    // Phones put a short film or a second picture behind the end. Those have notes of their own.
    if let Some(tiff) = only_the_turn(turn) {
        let long = (tiff.len() as u16 + 8).to_be_bytes();
        let exif = [&b"\xff\xe1"[..], &long, b"Exif\0\0", &tiff].concat();
        new.splice(turn_goes_to..turn_goes_to, exif);
    }
    Some(new)
}

/// Notes that say which way is up, and nothing else. `None` when the picture is upright already.
fn only_the_turn(turn: Option<u8>) -> Option<Vec<u8>> {
    let turn = turn.filter(|turn| (2..=8).contains(turn))?;
    let start = b"MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0";
    Some([&start[..], &[turn], &[0; 6]].concat())
}

/// The number for "which way is up", from 1 to 8.
fn turn_of(tiff: &[u8]) -> Option<u8> {
    let big = tiff.starts_with(b"MM");
    let two = |at: usize| {
        let pair = *tiff.get(at..)?.first_chunk()?;
        Some(if big {
            u16::from_be_bytes(pair)
        } else {
            u16::from_le_bytes(pair)
        })
    };
    let four = |at: usize| {
        let all = *tiff.get(at..)?.first_chunk()?;
        Some(if big {
            u32::from_be_bytes(all)
        } else {
            u32::from_le_bytes(all)
        })
    };
    let list = four(4)? as usize;
    (0..usize::from(two(list)?))
        .map(|i| list + 2 + i * 12)
        .find(|entry| two(*entry) == Some(0x0112))
        .and_then(|entry| u8::try_from(two(entry + 8)?).ok())
}

/// A PNG is a row of chunks: length, name, data, checksum.
fn png(bytes: &[u8]) -> Option<Vec<u8>> {
    const START: &[u8] = b"\x89PNG\r\n\x1a\n";
    // Without them the colours or the see-through parts are wrong.
    const NEEDED: [&[u8]; 9] = [
        b"tRNS", b"gAMA", b"cHRM", b"sRGB", b"iCCP", b"cICP", b"bKGD", b"pHYs", b"sBIT",
    ];
    let mut rest = bytes.strip_prefix(START)?;
    let mut new = START.to_vec();
    let mut turn = None;
    let mut turn_goes_to = None;
    loop {
        let long = u32::from_be_bytes(*rest.first_chunk()?) as usize;
        let chunk = rest.get(..long.checked_add(12)?)?;
        let name = chunk.get(4..8)?;
        if name == b"eXIf" {
            turn = turn.or_else(|| turn_of(chunk.get(8..)?));
        }
        // Notes behind the picture are allowed, but not every program looks for them there.
        if name == b"IDAT" && turn_goes_to.is_none() {
            turn_goes_to = Some(new.len());
        }
        if name == b"IEND" {
            new.extend(chunk);
            if let Some(tiff) = only_the_turn(turn) {
                let named = [b"eXIf", &tiff[..]].concat();
                let long = (tiff.len() as u32).to_be_bytes();
                let whole = [&long[..], &named, &checksum(&named).to_be_bytes()].concat();
                let place = turn_goes_to?;
                new.splice(place..place, whole);
            }
            return Some(new);
        }
        // A capital letter first means that nobody can draw the picture without this chunk.
        if name.first()?.is_ascii_uppercase() || NEEDED.contains(&name) {
            new.extend(chunk);
        }
        rest = rest.get(chunk.len()..)?;
    }
}

/// The CRC-32 behind each chunk of a PNG.
fn checksum(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(!0, |sum: u32, byte| {
        (0..8).fold(sum ^ u32::from(*byte), |sum, _| {
            (sum >> 1) ^ (0xedb8_8320 & (sum & 1).wrapping_neg())
        })
    })
}

/// A WebP is a RIFF file: a name, a length, and data that is filled up to an even length.
fn webp(bytes: &[u8]) -> Option<Vec<u8>> {
    const NEEDED: [&[u8]; 7] = [
        b"VP8 ", b"VP8L", b"VP8X", b"ALPH", b"ANIM", b"ANMF", b"ICCP",
    ];
    /// Bits in the head that say which notes follow.
    const EXIF: u8 = 0b1000;
    const XMP: u8 = 0b0100;
    let (head, rest) = bytes.split_at_checked(12)?;
    if !head.starts_with(b"RIFF") || !head.ends_with(b"WEBP") {
        return None;
    }
    let long = u32::from_le_bytes(*head.get(4..)?.first_chunk()?) as usize;
    // What stands behind the end is no part of the picture.
    let mut rest = rest.get(..long.checked_sub(4)?.min(rest.len()))?;
    let mut body = b"WEBP".to_vec();
    let mut turn = None;
    let mut bits = None;
    while rest.len() >= 8 {
        let long = u32::from_le_bytes(*rest.get(4..)?.first_chunk()?) as usize;
        let whole = long.checked_add(8)?;
        let chunk = rest.get(..whole)?;
        let name = chunk.get(..4)?;
        if name == b"EXIF" {
            let tiff = chunk.get(8..)?;
            turn = turn.or_else(|| turn_of(tiff.strip_prefix(b"Exif\0\0").unwrap_or(tiff)));
        }
        if NEEDED.contains(&name) {
            if name == b"VP8X" {
                bits = Some(body.len() + 8);
            }
            body.extend(chunk);
            if long % 2 == 1 {
                body.push(0);
            }
        }
        rest = rest.get(whole + long % 2..).unwrap_or_default();
    }
    if let Some(bits) = bits {
        let bits = body.get_mut(bits)?;
        *bits &= !(EXIF | XMP);
        if let Some(tiff) = only_the_turn(turn) {
            *bits |= EXIF;
            body.extend(b"EXIF");
            body.extend((tiff.len() as u32).to_le_bytes());
            body.extend(tiff);
        }
    }
    let long = u32::try_from(body.len()).ok()?;
    Some([b"RIFF", &long.to_le_bytes()[..], &body].concat())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn fixture(name: &str) -> Vec<u8> {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/");
        std::fs::read(format!("{folder}{name}")).unwrap()
    }

    fn holds(bytes: &[u8], what: &[u8]) -> bool {
        bytes.windows(what.len()).any(|part| part == what)
    }

    #[test]
    fn the_picture_stays_and_the_notes_go() {
        let photo = fixture("photo.jpg");
        let new = jpg(&photo).unwrap();
        assert!(holds(&photo, b"Quintray Test Camera") && !holds(&new, b"Quintray Test Camera"));
        assert!(holds(&new, b"acsp"), "the colour profile is gone");
        let turn = turn_of(&new[new.windows(6).position(|p| p == b"Exif\0\0").unwrap() + 6..]);
        assert_eq!(turn, Some(6));
        // Twice is the same as once.
        assert_eq!(jpg(&new).unwrap(), new);
    }

    #[test]
    fn what_a_phone_puts_behind_the_end_goes_too() {
        let mut photo = fixture("photo.jpg");
        let new = jpg(&photo).unwrap();
        photo.extend(b"ftypmp42 a short film with a place in it");
        assert_eq!(jpg(&photo).unwrap(), new);
    }

    #[test]
    fn notes_in_words_go_from_a_png() {
        let photo = fixture("photo.png");
        let note = b"Comment\0somewhere";
        let mut chunk = (note.len() as u32).to_be_bytes().to_vec();
        chunk.extend(b"tEXt");
        chunk.extend(note);
        chunk.extend([0; 4]);
        let mut with = photo.clone();
        with.splice(33..33, chunk);
        let new = png(&with).unwrap();
        assert!(!holds(&new, b"somewhere") && holds(&new, b"iCCP"));
        assert_eq!(new, png(&photo).unwrap());
    }

    #[test]
    fn a_webp_no_longer_says_that_it_has_notes() {
        let photo = fixture("photo.webp");
        let mut with = photo.clone();
        with.extend(b"EXIF\x05\0\0\0place\0");
        let long = with.len() as u32 - 8;
        with[4..8].copy_from_slice(&long.to_le_bytes());
        with[20] |= 0b1000;
        let new = webp(&with).unwrap();
        assert!(!holds(&new, b"place"));
        assert_eq!(new, webp(&photo).unwrap());
        assert_eq!(new[20] & 0b1100, 0);
    }

    #[test]
    fn the_checksum_is_the_one_of_png() {
        // The last chunk of every PNG is empty, so its checksum is known.
        assert_eq!(checksum(b"IEND"), 0xae42_6082);
    }

    proptest! {
        /// Files come from strangers. Whatever is in them, this ends and never panics.
        #[test]
        fn any_bytes_are_survived(
            bytes in proptest::collection::vec(any::<u8>(), 0..400),
            which in 0..3_usize,
        ) {
            let (start, format) = [
                (&b"\xff\xd8"[..], Jpg),
                (b"\x89PNG\r\n\x1a\n", Png),
                (b"RIFF\x40\0\0\0WEBP", Webp),
            ][which];
            let _ = without_notes(&[start, &bytes].concat(), format);
        }

        #[test]
        fn a_damaged_photo_is_survived(at in 0..7000_usize, value in any::<u8>()) {
            for (name, format) in [("photo.jpg", Jpg), ("photo.png", Png), ("photo.webp", Webp)] {
                let mut bytes = fixture(name);
                let at = at % bytes.len();
                bytes[at] = value;
                let _ = without_notes(&bytes, format);
                let _ = without_notes(&bytes[..at], format);
            }
        }
    }
}
