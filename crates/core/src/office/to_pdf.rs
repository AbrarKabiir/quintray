//! Turns a file of Word, Excel or PowerPoint into a PDF. The Office on this PC does it, or
//! LibreOffice, and Quintray looks for the words of the original in the PDF.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::driver::{self, Line};
use super::file::{Contents, Found, check_size, read, safe_copy};
use super::{App, Office, notes};
use tempfile::TempDir;

use crate::convert::{Done, Problem, Stage};
use crate::documents::{Document, recognise};
use crate::engines::{Engine, Engines};
use crate::output::{Output, check_space};
use crate::pages::{count, stem};
use crate::pdf::{self, Depth, Pdf};
use crate::process::{Cancel, RunError};
use crate::queue::{Lane, Task};

/// Below this share of its words, a PDF is not of this file.
const SAME_FILE: f64 = 0.5;
/// From here on nothing is worth a remark. Page numbers and dates may differ.
const COMPLETE: f64 = 0.98;
/// `quintray-office` watches Office itself and gives up earlier.
const LONGEST: Duration = Duration::from_secs(60 * 60);

#[derive(Debug, Clone)]
pub struct OfficePdf {
    pub input: PathBuf,
    /// The person has read that Microsoft Office may connect to Microsoft by itself, and said yes.
    pub microsoft: bool,
    pub folder: PathBuf,
}

impl Task for OfficePdf {
    fn inputs(&self) -> &[PathBuf] {
        std::slice::from_ref(&self.input)
    }

    fn lane(&self) -> Lane {
        Lane::Office
    }

    fn run(
        &self,
        engines: &Engines,
        cancel: &Cancel,
        on_stage: &mut dyn FnMut(Stage),
    ) -> Result<Done, Problem> {
        let Document::Office(app) = recognise(&self.input)? else {
            return Err(Problem::Unknown);
        };
        let maker = Maker::choose(&engines.office(), app, self.microsoft)?;
        check_size(&self.input)?;
        let original = read(&self.input, app)?;
        let folder = &std::path::absolute(&self.folder)?;
        // Office keeps the pictures, and rarely makes the file larger.
        let size = fs::metadata(&self.input).map_err(Problem::Input)?.len();
        check_space(folder, size)?;
        let output = Output::announced(folder, &stem(&self.input), "pdf", &mut |partial| {
            on_stage(Stage::Naming(partial.to_owned()));
        })?;

        // Office cannot say how far it is.
        on_stage(Stage::Converting(0.1));
        let work = work_folder(engines)?;
        let copy = in_work(&work, extension(app));
        let cut = safe_copy(&self.input, &copy)?;
        let new = in_work(&work, "pdf");
        let pages = match maker {
            Maker::Microsoft(app) => {
                let order = ["to-pdf", order(app)];
                run_office(engines, app, &order, &[&copy, &new], cancel)?
            }
            Maker::Libre => {
                run_libre(engines, work.path(), &copy, cancel)?;
                None
            }
        };
        on_stage(Stage::Converting(0.8));
        fs::copy(&new, output.partial()).map_err(|e| Problem::from(e).or_full_drive(folder))?;

        on_stage(Stage::Checking);
        let hoped = pages.or(original.slides.map(|n| n as u32));
        let checked = check(engines, output.partial(), &original, hoped, cancel)
            .map_err(|problem| problem.or_full_drive(folder))?;
        Ok(Done {
            path: output.finish()?,
            proof: checked.proof,
            notes: notes(&checked.found, cut, maker),
            ..Done::default()
        })
    }
}

/// Who makes the PDF.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Maker {
    Microsoft(App),
    Libre,
}

impl Maker {
    /// The program that the file was written with knows it best.
    fn choose(office: &Office, app: App, allowed: bool) -> Result<Self, Problem> {
        match (office.microsoft(app), &office.libre) {
            (Some(_), _) if allowed => Ok(Maker::Microsoft(app)),
            (_, Some(_)) => Ok(Maker::Libre),
            (Some(_), None) => Err(Problem::AskFirst(app)),
            (None, None) => Err(Problem::NeedsOffice {
                app,
                or_libre: true,
            }),
        }
    }
}

fn order(app: App) -> &'static str {
    match app {
        App::Word => "word",
        App::Excel => "excel",
        App::PowerPoint => "powerpoint",
    }
}

fn extension(app: App) -> &'static str {
    match app {
        App::Word => "docx",
        App::Excel => "xlsx",
        App::PowerPoint => "pptx",
    }
}

/// A folder for one job of Office. Its name is not used twice, because Office remembers files that
/// it had trouble with.
pub(crate) fn work_folder(engines: &Engines) -> Result<TempDir, Problem> {
    let mut folder = tempfile::Builder::new();
    Ok(folder.prefix(notes::NAME).tempdir_in(engines.scratch())?)
}

/// A file in it with the same name, by which its traces are found (`notes.rs`).
pub(crate) fn in_work(work: &TempDir, extension: &str) -> PathBuf {
    let name = work.path().file_name().unwrap_or_default();
    work.path().join(name).with_extension(extension)
}

