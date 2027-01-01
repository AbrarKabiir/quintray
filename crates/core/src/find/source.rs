//! The way back from a card to the page that it came from, also when the file has moved.

use std::path::{Path, PathBuf};

use super::index::Place;
use super::library::{Library, trouble};
use crate::convert::Problem;

/// The page that a card came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub path: PathBuf,
    pub place: Place,
    /// Of the whole file, to find it when it has moved.
    pub hash: Option<[u8; 32]>,
    /// What was asked for, to mark it on the page.
    pub asked: String,
}

/// Where the file of a card is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Whereabouts {
    Here,
    /// Here, but its words are not the same any more. The page may be another one.
    Changed,
    Moved(PathBuf),
    /// Nowhere that Quintray looks.
    Gone,
}

impl Library {
    /// What a card keeps of a place that was found.
    pub fn source(&self, path: &Path, place: &Place, asked: &str) -> Result<Source, Problem> {
        Ok(Source {
            path: path.to_owned(),
            place: place.clone(),
            hash: self.index.hash_of(path).map_err(trouble)?,
            asked: asked.to_owned(),
        })
    }

    /// Where the file of a card is now. It may have another name and be in another folder that is
    /// searched.
    pub fn look_for(&self, source: &Source) -> Result<Whereabouts, Problem> {
        let is_there = source.path.is_file();
        let now = self.index.hash_of(&source.path).map_err(trouble)?;
        let is_same = now.is_none() || source.hash.is_none() || now == source.hash;
        if is_there && is_same {
            return Ok(Whereabouts::Here);
        }
        if let Some(hash) = source.hash {
            let same = self.index.with_hash(hash).map_err(trouble)?;
            if let Some(path) = same.into_iter().find(|path| path.is_file()) {
                return Ok(Whereabouts::Moved(path));
            }
        }
        if is_there {
            return Ok(Whereabouts::Changed);
        }
        let name = source.path.file_name().unwrap_or_default();
        let named = self.index.named(&name.to_string_lossy()).map_err(trouble)?;
        let mut named = named.into_iter().filter(|path| path.is_file());
        Ok(match (named.next(), named.next()) {
            (Some(path), None) => Whereabouts::Moved(path),
            _ => Whereabouts::Gone,
        })
    }
}
