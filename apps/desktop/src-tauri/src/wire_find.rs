//! The same as `wire.rs`, for the library.

use std::path::Path;

use quintray_core::find::ask::Part;
use quintray_core::find::index::{Place, Results};
use quintray_core::find::keeper::{Doing, Why};
use quintray_core::find::library::Library;
use quintray_core::find::see::{Picture, Seen};
use serde::Serialize;
use ts_rs::TS;

use crate::wire::{as_src, text};

/// Where Quintray looks.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Searched {
    folders: Vec<SearchedFolder>,
    /// Whether 3/4 in a chat is the third of April. `null` when nobody has said it.
    day_first: Option<bool>,
    /// So many chats leave that open.
    day_or_month: u32,
    /// What photos and scans are written in.
    languages: Vec<String>,
}

/// A folder with everything in it, or a single file.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SearchedFolder {
    id: i64,
    path: String,
    /// The words on photos and scans are read too.
    photos: bool,
    /// So many files can be found.
    files: u32,
    left_out: u32,
    /// Photos and scans that nobody has read.
    unread: u32,
    /// False when the stick is not in, or the folder was moved.
    there: bool,
}

impl From<&Library> for Searched {
    fn from(library: &Library) -> Self {
        let list = library.folders();
        let mut day_or_month = 0;
        let folders = list.all.iter().map(|folder| {
            let count = library.count(folder.id).unwrap_or_default();
            day_or_month += count.day_or_month;
            SearchedFolder {
                id: folder.id,
                path: text(&folder.path),
                photos: folder.photos,
                files: count.files,
                left_out: count.skipped,
                unread: count.photos,
                there: folder.path.exists(),
            }
        });
        Searched {
            folders: folders.collect(),
            day_first: list.day_first,
            day_or_month,
            languages: list.languages,
        }
    }
}

/// A file whose words cannot be found.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct NotSearched {
    pub path: String,
    pub why: String,
}

/// What came of adding folders. Each path that was refused has its reason.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct Added {
    pub searched: Searched,
    pub refused: Vec<NotSearched>,
}

/// What the index does now.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "is", rename_all = "lowercase")]
pub enum IndexNews {
    /// It says what the folders say.
    Rest,
    Working {
        done: usize,
        total: usize,
        /// The name of the file.
        now: String,
        /// The words on photos are read. That takes long for each.
        photos: bool,
    },
    Waiting {
        why: Waits,
    },
    Failed {
        reason: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum Waits {
    Paused,
    /// Something is converted, and that comes first.
    Busy,
    Battery,
}

impl From<Doing> for IndexNews {
    fn from(doing: Doing) -> Self {
        match doing {
            Doing::Nothing(_) => IndexNews::Rest,
            Doing::Working {
                done,
                total,
                now,
                with_eyes,
            } => IndexNews::Working {
                done,
                total,
                now: last_part(&now),
                photos: with_eyes,
            },
            Doing::Waiting(why) => IndexNews::Waiting {
                why: match why {
                    Why::Paused => Waits::Paused,
                    Why::Busy => Waits::Busy,
                    Why::Battery => Waits::Battery,
                },
            },
            Doing::Failed(reason) => IndexNews::Failed { reason },
        }
    }
}

/// Where in a file it stands.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct Spot {
    /// "page 18". Empty for a file without places.
    words: String,
    /// The page gives it back to see more of this place, and does not look into it.
    key: String,
}

impl From<&Place> for Spot {
    fn from(place: &Place) -> Self {
        Spot {
            words: place.in_words(),
            key: serde_json::to_string(place).unwrap_or_default(),
        }
    }
}

/// A few words of the file. What was asked for is marked.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct Said {
    text: String,
    marked: bool,
}

fn said(parts: &[Part]) -> Vec<Said> {
    let said = |part: &Part| Said {
        text: part.text.clone(),
        marked: part.marked,
    };
    parts.iter().map(said).collect()
}

/// One place where the words stand.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct Sighting {
    spot: Spot,
    said: Vec<Said>,
}

/// A file in which the words stand.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct Hit {
    path: String,
    name: String,
    /// The best place first.
    places: Vec<Sighting>,
}

/// A word that is there, but never together with the others.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct Alone {
    word: String,
    files: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct Answer {
    hits: Vec<Hit>,
    /// There are more files than were asked for.
    more: bool,
    /// When nothing was found: the same question with words that are there.
    instead: Option<String>,
    alone: Vec<Alone>,
}

impl From<Results> for Answer {
    fn from(results: Results) -> Self {
        let sighting = |place: &Place, snippet: &[Part]| Sighting {
            spot: place.into(),
            said: said(snippet),
        };
        let hits = results.hits.iter().map(|hit| {
            let first = sighting(&hit.place, &hit.snippet);
            let others = hit.others.iter();
            let others = others.map(|other| sighting(&other.place, &other.snippet));
            Hit {
                path: text(&hit.path),
                name: last_part(&hit.path),
                places: std::iter::once(first).chain(others).collect(),
            }
        });
        Answer {
            hits: hits.collect(),
            more: results.more,
            instead: results.instead,
            alone: results
                .alone
                .into_iter()
                .map(|(word, files)| Alone { word, files })
                .collect(),
        }
    }
}

/// The words around a place that was found, with their lines.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FoundText {
    parts: Vec<Said>,
    /// Which of the parts was found here.
    first: Option<usize>,
    /// More of the file stands before it, and behind it.
    starts_later: bool,
    goes_on: bool,
}

impl From<Seen> for FoundText {
    fn from(seen: Seen) -> Self {
        FoundText {
            parts: said(&seen.parts),
            first: seen.first,
            starts_later: seen.starts_later,
            goes_on: seen.goes_on,
        }
    }
}

/// The page itself, or the photo.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct FoundPicture {
    src: String,
    /// Where the words are, as parts of its width and height: left, top, width, height.
    marks: Vec<[f32; 4]>,
}

impl From<Picture> for FoundPicture {
    fn from(picture: Picture) -> Self {
        FoundPicture {
            src: as_src(&picture.jpg),
            marks: picture.marks,
        }
    }
}

/// What came of a click on a file.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum Opened {
    /// In the program that Windows has for it.
    File,
    /// Its folder, because opening such a file would run it.
    Folder,
    Gone,
}

pub fn last_part(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}
