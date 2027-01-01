//! The person's choices, kept in `settings.json` in the data folder.

use std::path::{Path, PathBuf};
use std::{fs, io};

use quintray_core::keep;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum Season {
    #[default]
    Winter,
    Summer,
}

/// A value that is missing in the file, because it is new, gets its default.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(default)]
pub struct Settings {
    pub season: Season,
    /// Where new files go. `null` means next to each original.
    #[ts(type = "string | null")]
    pub folder: Option<PathBuf>,
    /// Off until asked for.
    pub sound: bool,
    /// From 0 to 1.
    pub volume: f64,
    /// The first page has been seen.
    pub welcomed: bool,
    /// Word, Excel and PowerPoint may be used, although they connect to Microsoft by themselves.
    /// `null` until somebody has answered.
    pub microsoft: Option<bool>,
    pub assignment: Assignment,
    /// Files are read in for the search on battery too.
    #[serde(rename = "indexOnBattery")]
    pub index_on_battery: bool,
}

/// How an assignment is named. It stays on this PC, like everything here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(default)]
pub struct Assignment {
    /// Words in {} are filled in.
    pub pattern: String,
    /// Of the person, at the university.
    pub id: String,
    pub name: String,
    /// The one from the last time.
    pub course: String,
}

impl Default for Assignment {
    fn default() -> Self {
        Assignment {
            pattern: "{id}_{course}_{task}".into(),
            id: String::new(),
            name: String::new(),
            course: String::new(),
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            season: Season::default(),
            folder: None,
            sound: false,
            volume: 0.6,
            welcomed: false,
            microsoft: None,
            assignment: Assignment::default(),
            index_on_battery: false,
        }
    }
}

const NAME: &str = "settings.json";

/// The defaults when there is no file yet, or one that makes no sense.
pub fn load(data: &Path) -> Settings {
    let saved = fs::read(data.join(NAME)).ok();
    let mut settings: Settings = saved
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    settings.volume = settings.volume.clamp(0.0, 1.0);
    settings
}

pub fn save(data: &Path, settings: &Settings) -> io::Result<()> {
    keep::replace(&data.join(NAME), &serde_json::to_vec_pretty(settings)?)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn choices_come_back_and_nothing_else_is_left() {
        let data = tempfile::tempdir().unwrap();
        // The folder is made when it is needed.
        let data = data.path().join("Quintray");
        let mine = Settings {
            season: Season::Summer,
            folder: Some(r"D:\নতুন ছবি".into()),
            sound: true,
            volume: 0.25,
            welcomed: true,
            microsoft: Some(false),
            assignment: Assignment {
                pattern: "{task} {name}".into(),
                id: "2211043".into(),
                ..Assignment::default()
            },
            index_on_battery: true,
        };
        save(&data, &Settings::default()).unwrap();
        save(&data, &mine).unwrap();
        assert_eq!(load(&data), mine);
        assert_eq!(fs::read_dir(&data).unwrap().count(), 1);
    }

    #[test]
    fn a_file_that_makes_no_sense_means_the_defaults() {
        let data = tempfile::tempdir().unwrap();
        let written = |text: &str| {
            fs::write(data.path().join(NAME), text).unwrap();
            load(data.path())
        };
        assert_eq!(load(data.path()), Settings::default());
        assert_eq!(written("{"), Settings::default());
        assert_eq!(written(r#"{"season":"spring"}"#), Settings::default());
        // From another version: one value is missing here, and one is unknown.
        let older = written(r#"{"season":"summer","volume":7,"colour":"red"}"#);
        assert_eq!((older.season, older.volume), (Season::Summer, 1.0));
        assert!(!older.sound && older.microsoft.is_none());
    }
}
