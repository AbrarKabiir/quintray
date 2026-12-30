//! Which document is this? The content decides, never the name.

use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

use crate::convert::Problem;
use crate::formats::{self, Format, Kind, Recognised};
use crate::office::{self, App};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Document {
    Pdf,
    /// A photo, perhaps of a page.
    Picture(Format),
    Office(App),
}

/// PDF readers accept a little rubbish before the first line, and so do we.
const LOOK_FOR_PDF: u64 = 1024;

/// Reads the first bytes. `Problem::Unknown` for everything that is no document.
pub fn recognise(path: &Path) -> Result<Document, Problem> {
    if path.is_dir() {
        return Err(Problem::Folder);
    }
    let start = start_of(path).map_err(Problem::Input)?;
    if start.windows(5).any(|part| part == b"%PDF-") {
        return Ok(Document::Pdf);
    }
    if let Some(app) = office::file::recognise(path, &start)? {
        return Ok(Document::Office(app));
    }
    match formats::recognise(path).map_err(Problem::Input)? {
        Recognised::Known { format, .. } if format.kind() == Kind::Picture => {
            Ok(Document::Picture(format))
        }
        Recognised::Empty => Err(Problem::Empty),
        _ => Err(Problem::Unknown),
    }
}

fn start_of(path: &Path) -> io::Result<Vec<u8>> {
    let mut start = Vec::new();
    File::open(path)?
        .take(LOOK_FOR_PDF)
        .read_to_end(&mut start)?;
    Ok(start)
}
