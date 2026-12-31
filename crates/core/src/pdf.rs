//! Looks into PDFs, and compares a new one with the pages it was made from.
//!
//! PDFium does the reading, in a program of its own: `quintray-pages`. The writers are others, so no
//! program ever says that its own work is good.

use std::io;
use std::path::Path;

use image::RgbImage;
use image::imageops::{self, FilterType};
use serde::{Deserialize, Serialize};

use crate::convert::Problem;
use crate::documents::{Document, recognise};
use crate::engines::{Engine, Engines};
use crate::process::{Cancel, RunError};
use crate::sys;

/// What `quintray-pages` returns when it cannot load PDFium.
pub const NO_LIBRARY: u8 = 3;
/// How many pixels wide a page is drawn when it is only compared.
pub const DRAWN: i32 = 480;
/// A sketch has this many colours in each row, and as many rows.
const SKETCH: u32 = 32;
/// How far two sketches of the same page may be apart in one place, of 255. The same page turned is
/// drawn again, so the edges of its letters differ a little.
const ALIKE: u8 = 12;
/// A page with fewer letters than this is a photo of a page, if there is a photo.
pub const FEW_LETTERS: usize = 12;

/// Which PDFium this file is.
pub fn library_version(path: &Path) -> io::Result<String> {
    sys::file_version(path)
}

