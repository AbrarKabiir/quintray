//! Turns a PDF into a Word document. Microsoft Word does it, and it has to guess: a PDF knows where
//! each letter stands, but not what is a paragraph, a table or a heading.
//!
//! So the result is never called correct. Word opens the new document once more and prints it, and
//! Quintray compares that with the PDF, page by page, and says where to look.

use std::fs;
use std::path::PathBuf;

use super::file::{Contents, Found, is_simple, read};
use super::to_pdf::{in_work, run_office, work_folder};
use super::{App, Office};
use crate::convert::{Done, Problem, Stage};
use crate::documents::{Document, recognise};
use crate::engines::Engines;
use crate::output::{Output, check_space};
use crate::pages::{count, stem};
use crate::pdf::{self, Depth, Page, Pdf};
use crate::process::Cancel;
use crate::queue::{Lane, Task};
use crate::scan::in_words;

/// With fewer of its words than this, the document is not of this PDF.
const SAME_FILE: f64 = 0.5;
/// A page with fewer of its words than this is named.
const KEPT: f64 = 0.98;
/// How far the colours of two pages may be apart on average, of 255. Word moves lines by a few
/// points, which gives 1 to 4. A table that has fallen apart gives more than 8.
const LOOKS_ALIKE: f32 = 6.0;

#[derive(Debug, Clone)]
pub struct ToWord {
    pub input: PathBuf,
    /// The person has read that Word may connect to Microsoft by itself, and said yes.
    pub microsoft: bool,
    pub folder: PathBuf,
}

/// What became of the PDF.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    pub pages: (usize, usize),
    /// In the PDF, and how many of them are in the document.
    pub words: (usize, usize),
    pub pictures: (usize, usize),
    /// Only in the document. In a PDF a table is just lines and letters.
    pub tables: usize,
    /// Pages of the PDF to compare, from 1, and why.
    pub look_at: Vec<(usize, Why)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Why {
    /// So many words of this page are not in the document, and the first few of them.
    WordsMissing(usize, Vec<String>),
    /// The words are there, but it looks different.
    LooksDifferent,
}

impl Task for ToWord {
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
        if recognise(&self.input)? != Document::Pdf {
            return Err(Problem::Unknown);
        }
        let mut on_page = |share| on_stage(Stage::Converting(share * 0.2));
        let original = pdf::look(engines, &self.input, Depth::Whole, cancel, &mut on_page)?;
        if !original.may_copy {
            return Err(Problem::Forbidden);
        }
        if original.is_scan() {
            return Err(Problem::IsScan);
        }
        allowed(&engines.office(), self.microsoft)?;

        let folder = &std::path::absolute(&self.folder)?;
        let size = fs::metadata(&self.input).map_err(Problem::Input)?.len();
        // A document with pictures can be a few times as large as the PDF.
        check_space(folder, size * 3)?;
        let output = Output::announced(folder, &stem(&self.input), "docx", &mut |partial| {
            on_stage(Stage::Naming(partial.to_owned()));
        })?;
        // Word cannot say how far it is.
        on_stage(Stage::Converting(0.3));
        let work = work_folder(engines)?;
        let (copy, new) = (in_work(&work, "pdf"), in_work(&work, "docx"));
        let printed = work.path().join("printed.pdf");
        // Read and written, not copied by Windows: that would keep the mark of files from the
        // internet, and Word would open it in a window with a question.
        fs::write(&copy, fs::read(&self.input).map_err(Problem::Input)?)?;
        let order = ["to-word"];
        run_office(engines, App::Word, &order, &[&copy, &new, &printed], cancel)?;
        on_stage(Stage::Converting(0.9));
        fs::copy(&new, output.partial()).map_err(|e| Problem::from(e).or_full_drive(folder))?;

