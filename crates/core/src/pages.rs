//! Joins, splits, orders and turns the pages of PDFs. qpdf moves them, and PDFium compares each new
//! page with the one it came from.

use std::ffi::OsString;
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::{fs, iter};

use crate::convert::{Done, Problem, Stage, name_of};
use crate::engines::{Engine, Engines};
use crate::output::{self, Output, check_space};
use crate::pdf::{self, Depth, Page, Pdf};
use crate::process::{Cancel, Said};
use crate::queue::{Lane, Task};
use crate::sys;

/// Looking at the originals takes about as long as making the new file and checking it.
const LOOKING: f32 = 0.8;

/// One page of a new PDF, and where it comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Leaf {
    /// The place of its file in the list, from 0.
    pub file: usize,
    /// From 0.
    pub page: usize,
    /// How far to turn it to the right: 0, 90, 180 or 270.
    pub turn: u16,
}

/// Makes one PDF from the pages of others.
#[derive(Debug, Clone)]
pub struct Arrange {
    pub inputs: Vec<PathBuf>,
    /// The new pages in order. Without it, every page of every file as it is.
    pub leaves: Option<Vec<Leaf>>,
    pub folder: PathBuf,
}

/// Cuts one PDF into several.
#[derive(Debug, Clone)]
pub struct Split {
    pub input: PathBuf,
    pub parts: Parts,
    pub folder: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Parts {
    /// So many pages in each. The last one may have fewer.
    Every(usize),
    /// First and last page of each part, from 0.
    Ranges(Vec<(usize, usize)>),
}

impl Task for Arrange {
    fn inputs(&self) -> &[PathBuf] {
        &self.inputs
    }

    fn lane(&self) -> Lane {
        Lane::Small
    }

    fn run(
        &self,
        engines: &Engines,
        cancel: &Cancel,
        on_stage: &mut dyn FnMut(Stage),
    ) -> Result<Done, Problem> {
        let originals = open(engines, &self.inputs, cancel, on_stage)?;
        let leaves = self.leaves.clone().unwrap_or_else(|| all_of(&originals));
        if leaves.is_empty() {
            return Err(Problem::NoPages);
        }
        if leaves.iter().any(|leaf| !leaf.turn.is_multiple_of(90)) {
            return Err(Problem::Unsupported(
                "A page can only be turned by quarters.",
            ));
        }
        let hoped: Option<Vec<Page>> = leaves.iter().map(|leaf| leaf.of(&originals)).collect();
        let hoped = hoped.ok_or(Problem::NoSuchPage)?;

        let folder = &std::path::absolute(&self.folder)?;
        check_space(folder, size_of_all(&self.inputs))?;
        let output = Output::announced(folder, &self.name(), "pdf", &mut |partial| {
            on_stage(Stage::Naming(partial.to_owned()));
        })?;
        on_stage(Stage::Converting(LOOKING));
        let log = write(engines, &self.inputs, &leaves, output.partial(), cancel)
            .map_err(|problem| problem.or_full_drive(folder))?;
        on_stage(Stage::Checking);
        pdf::check(engines, output.partial(), &hoped, cancel)
            .map_err(|problem| problem.or_full_drive(folder))?;
        Ok(Done {
            proof: format!(
                "{} compared with the originals.",
                count(hoped.len(), "page")
            ),
            notes: notes_about(&self.inputs, &originals, &log),
            path: output.finish()?,
            ..Done::default()
        })
    }
}

impl Arrange {
    fn name(&self) -> String {
        match &self.inputs[..] {
            [only] => format!("{} edited", stem(only)),
            [first, ..] => joined_name(first, self.inputs.len()),
            [] => String::new(),
        }
    }
}

/// What a person should know about a new PDF that was made from these.
pub(crate) fn notes_about(inputs: &[PathBuf], originals: &[Pdf], log: &str) -> Vec<String> {
    let mut notes = Vec::new();
    for (path, original) in inputs.iter().zip(originals) {
        if original.signed {
            let name = name_of(path);
            notes.push(format!(
                "{name} is signed. The signature counts only in the original."
            ));
        }
    }
    if log.contains("WARNING") {
        notes.push("The original had a small fault. It is repaired in the new file.".into());
    }
    notes
}

impl Task for Split {
    fn inputs(&self) -> &[PathBuf] {
        std::slice::from_ref(&self.input)
    }

    fn lane(&self) -> Lane {
        Lane::Small
    }

