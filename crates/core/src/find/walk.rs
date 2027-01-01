//! Goes through a folder and says which files are in it. Nothing is opened.

use std::collections::HashSet;
use std::fs::{self, Metadata};
use std::os::windows::fs::MetadataExt as _;
use std::path::{Path, PathBuf};

use super::folders::lower;
use crate::convert::Problem;
use crate::output::PARTIAL;
use crate::pack_list::{FOLDERS, is_odd};
use crate::process::Cancel;

/// More files than this are no folder for studying. Somebody chose a whole drive.
pub const MOST_FILES: usize = 200_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileSeen {
    pub path: PathBuf,
    pub bytes: u64,
    /// In the units of Windows, ten million in a second. Two changes in one second are two.
    pub changed: i64,
    /// Only its name is on this PC. Opening it would start a download.
    pub in_cloud: bool,
    /// Linux made it, and Windows opens nothing or something else under this name.
    pub odd_name: bool,
}

#[derive(Debug, Default)]
pub struct Walked {
    pub files: Vec<FileSeen>,
    /// Nobody could look into these. So nobody knows whether something in them is gone.
    pub closed: Vec<PathBuf>,
}

/// `None` when the folder is not there, as with a USB stick that was pulled out. `others` are the
/// folders with an entry of their own, in small letters.
pub fn walk(
    root: &Path,
    others: &HashSet<PathBuf>,
    cancel: &Cancel,
) -> Result<Option<Walked>, Problem> {
    let mut walked = Walked::default();
    let Ok(about) = fs::metadata(root) else {
        return Ok(None);
    };
    if about.is_file() {
        walked.files.push(seen(root.to_owned(), &about, false));
        return Ok(Some(walked));
    }
    let mut open = vec![root.to_owned()];
    while let Some(folder) = open.pop() {
        if cancel.is_cancelled() {
            return Err(Problem::Cancelled);
        }
        let Ok(entries) = fs::read_dir(&folder) else {
            walked.closed.push(folder);
            continue;
        };
        for entry in entries {
            // The rest of the folder is unknown then, and not gone.
            let Ok(entry) = entry else {
                walked.closed.push(folder.clone());
                break;
            };
            let (path, whole) = (entry.path(), entry.file_name());
            let name = whole.to_string_lossy();
            // Half a letter cannot be written down, and such a path could not be passed on.
            let is_odd = is_odd(&path) || whole.to_str().is_none();
            // On Windows this comes from the list of the folder, without another question.
            let Ok(about) = entry.metadata() else {
                walked.closed.push(path);
                continue;
            };
            if about.is_symlink() || is_hidden(&name, &about) {
                // A link can lead in a circle, or out of what the person has chosen.
            } else if is_odd {
                walked.files.push(seen(folder.join(&*name), &about, true));
            } else if about.is_dir() {
                let is_built = FOLDERS.contains(&name.to_lowercase().as_str());
                if !is_built && !others.contains(&lower(&path)) {
                    open.push(path);
                }
            } else if !name.ends_with(PARTIAL) && !others.contains(&lower(&path)) {
                if walked.files.len() == MOST_FILES {
                    return Err(Problem::TooManyToSearch);
                }
                walked.files.push(seen(path, &about, false));
            }
        }
    }
    Ok(Some(walked))
}

fn is_hidden(name: &str, about: &Metadata) -> bool {
    const HIDDEN: u32 = 0x2;
    name.starts_with('.') || about.file_attributes() & HIDDEN != 0
}

fn seen(path: PathBuf, about: &Metadata, odd_name: bool) -> FileSeen {
    /// Kept elsewhere, and fetched when somebody opens or reads it.
    const OFFLINE: u32 = 0x1000;
    const ON_OPEN: u32 = 0x4_0000;
    const ON_READ: u32 = 0x40_0000;
    FileSeen {
        path,
        bytes: about.file_size(),
        changed: i64::try_from(about.last_write_time()).unwrap_or(i64::MAX),
        in_cloud: about.file_attributes() & (OFFLINE | ON_OPEN | ON_READ) != 0,
        odd_name,
    }
}
