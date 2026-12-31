//! What a file may be at most, for each place it can go to. The apps change their limits, so these
//! are data that a person can edit, and not code (ADR 19).

use std::collections::HashSet;
use std::path::Path;
use std::{fs, io};

use serde::{Deserialize, Serialize};

use crate::keep;
use crate::output::{in_words, size};

/// The file in the data folder.
pub const NAME: &str = "limits.json";

/// A file below this is hardly a file any more.
const LEAST_BYTES: u64 = 10_000;
const LEAST_WIDTH: u32 = 16;
/// Longer names do not fit on a button.
const LONGEST_NAME: usize = 40;

/// One place. It has a size, a width, or both.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Limit {
    pub name: String,
    /// A MB is a million bytes here. Some programs count 1,048,576, so this is right for both.
    #[serde(default)]
    pub bytes: Option<u64>,
    /// In pixels, for photos and videos.
    #[serde(default)]
    pub width: Option<u32>,
}

impl Limit {
    /// "64 MB", "1080 pixels wide", or both.
    pub fn in_words(&self) -> String {
        let size = self.bytes.map(size);
        let width = self.width.map(|width| format!("{width} pixels wide"));
        let both: Vec<String> = size.into_iter().chain(width).collect();
        both.join(", ")
    }
}

/// "10mb", "1.5 GB" or "800 kb" in bytes. A number alone counts bytes.
pub fn size_from(text: &str) -> Option<u64> {
    let text = text.trim().to_lowercase();
    let end = text.find(|c: char| !c.is_ascii_digit() && c != '.');
    let (number, unit) = text.split_at(end.unwrap_or(text.len()));
    let times = match unit.trim() {
        "" | "b" => 1.0,
        "k" | "kb" => 1e3,
        "m" | "mb" => 1e6,
        "g" | "gb" => 1e9,
        _ => return None,
    };
    let bytes = number.parse::<f64>().ok()? * times;
    // Far more than any drive holds, and far less than what a double can count exactly.
    (bytes < 1e15).then_some(bytes.round() as u64)
}

/// Why a list was not saved, in words for the person.
#[derive(Debug, thiserror::Error)]
pub enum LimitError {
    #[error("Every limit needs a name.")]
    NoName,
    #[error("A name can have {LONGEST_NAME} letters at most.")]
    LongName,
    #[error("There are two limits with the name {0}.")]
    Twice(String),
    #[error("{0} needs a size or a width, or it is no limit.")]
    NoLimit(String),
    #[error("The limit for {0} is too small for any file.")]
    TooSmall(String),
    #[error("The limits could not be saved: {}", in_words(.0))]
    Windows(#[from] io::Error),
}

/// Looked up on 31 December 2026. Where an app has several limits, this is the lowest one that a
/// person is likely to meet. `docs/adr/0019-limits-are-data.md` names the sources.
pub fn built_in() -> Vec<Limit> {
    const MB: u64 = 1_000_000;
    [
        ("University portal", Some(10 * MB), None),
        ("WhatsApp", Some(64 * MB), None),
        ("Instagram", None, Some(1080)),
        ("Facebook", None, Some(2048)),
        ("Teams", Some(100 * MB), None),
        ("Email", Some(20 * MB), None),
    ]
    .map(|(name, bytes, width)| Limit {
        name: name.to_owned(),
        bytes,
        width,
    })
    .into()
}

/// The person's own list, or the built-in one when there is none that makes sense.
pub fn load(data: &Path) -> Vec<Limit> {
    let saved = fs::read(data.join(NAME)).ok();
    saved
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .and_then(|limits: Vec<Limit>| tidy(&limits).ok())
        .unwrap_or_else(built_in)
}

/// Keeps the whole list, or changes nothing and says why.
pub fn save(data: &Path, limits: &[Limit]) -> Result<(), LimitError> {
    let text = serde_json::to_vec_pretty(&tidy(limits)?).map_err(io::Error::from)?;
    Ok(keep::replace(&data.join(NAME), &text)?)
}

/// Back to the built-in list.
pub fn reset(data: &Path) -> Result<(), LimitError> {
    match fs::remove_file(data.join(NAME)) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error.into()),
        _ => Ok(()),
    }
}

fn tidy(limits: &[Limit]) -> Result<Vec<Limit>, LimitError> {
    let mut names = HashSet::new();
    let mut tidy = Vec::with_capacity(limits.len());
    for limit in limits {
        let name = limit.name.trim().to_owned();
        if name.is_empty() {
            return Err(LimitError::NoName);
        }
        if name.chars().count() > LONGEST_NAME {
            return Err(LimitError::LongName);
        }
        if !names.insert(name.to_lowercase()) {
            return Err(LimitError::Twice(name));
        }
        if limit.bytes.is_none() && limit.width.is_none() {
            return Err(LimitError::NoLimit(name));
        }
        if limit.bytes.is_some_and(|bytes| bytes < LEAST_BYTES)
            || limit.width.is_some_and(|width| width < LEAST_WIDTH)
        {
            return Err(LimitError::TooSmall(name));
        }
        tidy.push(Limit {
            name,
            ..limit.clone()
        });
    }
    Ok(tidy)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_are_read_as_people_write_them() {
        for (text, bytes) in [
            ("10mb", Some(10_000_000)),
            (" 1.5 GB ", Some(1_500_000_000)),
            ("800 kb", Some(800_000)),
            ("1000", Some(1000)),
            ("0.29MB", Some(290_000)),
            ("ten", None),
            ("10 cats", None),
            ("1.2.3mb", None),
            ("", None),
            ("999999999999gb", None),
        ] {
            assert_eq!(size_from(text), bytes, "{text}");
        }
    }
}