/// Lets Office make `files[1]` out of `files[0]`, and perhaps more. Returns the number of pages, if
/// Office says it.
pub(crate) fn run_office(
    engines: &Engines,
    app: App,
    order: &[&str],
    files: &[&Path],
    cancel: &Cancel,
) -> Result<Option<u32>, Problem> {
    let (mut pages, mut saved) = (None, false);
    let said = engines
        .run(Engine::Office(app))
        .args(order)
        .args(files.iter().copied())
        .patience(LONGEST)
        .ends_itself()
        .lines(cancel, |line| match serde_json::from_str(line) {
            Ok(Line::Pages(number)) => pages = Some(number),
            Ok(Line::Saved) => saved = true,
            Ok(Line::Process(_)) | Err(_) => {}
        });
    let log = said.map_err(|error| match error {
        RunError::Failed {
            code: Some(code), ..
        } if code == i32::from(driver::IN_USE) => Problem::InUse(app),
        RunError::Failed {
            code: Some(code), ..
        } if code == i32::from(driver::STUCK) => Problem::Stuck(Engine::Office(app)),
        RunError::Failed {
            code: Some(code), ..
        } if code == i32::from(driver::NO_OFFICE) => Problem::EngineMissing(Engine::Office(app)),
        // The file was read before, so it is fine. Office does not like it all the same.
        RunError::Failed { log, .. } => Problem::Refused(Engine::Office(app), log),
        other => Problem::from_run(other, Engine::Office(app)),
    })?;
    if !saved || files.iter().any(|file| !file.is_file()) {
        return Err(Problem::Refused(Engine::Office(app), log));
    }
    Ok(pages)
}

/// LibreOffice names the new file itself, after the old one.
fn run_libre(engines: &Engines, work: &Path, input: &Path, cancel: &Cancel) -> Result<(), Problem> {
    // Its own settings, so that it neither needs nor changes those of the person, and works while
    // the person has LibreOffice open.
    let settings = work.join("settings").to_string_lossy().replace('\\', "/");
    let settings = settings
        .replace('%', "%25")
        .replace(' ', "%20")
        .replace('#', "%23");
    let run = || {
        engines
            .run(Engine::LibreOffice)
            .args([format!("-env:UserInstallation=file:///{settings}")])
            .args(["--headless", "--norestore", "--nologo", "--nodefault"])
            .args(["--convert-to", "pdf", "--outdir"])
            .args([work, input])
            .finish(cancel)
    };
    // The first start with new settings only writes them down, and asks for a second one.
    let said = match run() {
        Err(RunError::Failed { code: Some(81), .. }) => run(),
        other => other,
    };
    let log = said.map_err(|error| match error {
        RunError::Failed { log, .. } => Problem::Refused(Engine::LibreOffice, log),
        other => Problem::from_run(other, Engine::LibreOffice),
    })?;
    // It reports success for a file that it could not open.
    if input.with_extension("pdf").is_file() {
        Ok(())
    } else {
        Err(Problem::Refused(Engine::LibreOffice, log))
    }
}

struct Checked {
    found: Found,
    proof: String,
}

fn check(
    engines: &Engines,
    new: &Path,
    original: &Contents,
    pages: Option<u32>,
    cancel: &Cancel,
) -> Result<Checked, Problem> {
    let failed = |why: String| Problem::CheckFailed(why);
    let pdf = pdf::look(engines, new, Depth::Whole, cancel, &mut |_| {});
    let pdf: Pdf = pdf.map_err(|problem| match problem {
        Problem::Damaged(why) => failed(why),
        Problem::Empty | Problem::Unknown | Problem::Password => failed(problem.to_string()),
        other => other,
    })?;
    if let Some(pages) = pages.filter(|pages| *pages != pdf.count) {
        return Err(failed(format!("{} pages and not {pages}", pdf.count)));
    }
    let text: Vec<_> = pdf.pages.iter().map(|page| page.text.as_str()).collect();
    let found = Found::count(&original.text, &text.join("\n"));
    if found.share() < SAME_FILE {
        return Err(failed(format!(
            "only {} of {} words",
            found.found, found.words
        )));
    }
    let same = match (pages, original.slides) {
        (Some(_), Some(_)) => ", as many as slides",
        (Some(_), None) => ", as many as in Office",
        _ => "",
    };
    let words = match found.words {
        0 => String::new(),
        all => format!(" {} of {} found in it.", found.found, count(all, "word")),
    };
    Ok(Checked {
        proof: format!("{}{same}.{words}", count(pdf.pages.len(), "page")),
        found,
    })
}

fn notes(found: &Found, cut: usize, maker: Maker) -> Vec<String> {
    let mut notes = Vec::new();
    if found.share() < COMPLETE {
        let gone = found.words - found.found;
        notes.push(format!(
            "{} of the original could not be found in the PDF. Compare the two.",
            count(gone, "word")
        ));
    }
    if found.other_scripts > 0 {
        notes.push(format!(
            "{} in scripts such as Bangla could not be looked up. Look at them yourself.",
            count(found.other_scripts, "word")
        ));
    }
    if cut > 0 {
        notes.push(format!(
            "{} from the internet or another place was left out.",
            count(cut, "part")
        ));
    }
    if maker == Maker::Libre {
        notes.push("LibreOffice made this. Lines and pages can end in other places than in Microsoft Office.".into());
    }
    notes
}