    fn run(
        &self,
        engines: &Engines,
        cancel: &Cancel,
        on_stage: &mut dyn FnMut(Stage),
    ) -> Result<Done, Problem> {
        let inputs = self.inputs();
        let originals = open(engines, inputs, cancel, on_stage)?;
        let pages = originals.first().map_or(&[][..], |pdf| &pdf.pages);
        let parts = self.parts.of(pages.len())?;

        let folder = &std::path::absolute(&self.folder)?;
        check_space(folder, size_of_all(inputs))?;
        let name = format!("{} in parts", stem(&self.input));
        let output = Output::announced_folder(folder, &name, &mut |partial| {
            on_stage(Stage::Naming(partial.to_owned()));
        })?;
        let mut logs = String::new();
        let mut made = Vec::new();
        for (i, (first, last)) in parts.iter().copied().enumerate() {
            let share = i as f32 / parts.len() as f32;
            on_stage(Stage::Converting(LOOKING + (1.0 - LOOKING) * share));
            let path = output
                .partial()
                .join(self.part_name(first, last, pages.len()));
            let leaves: Vec<_> = (first..=last).map(Leaf::plain).collect();
            logs += &write(engines, inputs, &leaves, &path, cancel)
                .map_err(|problem| problem.or_full_drive(folder))?;
            made.push(path);
        }
        on_stage(Stage::Checking);
        for (path, (first, last)) in made.iter().zip(&parts) {
            pdf::check(engines, path, &pages[*first..=*last], cancel)
                .map_err(|problem| problem.or_full_drive(folder))?;
        }
        let notes = notes_about(inputs, &originals, &logs);
        let (parts, pages) = (count(parts.len(), "part"), count(pages.len(), "page"));
        Ok(Done {
            path: output.finish()?,
            proof: format!("{parts}, {pages} compared with the original."),
            notes,
            ..Done::default()
        })
    }
}

impl Split {
    /// "lecture page 07.pdf" or "lecture pages 08-14.pdf". With zeros, so that they sort well.
    fn part_name(&self, first: usize, last: usize, pages: usize) -> String {
        let digits = pages.to_string().len();
        let which = if first == last {
            format!(" page {:0digits$}", first + 1)
        } else {
            format!(" pages {:0digits$}-{:0digits$}", first + 1, last + 1)
        };
        let end = format!("{which}.pdf");
        output::shorten(&stem(&self.input), end.len()) + &end
    }
}

impl Parts {
    fn of(&self, pages: usize) -> Result<Vec<(usize, usize)>, Problem> {
        let parts: Vec<_> = match self {
            Parts::Every(0) => Vec::new(),
            Parts::Every(size) => (0..pages)
                .step_by(*size)
                .map(|first| (first, (first + size - 1).min(pages - 1)))
                .collect(),
            Parts::Ranges(ranges) => ranges.clone(),
        };
        if parts
            .iter()
            .any(|(first, last)| first > last || *last >= pages)
        {
            return Err(Problem::NoSuchPage);
        }
        if parts.is_empty() {
            return Err(Problem::NoPages);
        }
        Ok(parts)
    }
}

impl Leaf {
    fn plain(page: usize) -> Self {
        Leaf {
            file: 0,
            page,
            turn: 0,
        }
    }

