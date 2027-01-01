//! The folders that a person wants to search. They stand in a file of their own, so that a damaged
//! index does not lose them (ADR 24).

use std::path::{Path, PathBuf};
use std::{fs, io};

use serde::{Deserialize, Serialize};

use crate::keep;
use crate::output::in_words;

/// The file in the data folder.
pub const NAME: &str = "folders.json";

/// A folder with everything in it, or a single file such as an exported chat.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Folder {
    /// Never used for another one again.
    pub id: i64,
    pub path: PathBuf,
    /// Also read the words on photos and scans. That takes long, so somebody has to ask for it.
    #[serde(default)]
    pub photos: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Folders {
    last_id: i64,
    pub all: Vec<Folder>,
    /// Whether 3/4 in a chat is the third of April. `None` when nobody has said it.
    pub day_first: Option<bool>,
    /// What the photos and scans are written in, such as "eng" and "ben".
    pub languages: Vec<String>,
}

impl Default for Folders {
    fn default() -> Self {
        Folders {
            last_id: 0,
            all: Vec::new(),
            day_first: None,
            languages: vec!["eng".into()],
        }
    }
}

/// Why a folder was not added, in words for the person.
#[derive(Debug, thiserror::Error)]
pub enum FolderError {
    #[error("There is no such file or folder.")]
    NotThere,
    #[error("This one is searched already.")]
    Already,
    #[error("The list of folders could not be saved: {}", in_words(.0))]
    Windows(#[from] io::Error),
}

impl Folders {
    pub fn load(data: &Path) -> Self {
        Folders::saved(data).unwrap_or_default()
    }

    pub(crate) fn saved(data: &Path) -> io::Result<Self> {
        Ok(serde_json::from_slice(&fs::read(data.join(NAME))?)?)
    }

    pub fn save(&self, data: &Path) -> io::Result<()> {
        keep::replace(&data.join(NAME), &serde_json::to_vec_pretty(self)?)
    }

    pub fn add(&mut self, path: &Path) -> Result<Folder, FolderError> {
        let path = std::path::absolute(path)?;
        if !path.exists() {
            return Err(FolderError::NotThere);
        }
        if self.all.iter().any(|folder| is_same(&folder.path, &path)) {
            return Err(FolderError::Already);
        }
        self.last_id += 1;
        let folder = Folder {
            id: self.last_id,
            // Whoever points at a single photo wants its words.
            photos: path.is_file(),
            path,
        };
        self.all.push(folder.clone());
        Ok(folder)
    }
}

/// Windows does not care about large and small letters.
pub(crate) fn is_same(a: &Path, b: &Path) -> bool {
    lower(a) == lower(b)
}

/// Also without a slash at the end.
pub(crate) fn lower(path: &Path) -> PathBuf {
    let path: PathBuf = path.components().collect();
    path.to_string_lossy().to_lowercase().into()
}
