//! What a person brings in: files, folders and copied pictures. Nothing is converted here, and
//! every file is only read.

use std::fs;
use std::io;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};

use image::ExtendedColorType::Rgba8;
use image::ImageFormat;

use crate::convert::Problem;
use crate::documents::{self, Document};
use crate::formats::{Format, Recognised, recognise};
use crate::office::App;

/// So that a whole drive that was dropped by mistake does not fill the window.
pub const MOST_FROM_FOLDERS: usize = 500;

/// One file, before the person says what it should become.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Arrival {
    pub path: PathBuf,
    pub name: String,
    pub bytes: u64,
    /// By its content. The name may promise something else.
    pub format: Option<Format>,
    /// A file for the office. A photo has a format, and can be a page all the same.
    pub paper: Option<Paper>,
    /// Why nothing can be done with it.
    pub trouble: Option<Trouble>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Paper {
    Pdf,
    Office(App),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trouble {
    Empty,
    Unknown,
    /// Only what lies directly in a folder is taken, so a folder inside it stays out.
    Folder,
    /// It is not there, or it cannot be opened.
    Gone,
    TooMany,
    /// An Office file with a password.
    Password,
    /// The format of Office from before 2007.
    OldOffice,
}

/// Looks at the first bytes of each file. In place of a folder, the files inside it are taken.
pub fn look(paths: &[PathBuf]) -> Vec<Arrival> {
    let mut found = Vec::new();
    let mut from_folders = 0;
    for path in paths {
        if !path.is_dir() {
            found.push(look_at(path));
            continue;
        }
        let Ok(inside) = inside(path) else {
            found.push(refuse(path, Trouble::Gone));
            continue;
        };
        if inside.is_empty() {
            found.push(refuse(path, Trouble::Empty));
        }
        for path in inside {
            found.push(if path.is_dir() {
                refuse(&path, Trouble::Folder)
            } else if from_folders == MOST_FROM_FOLDERS {
                refuse(&path, Trouble::TooMany)
            } else {
                from_folders += 1;
                look_at(&path)
            });
        }
    }
    found
}

/// The files of a folder, sorted by name, and then the folders in it. Without what Windows hides.
fn inside(folder: &Path) -> io::Result<Vec<PathBuf>> {
    const HIDDEN: u32 = 2;
    let mut all = Vec::new();
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        if entry.metadata()?.file_attributes() & HIDDEN == 0 {
            all.push(entry.path());
        }
    }
    all.sort_by_cached_key(|path| (path.is_dir(), name_of(path).to_lowercase()));
    Ok(all)
}

fn look_at(path: &Path) -> Arrival {
    let seen = fs::metadata(path).and_then(|facts| Ok((facts.len(), recognise(path)?)));
    let Ok((bytes, seen)) = seen else {
        return refuse(path, Trouble::Gone);
    };
    let (mut format, mut paper, mut trouble) = (None, None, None);
    match seen {
        Recognised::Known { format: known, .. } => format = Some(known),
        Recognised::Empty => trouble = Some(Trouble::Empty),
        Recognised::Unknown => match documents::recognise(path) {
            Ok(Document::Pdf) => paper = Some(Paper::Pdf),
            Ok(Document::Office(app)) => paper = Some(Paper::Office(app)),
            Err(Problem::OfficePassword) => trouble = Some(Trouble::Password),
            Err(Problem::OldOffice) => trouble = Some(Trouble::OldOffice),
            Err(Problem::Input(_)) => trouble = Some(Trouble::Gone),
            Ok(Document::Picture(_)) | Err(_) => trouble = Some(Trouble::Unknown),
        },
    }
    Arrival {
        path: path.to_owned(),
        name: name_of(path),
        bytes,
        format,
        paper,
        trouble,
    }
}

fn refuse(path: &Path, trouble: Trouble) -> Arrival {
    Arrival {
        path: path.to_owned(),
        name: name_of(path),
        bytes: 0,
        format: None,
        paper: None,
        trouble: Some(trouble),
    }
}

/// A drive such as `D:\` has no name, so it goes by its path.
fn name_of(path: &Path) -> String {
    let name = path.file_name().unwrap_or(path.as_os_str());
    name.to_string_lossy().into_owned()
}

/// Saves a copied picture as a file, so it can be converted like any other. Each one gets a folder
/// of its own, because all of them have the same name.
pub fn keep_picture(folder: &Path, width: u32, height: u32, rgba: &[u8]) -> io::Result<PathBuf> {
    let own = tempfile::Builder::new()
        .prefix("pasted-")
        .tempdir_in(folder)?;
    let path = own.path().join("Pasted picture.png");
    if rgba.len() as u64 != 4 * u64::from(width) * u64::from(height) {
        return Err(io::Error::other(
            "the picture has the wrong number of pixels",
        ));
    }
    image::save_buffer_with_format(&path, rgba, width, height, Rgba8, ImageFormat::Png)
        .map_err(io::Error::other)?;
    // From now on it lives as long as `folder`.
    let _ = own.keep();
    Ok(path)
}