        on_stage(Stage::Checking);
        // What is on the drive now, and not what Word says about it.
        let failed = |problem: Problem| Problem::CheckFailed(problem.to_string());
        if recognise(output.partial()).map_err(failed)? != Document::Office(App::Word) {
            return Err(Problem::CheckFailed("not a Word document".into()));
        }
        let made = read(output.partial(), App::Word).map_err(failed)?;
        let printed = pdf::look(engines, &printed, Depth::Whole, cancel, &mut |_| {});
        let printed = printed.map_err(|problem| match problem {
            Problem::Cancelled => problem,
            other => failed(other),
        })?;
        let report = Report::new(&original, &made, &printed);
        report.good_enough()?;
        Ok(Done {
            path: output.finish()?,
            proof: report.proof(),
            notes: report.notes(),
            report: Some(report),
            ..Done::default()
        })
    }
}

/// Only Word can do this. LibreOffice opens a PDF as a drawing.
fn allowed(office: &Office, yes: bool) -> Result<(), Problem> {
    match (&office.word, yes) {
        (Some(_), true) => Ok(()),
        (Some(_), false) => Err(Problem::AskFirst(App::Word)),
        (None, _) => Err(Problem::NeedsOffice {
            app: App::Word,
            or_libre: false,
        }),
    }
}

impl Report {
    fn new(original: &Pdf, made: &Contents, printed: &Pdf) -> Self {
        let mut report = Report {
            pages: (original.pages.len(), printed.pages.len()),
            tables: made.tables,
            ..Report::default()
        };
        let pictures: u32 = original.pages.iter().map(|page| page.pictures).sum();
        report.pictures = (pictures as usize, made.pictures);
        let same_pages = report.pages.0 == report.pages.1;
        for (i, page) in original.pages.iter().enumerate() {
            let found = Found::count_all(&page.text, &made.text);
            report.words.0 += found.words;
            report.words.1 += found.found;
            if found.share() < KEPT {
                let missing = found.words - found.found;
                report
                    .look_at
                    .push((i + 1, Why::WordsMissing(missing, found.missing)));
            } else if same_pages && apart(page, &printed.pages[i]) > LOOKS_ALIKE {
                report.look_at.push((i + 1, Why::LooksDifferent));
            }
        }
        report
    }

    fn good_enough(&self) -> Result<(), Problem> {
        if self.share() >= SAME_FILE {
            return Ok(());
        }
        if self.mixes_letters() {
            return Err(Problem::MixedUp);
        }
        let (all, kept) = self.words;
        Err(Problem::CheckFailed(format!("only {kept} of {all} words")))
    }

    /// Whether words in scripts such as Bangla are missing. A PDF stores the shapes of their letters
    /// in the order of the ink, and Word does not put them back.
    fn mixes_letters(&self) -> bool {
        self.look_at.iter().any(|(_, why)| match why {
            Why::WordsMissing(_, words) => words.iter().any(|word| !word.chars().all(is_simple)),
            Why::LooksDifferent => false,
        })
    }

    /// How much of the text is in the document, from 0 to 1.
    pub fn share(&self) -> f64 {
        match self.words {
            (0, _) => 1.0,
            (all, kept) => kept as f64 / all as f64,
        }
    }

    fn proof(&self) -> String {
        let ((pages, new_pages), (words, kept)) = (self.pages, self.words);
        format!(
            "{} in the PDF, {new_pages} in Word. {kept} of {} kept.",
            count(pages, "page"),
            count(words, "word")
        )
    }