    /// What this page has to look like.
    fn of(&self, originals: &[Pdf]) -> Option<Page> {
        let page = originals.get(self.file)?.pages.get(self.page)?;
        Some(page.turned(self.turn))
    }
}

fn all_of(originals: &[Pdf]) -> Vec<Leaf> {
    let pages = |(file, pdf): (usize, &Pdf)| {
        (0..pdf.pages.len()).map(move |page| Leaf {
            file,
            page,
            turn: 0,
        })
    };
    originals.iter().enumerate().flat_map(pages).collect()
}

/// Reads and draws every page of every file, and stops at the first file that cannot be used.
pub(crate) fn open(
    engines: &Engines,
    inputs: &[PathBuf],
    cancel: &Cancel,
    on_stage: &mut dyn FnMut(Stage),
) -> Result<Vec<Pdf>, Problem> {
    let mut originals = Vec::new();
    for (i, path) in inputs.iter().enumerate() {
        let mut on_page = |share: f32| {
            let share = (i as f32 + share) / inputs.len() as f32;
            on_stage(Stage::Converting(share * LOOKING));
        };
        let in_one_of_many = |problem: Problem| problem.about(path, inputs.len());
        let pdf =
            pdf::look(engines, path, Depth::Whole, cancel, &mut on_page).map_err(in_one_of_many)?;
        // The new file keeps the protection of the first one. That of the others would be lost.
        if !pdf.may_change || i > 0 && !pdf.may_copy {
            return Err(in_one_of_many(Problem::Forbidden));
        }
        originals.push(pdf);
    }
    Ok(originals)
}

/// Lets qpdf put these pages into one new file. Returns what it had to say.
fn write(
    engines: &Engines,
    inputs: &[PathBuf],
    leaves: &[Leaf],
    to: &Path,
    cancel: &Cancel,
) -> Result<String, Problem> {
    let mut args: Vec<OsString> = Vec::new();
    // Titles and bookmarks come from the first file. qpdf calls it ".".
    args.push(sys::any_length(&inputs[0])?);
    args.push("--pages".into());
    for run in leaves.chunk_by(|a, b| a.file == b.file) {
        args.push(match run[0].file {
            0 => ".".into(),
            file => sys::any_length(&inputs[file])?,
        });
        args.push(in_short(run.iter().map(|leaf| leaf.page + 1)).into());
    }
    args.push("--".into());
    for turn in [90, 180, 270] {
        let turned = iter::zip(1.., leaves).filter(|(_, leaf)| leaf.turn % 360 == turn);
        let pages = in_short(turned.map(|(number, _)| number));
        if !pages.is_empty() {
            args.push(format!("--rotate=+{turn}:{pages}").into());
        }
    }
    args.push(sys::any_length(to)?);
    qpdf(engines, &args, cancel)
}

/// Starts qpdf to make a file. Returns what it had to complain about.
pub(crate) fn qpdf(
    engines: &Engines,
    args: &[OsString],
    cancel: &Cancel,
) -> Result<String, Problem> {
    ask_qpdf(engines, args, cancel).map(|said| said.log)
}

/// Starts qpdf and returns all that it wrote. A thousand pages need more room than Windows gives to
/// a command line, so the arguments are in a file, one in each line.
pub(crate) fn ask_qpdf(
    engines: &Engines,
    args: &[OsString],
    cancel: &Cancel,
) -> Result<Said, Problem> {
    let mut list = tempfile::Builder::new()
        .prefix("pages")
        .tempfile_in(engines.scratch())?;
    for arg in args {
        // Windows allows no line break in a name.
        let arg = arg.to_str().ok_or(Problem::Unsupported(
            "The name of this file has broken letters. Rename it first.",
        ))?;
        writeln!(list, "{arg}")?;
    }
    list.flush()?;
    // Closed, or qpdf cannot open it. The file goes away with `list`, after the run.
    let list = list.into_temp_path();
    let mut order = OsString::from("@");
    order.push(&list);
    engines
        .run(Engine::Qpdf)
        // A repaired original is a good one. What it said is in the log.
        .args(["--warning-exit-0"])
        .args([order])
        .read(cancel)
        .map_err(|error| Problem::from_run(error, Engine::Qpdf))
}

/// "1-3,7,5" for 1, 2, 3, 7, 5.
fn in_short(numbers: impl Iterator<Item = usize>) -> String {
    let numbers: Vec<_> = numbers.collect();
    let mut text = String::new();
    for run in numbers.chunk_by(|a, b| a + 1 == *b) {
        let comma = if text.is_empty() { "" } else { "," };
        // Writing into a String cannot fail.
        let _ = match run {
            [one] => write!(text, "{comma}{one}"),
            _ => write!(text, "{comma}{}-{}", run[0], run[run.len() - 1]),
        };
    }
    text
}

pub(crate) fn size_of_all(inputs: &[PathBuf]) -> u64 {
    let size = |path: &PathBuf| fs::metadata(path).map_or(0, |about| about.len());
    inputs.iter().map(size).sum()
}

/// "notes" for one file, "notes and 2 more" for three.
pub(crate) fn joined_name(first: &Path, count: usize) -> String {
    match count {
        ..=1 => stem(first),
        n => format!("{} and {} more", stem(first), n - 1),
    }
}

pub(crate) fn stem(path: &Path) -> String {
    path.file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

/// "1 page", "3 pages".
pub(crate) fn count(number: usize, what: &str) -> String {
    format!("{number} {what}{}", if number == 1 { "" } else { "s" })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_of_pages_is_written_in_short() {
        let short = |numbers: &[usize]| in_short(numbers.iter().copied());
        assert_eq!(short(&[1, 2, 3, 7, 5, 6]), "1-3,7,5-6");
        assert_eq!(short(&[3, 2, 1]), "3,2,1");
        assert_eq!(short(&[4, 4, 5]), "4,4-5");
        assert_eq!(short(&[]), "");
    }

    #[test]
    fn parts_cover_what_they_say() {
        let every = |size| Parts::Every(size).of(7).unwrap();
        assert_eq!(every(3), [(0, 2), (3, 5), (6, 6)]);
        assert_eq!(every(7), [(0, 6)]);
        assert_eq!(every(100), [(0, 6)]);
        for wrong in [
            Parts::Every(0),
            Parts::Ranges(vec![]),
            Parts::Ranges(vec![(2, 1)]),
            Parts::Ranges(vec![(0, 7)]),
        ] {
            assert!(wrong.of(7).is_err(), "{wrong:?}");
        }
        assert!(Parts::Every(1).of(0).is_err());
    }
}