/// One line from `quintray-pages`.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Line {
    /// Comes first.
    About(About),
    /// One for each page, in order.
    Page(Page),
    /// A page is in a file now.
    Drawn(Drawn),
    /// The file needs a password.
    Locked,
    /// Nobody can read it. The text is for the log.
    Damaged(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct About {
    pub pages: u32,
    pub signed: bool,
    /// It opens without a password, but its owner has forbidden something.
    pub guarded: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Drawn {
    /// Of the file.
    pub name: String,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Page {
    /// As a person sees it, in points. An inch has 72.
    pub width: f32,
    pub height: f32,
    /// How far the page is turned from the way it is stored: 0, 90, 180 or 270.
    pub turn: u16,
    pub text: String,
    pub pictures: u32,
    /// How much of the page the largest picture covers, from 0 to 1.
    pub covered: f32,
    /// What it looks like, see `sketch_of`. Empty when nobody asked for it.
    pub sketch: Vec<u8>,
}

impl Page {
    /// The letters alone. Programs do not agree on where a space or a new line is.
    pub fn letters(&self) -> String {
        self.text.chars().filter(|c| c.is_alphanumeric()).collect()
    }

    /// A photo of a page. A person can read it, and a program cannot.
    pub fn is_scan(&self) -> bool {
        self.covered > 0.4 && self.letters().chars().count() < FEW_LETTERS
    }

    /// What this page looks like after a turn to the right by 0, 90, 180 or 270 degrees.
    #[must_use]
    pub fn turned(&self, by: u16) -> Self {
        let mut page = self.clone();
        for _ in 0..(by % 360) / 90 {
            (page.width, page.height) = (page.height, page.width);
            page.turn = (page.turn + 90) % 360;
            if let Some(old) = RgbImage::from_raw(SKETCH, SKETCH, page.sketch.clone()) {
                page.sketch = imageops::rotate90(&old).into_raw();
            }
        }
        page
    }

    /// Says what is different, in words for the log.
    fn compare(&self, hoped: &Page) -> Result<(), String> {
        let sizes = [(self.width, hoped.width), (self.height, hoped.height)];
        if sizes.iter().any(|(new, old)| (new - old).abs() > 1.0) {
            return Err(format!(
                "is {:.0} x {:.0} and not {:.0} x {:.0}",
                self.width, self.height, hoped.width, hoped.height
            ));
        }
        // PDFium reads a page from its top to its bottom, so after a turn the lines come in another
        // order. Where they stand is seen in the sketch.
        let sorted = |page: &Page| {
            let mut letters: Vec<char> = page.letters().chars().collect();
            letters.sort_unstable();
            letters
        };
        if self.letters() != hoped.letters() && sorted(self) != sorted(hoped) {
            return Err("has other words".into());
        }
        alike(&self.sketch, &hoped.sketch)
    }
}

/// Compares two sketches. Says what is wrong, in words for the log.
pub(crate) fn alike(new: &[u8], hoped: &[u8]) -> Result<(), String> {
    let apart = new.iter().zip(hoped).map(|(new, old)| new.abs_diff(*old));
    match apart.max() {
        Some(apart) if apart <= ALIKE && new.len() == hoped.len() => Ok(()),
        Some(apart) => Err(format!("looks different, by {apart} of 255")),
        None => Err("was not drawn".into()),
    }
}

/// The size at which a page is compared: 480 across, and never more than twice as high. A page can be
/// a thread of 1 by 10,000, and a picture of it at full width would fill the memory.
pub fn compared_at(width: f32, height: f32) -> (u32, u32) {
    let across = DRAWN as f32;
    let scale = (across / width).min(across * 2.0 / height);
    let whole = |side: f32| (side * scale).round().max(1.0) as u32;
    (whole(width), whole(height))
}

/// A picture mixed down to 32 x 32 colours. Two pages that look alike give almost the same numbers,
/// however large they were drawn.
pub fn sketch_of(drawn: &RgbImage) -> Vec<u8> {
    imageops::resize(drawn, SKETCH, SKETCH, FilterType::Triangle).into_raw()
}

/// How much to find out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Depth {
    /// Enough to say what a file is: the first pages, without drawing them.
    Glance,
    /// Every page is read and drawn.
    Whole,
}

/// A PDF that opens.
#[derive(Debug, Clone)]
pub struct Pdf {
    pub count: u32,
    pub signed: bool,
    /// What its owner allows.
    pub may_change: bool,
    pub may_copy: bool,
    /// All of them, or the first few after a glance.
    pub pages: Vec<Page>,
}

impl Pdf {
    /// Most of its pages are photos.
    pub fn is_scan(&self) -> bool {
        let scans = self.pages.iter().filter(|page| page.is_scan()).count();
        scans * 2 > self.pages.len()
    }
}

/// How many pages a glance looks at.
const GLANCE: u32 = 8;

/// Opens a PDF, or says why that is not possible. `on_page` hears how much is done, from 0 to 1.
pub fn look(
    engines: &Engines,
    path: &Path,
    depth: Depth,
    cancel: &Cancel,
    on_page: &mut dyn FnMut(f32),
) -> Result<Pdf, Problem> {
    if recognise(path)? != Document::Pdf {
        return Err(Problem::Unknown);
    }
    let (how, most) = match depth {
        Depth::Glance => ("text", GLANCE),
        Depth::Whole => ("sketch", 0),
    };
    let mut about = None;
    let mut pages = Vec::new();
    let mut trouble = None;
    let run = engines.run(Engine::Pdfium).args(["look", how]);
    let path = std::path::absolute(path)?;
    let run = run.args([most.to_string()]).args([&path]);
    let log = run.lines(cancel, |line| match serde_json::from_str(line) {
        Ok(Line::About(found)) => about = Some(found),
        Ok(Line::Page(page)) => {
            pages.push(page);
            let count = about.as_ref().map_or(1, |a: &About| a.pages.max(1));
            on_page(pages.len() as f32 / count as f32);
        }
        Ok(Line::Locked) => trouble = Some(Problem::Password),
        Ok(Line::Damaged(why)) => trouble = Some(Problem::Damaged(why)),
        Ok(Line::Drawn(_)) => {}
        Err(error) => trouble = Some(Problem::Damaged(error.to_string())),
    });
    let log = log.map_err(from_pdfium)?;
    if let Some(problem) = trouble {
        return Err(problem);
    }
    let About {
        pages: count,
        signed,
        guarded,
    } = about.ok_or(Problem::Damaged(log))?;
    let expected = if most == 0 { count } else { count.min(most) };
    if count == 0 || pages.len() != expected as usize {
        let found = pages.len();
        return Err(Problem::Damaged(format!("{found} of {count} pages")));
    }
    let (may_change, may_copy) = if guarded {
        permissions(engines, &path, cancel)?
    } else {
        (true, true)
    };
    Ok(Pdf {
        count,
        signed,
        may_change,
        may_copy,
        pages,
    })
}

/// A crash of PDFium is the fault of the file. A missing library is not.
pub(crate) fn from_pdfium(error: RunError) -> Problem {
    match error {
        RunError::Failed { code, .. } if code == Some(NO_LIBRARY.into()) => {
            Problem::EngineMissing(Engine::Pdfium)
        }
        other => Problem::from_run(other, Engine::Pdfium),
    }
}

/// Whether the owner allows changes and copies. PDFium only knows the older kinds of protection, so
/// qpdf is asked.
fn permissions(engines: &Engines, path: &Path, cancel: &Cancel) -> Result<(bool, bool), Problem> {
    #[derive(Deserialize)]
    struct Answer {
        encrypt: Encrypt,
    }
    #[derive(Deserialize)]
    struct Encrypt {
        capabilities: Capabilities,
    }
    #[derive(Deserialize)]
    struct Capabilities {
        extract: bool,
        #[serde(rename = "modifyassembly")]
        assemble: bool,
        #[serde(rename = "modifyother")]
        change: bool,
    }
    let run = engines.run(Engine::Qpdf);
    let run = run.args(["--json", "--json-key=encrypt", "--warning-exit-0"]);
    let said = run
        .args([path])
        .read(cancel)
        .map_err(|error| Problem::from_run(error, Engine::Qpdf))?;
    let answer: Answer = serde_json::from_slice(&said.stdout)
        .map_err(|error| Problem::Damaged(error.to_string()))?;
    let may = answer.encrypt.capabilities;
    Ok((may.assemble || may.change, may.extract))
}

/// Opens a new PDF and compares every page with what it should be. `hoped` comes from the originals.
pub fn check(
    engines: &Engines,
    new: &Path,
    hoped: &[Page],
    cancel: &Cancel,
) -> Result<Pdf, Problem> {
    let failed = |why: String| Problem::CheckFailed(why);
    let pdf = look(engines, new, Depth::Whole, cancel, &mut |_| {}).map_err(|p| match p {
        // The new file is at fault, not the one that the person brought.
        Problem::Damaged(why) => failed(why),
        Problem::Empty | Problem::Unknown | Problem::Password => failed(p.to_string()),
        Problem::Input(why) => failed(why.to_string()),
        other => other,
    })?;
    if pdf.pages.len() != hoped.len() {
        let (new, old) = (pdf.pages.len(), hoped.len());
        return Err(failed(format!("{new} pages and not {old}")));
    }
    for (i, (page, hoped)) in pdf.pages.iter().zip(hoped).enumerate() {
        page.compare(hoped)
            .map_err(|why| failed(format!("page {} {why}", i + 1)))?;
    }
    Ok(pdf)
}