    fn notes(&self) -> Vec<String> {
        let mut notes = Vec::new();
        let pages = |wanted: &dyn Fn(&Why) -> bool| {
            let pages = self.look_at.iter().filter(|(_, why)| wanted(why));
            in_words(&pages.map(|(page, _)| *page).collect::<Vec<_>>())
        };
        if let Some(pages) = pages(&|why| matches!(why, Why::WordsMissing(..))) {
            notes.push(format!("Words are missing or changed on {pages}."));
        }
        if self.mixes_letters() {
            notes.push(
                "Word often mixes up the letters of Bangla. Reading the PDF like a scan can be better."
                    .into(),
            );
        }
        if let Some(pages) = pages(&|why| *why == Why::LooksDifferent) {
            notes.push(format!("It looks different on {pages}."));
        }
        if self.pages.0 != self.pages.1 {
            notes.push("The pages end in other places than in the PDF.".into());
        }
        let (all, kept) = self.pictures;
        if kept < all {
            let gone = count(all - kept, "picture");
            notes.push(format!(
                "{gone} of the PDF may be missing, or joined with others."
            ));
        }
        notes.push(
            "Word had to guess what is a paragraph and what is a table. Read it once.".into(),
        );
        notes
    }
}

/// How far two pages are apart on average, of 255.
fn apart(one: &Page, other: &Page) -> f32 {
    let differences = one.sketch.iter().zip(&other.sketch);
    let sum: u32 = differences.map(|(a, b)| u32::from(a.abs_diff(*b))).sum();
    sum as f32 / one.sketch.len().max(1) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(text: &str, colour: u8) -> Page {
        Page {
            width: 595.0,
            height: 842.0,
            turn: 0,
            text: text.into(),
            pictures: 1,
            covered: 0.1,
            sketch: vec![colour; 32 * 32 * 3],
        }
    }

    fn pdf(pages: Vec<Page>) -> Pdf {
        Pdf {
            count: pages.len() as u32,
            signed: false,
            may_change: true,
            may_copy: true,
            pages,
        }
    }

    #[test]
    fn the_report_names_the_pages_to_look_at() {
        let texts = ["one two three four", "আমার খাতা five six", "seven eight nine"];
        let original = pdf(texts.map(|text| page(text, 250)).into());
        let made = Contents {
            text: "one two three four খাতা five six seven eight nine".into(),
            pictures: 2,
            tables: 1,
            slides: None,
        };
        let mut pages = original.pages.clone();
        pages[2].sketch.fill(200);
        let report = Report::new(&original, &made, &pdf(pages));
        assert_eq!(report.words, (11, 10));
        assert_eq!(report.pictures, (3, 2));
        assert_eq!(
            report.look_at,
            [
                (2, Why::WordsMissing(1, vec!["আমার".into()])),
                (3, Why::LooksDifferent)
            ]
        );
        assert_eq!(
            report.proof(),
            "3 pages in the PDF, 3 in Word. 10 of 11 words kept."
        );
        let notes = report.notes();
        assert_eq!(notes[0], "Words are missing or changed on page 2.");
        assert!(notes[1].starts_with("Word often mixes up"), "{notes:?}");
        assert_eq!(notes[2], "It looks different on page 3.");
        assert_eq!(
            notes[3],
            "1 picture of the PDF may be missing, or joined with others."
        );
        assert_eq!(notes.len(), 5);

        // With another number of pages they cannot be compared one by one.
        let report = Report::new(&original, &made, &pdf(vec![page("", 0)]));
        assert_eq!(report.look_at.len(), 1);
        assert!(report.notes()[2].starts_with("The pages end in other places"));
    }

    #[test]
    fn a_document_without_the_words_is_refused_with_the_right_advice() {
        let refused = |original: &str, made: &str| {
            let made = Contents {
                text: made.into(),
                ..Contents::default()
            };
            let original = pdf(vec![page(original, 0)]);
            Report::new(&original, &made, &original).good_enough()
        };
        assert!(refused("one two three four", "one two three").is_ok());
        assert!(matches!(
            refused("one two three four", "something else"),
            Err(Problem::CheckFailed(_))
        ));
        let mixed = refused("আমার খাতা কোথায়।", "আ মরা খ তাা কায়োথ").unwrap_err();
        assert!(matches!(mixed, Problem::MixedUp), "{mixed:?}");
    }
}
