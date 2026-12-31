//! Reads the words on scanned pages and photos. ImageMagick evens out the light and sets the page
//! straight, and Tesseract reads it and says how sure it is of each word.
//!
//! No program can tell whether a word was read correctly. So the words that Tesseract is not sure of
//! are marked, and nothing is called correct.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc;
use std::time::Duration;
use std::{fs, thread};

use crate::convert::{Done, Problem, Stage};
use crate::documents::{Document, recognise};
use crate::engines::{Engine, Engines};
use crate::formats::Format::{self, Png};
use crate::languages::{Chosen, choose};
use crate::output::Output;
use crate::pages::{count, joined_name};
use crate::pdf::{self, Depth};
use crate::pdf_pictures::{Order, draw};
use crate::pictures;
use crate::process::Cancel;
use crate::queue::{Lane, Task};
use crate::scan_pdf;

/// Tesseract needs one processor core and a few hundred megabytes for each page.
const AT_ONCE: usize = 3;
const LONGEST: Duration = Duration::from_secs(300);
/// What Tesseract was trained with.
const DPI: u32 = 300;
/// Of 100. On ten bad pages this marked 7 of 10 wrong words, and 1 of 8 correct ones.
const SURE: u8 = 80;
/// A page whose middle word is below this may lie upside down.
const DOUBTFUL: u8 = 70;
/// Fewer degrees than this do not disturb Tesseract.
const STRAIGHT: f32 = 0.3;
/// What follows a word in the file that Tesseract is not sure of.
const MARK: &str = "(?)";

#[derive(Debug, Clone)]
pub struct Scan {
    /// PDFs and photos, in the order of the pages.
    pub inputs: Vec<PathBuf>,
    /// Such as "eng" and "ben".
    pub languages: Vec<String>,
    /// Where a person puts more languages.
    pub own_languages: Option<PathBuf>,
    pub to: ScanTo,
    pub folder: PathBuf,
}

/// What a person gets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScanTo {
    /// The words, with a mark behind the unclear ones.
    Text,
    /// The scan as it is, with the words behind it to find and to copy.
    Pdf,
}

/// Everything that was read.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Reading {
    pub pages: Vec<ReadPage>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ReadPage {
    pub lines: Vec<ReadLine>,
    pub(crate) view: View,
}

/// How the page lay when Tesseract read it.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct View {
    /// By how many degrees it had been turned to the right.
    pub turned: f32,
    /// Width and height in pixels, before and after the turn.
    pub size: (u32, u32),
    pub size_read: (u32, u32),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReadLine {
    /// Something separates it from the line above.
    pub starts_paragraph: bool,
    pub words: Vec<Word>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Word {
    pub text: String,
    /// How sure Tesseract is, from 0 to 100.
    pub score: u8,
    /// In pixels of the straightened page: left, top, width, height.
    pub place: [u32; 4],
}

impl Word {
    pub fn unclear(&self) -> bool {
        self.score < SURE
    }
}

impl Task for Scan {
    fn inputs(&self) -> &[PathBuf] {
        &self.inputs
    }

    fn lane(&self) -> Lane {
        Lane::Scans
    }

    fn run(
        &self,
        engines: &Engines,
        cancel: &Cancel,
        on_stage: &mut dyn FnMut(Stage),
    ) -> Result<Done, Problem> {
        let first = self.inputs.first().ok_or(Problem::NoPages)?;
        let languages = choose(engines, self.own_languages.as_deref(), &self.languages)?;
        let sheets = sheets(engines, &self.inputs, cancel)?;
        let folder = &std::path::absolute(&self.folder)?;
        let name = joined_name(first, self.inputs.len());
        let (name, extension) = match self.to {
            ScanTo::Text => (name, "txt"),
            ScanTo::Pdf => (format!("{name} with text"), "pdf"),
        };
        let output = Output::announced(folder, &name, extension, &mut |partial| {
            on_stage(Stage::Naming(partial.to_owned()));
        })?;

        let read = |i: usize| {
            let sheet: &Sheet = &sheets[i];
            read_sheet(engines, sheet, &languages, cancel)
                .map_err(|problem| problem.about(sheet.file, self.inputs.len()))
        };
        let pages = side_by_side(sheets.len(), AT_ONCE, &read, &mut |ready| {
            on_stage(Stage::Converting(ready as f32 / sheets.len() as f32));
        })?;
        // From here on no engine runs that would notice it.
        if cancel.is_cancelled() {
            return Err(Problem::Cancelled);
        }
        let reading = Reading { pages };
        if reading.words().next().is_none() {
            return Err(Problem::NoWords);
        }
        let full = |problem: Problem| problem.or_full_drive(folder);
        let new = output.partial();
        match self.to {
            ScanTo::Text => {
                let text = reading.marked();
                fs::write(new, &text).map_err(|e| full(e.into()))?;
                on_stage(Stage::Checking);
                if fs::read(new)? != text.as_bytes() {
                    return Err(Problem::CheckFailed("the text on the drive differs".into()));
                }
            }
            ScanTo::Pdf => {
                let work = tempfile::Builder::new()
                    .prefix("words")
                    .tempdir_in(engines.scratch())?;
                let base = scan_pdf::base(engines, &self.inputs, work.path(), cancel)?;
                scan_pdf::write(engines, &base, &reading, new, work.path(), cancel)
                    .map_err(full)?;
                on_stage(Stage::Checking);
                scan_pdf::check(engines, &base, &reading, new, cancel).map_err(full)?;
            }
        }
        Ok(Done {
            path: output.finish()?,
            proof: reading.proof(self.to),
            notes: reading.notes(self.to),
            reading: Some(reading),
            ..Done::default()
        })
    }
}

impl Reading {
    fn words(&self) -> impl Iterator<Item = &Word> {
        let lines = self.pages.iter().flat_map(|page| &page.lines);
        lines.flat_map(|line| &line.words)
    }

    /// The text alone, to copy.
    pub fn plain(&self) -> String {
        self.text(false)
    }

    /// The text for the file. Every page has its number, and unclear words have a mark.
    pub fn marked(&self) -> String {
        self.text(true)
    }

    fn text(&self, marks: bool) -> String {
        let mut text = String::new();
        for (i, page) in self.pages.iter().enumerate() {
            if i > 0 {
                text += "\r\n";
            }
            if marks && self.pages.len() > 1 {
                // Writing into a String cannot fail.
                let _ = write!(text, "[page {}]\r\n\r\n", i + 1);
            }
            for (i, line) in page.lines.iter().enumerate() {
                if line.starts_paragraph && i > 0 {
                    text += "\r\n";
                }
                for (i, word) in line.words.iter().enumerate() {
                    text += if i > 0 { " " } else { "" };
                    text += &word.text;
                    text += if marks && word.unclear() { MARK } else { "" };
                }
                text += "\r\n";
            }
        }
        text
    }

    fn proof(&self, to: ScanTo) -> String {
        let all = self.words().count();
        let unclear = self.words().filter(|word| word.unclear()).count();
        let pages = count(self.pages.len(), "page");
        let read = match unclear {
            0 => format!(
                "{pages} read, {}. None of them is unclear.",
                count(all, "word")
            ),
            n => format!("{pages} read. {n} of {} unclear.", are(all)),
        };
        match to {
            ScanTo::Text => read,
            ScanTo::Pdf => format!("{read} Every page looks like the scan."),
        }
    }

    fn notes(&self, to: ScanTo) -> Vec<String> {
        let mut notes = Vec::new();
        let which = |wanted: &dyn Fn(&ReadPage) -> bool| {
            let pages = self.pages.iter().enumerate();
            let pages = pages.filter(|(_, page)| wanted(page));
            pages.map(|(i, _)| i + 1).collect::<Vec<_>>()
        };
        if to == ScanTo::Text && self.words().any(Word::unclear) {
            notes.push(format!(
                "Unclear words have a {MARK} behind them in the file."
            ));
        }
        if let Some(pages) = in_words(&which(&|page| page.lines.is_empty())) {
            notes.push(format!("Nothing was found on {pages}."));
        }
        if let Some(pages) = in_words(&which(&|page| {
            page.score() < DOUBTFUL && !page.lines.is_empty()
        })) {
            notes.push(format!(
                "Much is unclear on {pages}. A sharper photo helps."
            ));
        }
        notes.push("A word without a mark can be wrong too. Compare numbers and names.".into());
        notes
    }
}

/// "1 word is", "214 words are".
fn are(words: usize) -> String {
    let verb = if words == 1 { "is" } else { "are" };
    format!("{} {verb}", count(words, "word"))
}

/// "page 2", "pages 2, 5 and 7".
pub(crate) fn in_words(pages: &[usize]) -> Option<String> {
    let (last, others) = pages.split_last()?;
    if others.is_empty() {
        return Some(format!("page {last}"));
    }
    let others: Vec<_> = others.iter().map(ToString::to_string).collect();
    Some(format!("pages {} and {last}", others.join(", ")))
}

impl ReadPage {
    /// The score of the word in the middle, when all are sorted. A few smudges do not change it.
    pub(crate) fn score(&self) -> u8 {
        let mut scores: Vec<_> = self.words().map(|word| word.score).collect();
        scores.sort_unstable();
        scores.get(scores.len() / 2).copied().unwrap_or_default()
    }

    pub(crate) fn words(&self) -> impl Iterator<Item = &Word> {
        self.lines.iter().flat_map(|line| &line.words)
    }

    /// The words stand taller than they are long.
    fn lies_on_its_side(&self) -> bool {
        let long = self.words().filter(|word| word.text.chars().count() > 3);
        let (mut tall, mut wide) = (0, 0);
        for word in long {
            let [_, _, width, height] = word.place;
            *(if height > width { &mut tall } else { &mut wide }) += 1;
        }
        tall > wide
    }
}

/// One page to read.
struct Sheet<'a> {
    file: &'a Path,
    what: What,
}

enum What {
    /// From 0.
    PageOfPdf(usize),
    Photo(Format),
}

/// Opens every file to see how many pages there are.
fn sheets<'a>(
    engines: &Engines,
    inputs: &'a [PathBuf],
    cancel: &Cancel,
) -> Result<Vec<Sheet<'a>>, Problem> {
    let mut sheets = Vec::new();
    for file in inputs {
        let about = |problem: Problem| problem.about(file, inputs.len());
        match recognise(file).map_err(about)? {
            Document::Picture(format) => sheets.push(Sheet {
                file,
                what: What::Photo(format),
            }),
            Document::Office(_) => return Err(about(Problem::Unknown)),
            Document::Pdf => {
                let pdf = pdf::look(engines, file, Depth::Glance, cancel, &mut |_| {});
                let pdf = pdf.map_err(about)?;
                if !pdf.may_copy {
                    return Err(about(Problem::Forbidden));
                }
                sheets.extend((0..pdf.count as usize).map(|page| Sheet {
                    file,
                    what: What::PageOfPdf(page),
                }));
            }
        }
    }
    Ok(sheets)
}

/// Does `count` pieces of work, a few at a time, and returns the results in order. After a failure
/// no new piece starts.
fn side_by_side<T: Send>(
    count: usize,
    at_once: usize,
    work: &(dyn Fn(usize) -> Result<T, Problem> + Sync),
    on_ready: &mut dyn FnMut(usize),
) -> Result<Vec<T>, Problem> {
    let (next, stop) = (AtomicUsize::new(0), AtomicBool::new(false));
    let (send, heard) = mpsc::channel();
    let mut results: Vec<Option<T>> = (0..count).map(|_| None).collect();
    let mut trouble = None;
    thread::scope(|scope| {
        for _ in 0..at_once.min(count) {
            let send = send.clone();
            scope.spawn(|| {
                let send = send;
                while !stop.load(Ordering::Relaxed) {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    if i >= count {
                        break;
                    }
                    let result = work(i);
                    if result.is_err() {
                        stop.store(true, Ordering::Relaxed);
                    }
                    if send.send((i, result)).is_err() {
                        break;
                    }
                }
            });
        }
        // The loop below ends when nobody is left who could send.
        drop(send);
        let mut ready = 0;
        for (i, result) in heard {
            match result {
                Ok(result) => {
                    results[i] = Some(result);
                    ready += 1;
                    on_ready(ready);
                }
                Err(problem) => trouble = trouble.take().or(Some(problem)),
            }
        }
    });
    match trouble {
        Some(problem) => Err(problem),
        None => Ok(results.into_iter().flatten().collect()),
    }
}

/// Reads one photo, or one page of a PDF, counted from 0.
pub(crate) fn read_page(
    engines: &Engines,
    file: &Path,
    page: Option<usize>,
    languages: &[String],
    own_languages: Option<&Path>,
    cancel: &Cancel,
) -> Result<ReadPage, Problem> {
    let what = match page {
        Some(page) => What::PageOfPdf(page),
        None => match recognise(file)? {
            Document::Picture(format) => What::Photo(format),
            _ => return Err(Problem::Unknown),
        },
    };
    let languages = choose(engines, own_languages, languages)?;
    read_sheet(engines, &Sheet { file, what }, &languages, cancel)
}

fn read_sheet(
    engines: &Engines,
    sheet: &Sheet,
    languages: &Chosen,
    cancel: &Cancel,
) -> Result<ReadPage, Problem> {
    let work = tempfile::Builder::new()
        .prefix("sheet")
        .tempdir_in(engines.scratch())?;
    let (picture, format) = match sheet.what {
        What::Photo(format) => (sheet.file.to_owned(), format),
        What::PageOfPdf(page) => {
            let order = Order {
                pages: (page, 1),
                to: Png,
                dpi: DPI,
                prefix: "page ".into(),
            };
            let drawn = draw(
                engines,
                sheet.file,
                &order,
                work.path(),
                cancel,
                &mut |_| {},
            )?;
            let drawn = drawn.first().ok_or(Problem::NoSuchPage)?;
            (work.path().join(&drawn.name), Png)
        }
    };
    let even = work.path().join("even.png");
    pictures::even_light(engines, &picture, format, &even, cancel)?;
    let skew = pictures::skew(engines, &even, cancel)?;

    let read = |turn: u16| -> Result<ReadPage, Problem> {
        let turned = work.path().join(format!("turned {turn}.png"));
        let degrees = f32::from(turn) + skew;
        // Turning blurs the letters a little, so a page that is nearly straight stays as it is.
        let (page, degrees) = if degrees.abs() < STRAIGHT {
            (&even, 0.0)
        } else {
            pictures::turn(engines, &even, degrees, &turned, cancel)?;
            (&turned, degrees)
        };
        let mut read = words_on(engines, page, languages, cancel)?;
        read.view = View {
            turned: degrees,
            size: size_of(&even)?,
            size_read: size_of(page)?,
        };
        Ok(read)
    };
    let mut turn = 0;
    let mut best = read(turn)?;
    if best.lies_on_its_side() {
        turn = 90;
        best = read(turn)?;
    }
    if best.score() < DOUBTFUL && !best.lines.is_empty() {
        let other = read(turn + 180)?;
        if other.score() > best.score() {
            best = other;
        }
    }
    Ok(best)
}

fn size_of(picture: &Path) -> Result<(u32, u32), Problem> {
    image::image_dimensions(picture).map_err(|e| Problem::Damaged(e.to_string()))
}

/// Tesseract could also fetch a picture from the internet if its name were an address. So it never
/// gets a name: the picture comes through its standard input.
fn words_on(
    engines: &Engines,
    picture: &Path,
    languages: &Chosen,
    cancel: &Cancel,
) -> Result<ReadPage, Problem> {
    let said = engines
        .run(Engine::Tesseract)
        // Several pages are read at once already.
        .env("OMP_THREAD_LIMIT", "1")
        .args(["-", "-", "--tessdata-dir"])
        .args([&languages.folder])
        .args(["-l", &languages.names, "--psm", "3"])
        .args(["-c", "tessedit_create_tsv=1"])
        .input(picture)
        // It says everything at the end. No honest page takes so long.
        .longest_silence(LONGEST)
        .read(cancel)
        .map_err(|error| Problem::from_run(error, Engine::Tesseract))?;
    page_from(&String::from_utf8_lossy(&said.stdout))
        .ok_or(Problem::Refused(Engine::Tesseract, said.log))
}

/// Reads the table that Tesseract writes: a row for each block, paragraph, line and word.
fn page_from(table: &str) -> Option<ReadPage> {
    const WORD: &str = "5";
    let mut rows = table.lines();
    if !rows.next()?.starts_with("level\t") {
        return None;
    }
    let mut page = ReadPage::default();
    let mut last = None;
    for row in rows {
        let cells: Vec<_> = row.trim_end_matches('\r').splitn(12, '\t').collect();
        let [
            level,
            _,
            block,
            paragraph,
            line,
            _,
            left,
            top,
            width,
            height,
            score,
            text,
        ] = cells[..]
        else {
            return None;
        };
        if level != WORD || text.trim().is_empty() {
            continue;
        }
        let here = (block, paragraph, line);
        if last != Some(here) {
            let same_paragraph = last.is_some_and(|(b, p, _)| (b, p) == (block, paragraph));
            page.lines.push(ReadLine {
                starts_paragraph: !same_paragraph,
                words: Vec::new(),
            });
            last = Some(here);
        }
        let number = |cell: &str| cell.parse().ok();
        page.lines.last_mut()?.words.push(Word {
            text: text.trim().to_owned(),
            score: score.parse::<f32>().ok()?.clamp(0.0, 100.0) as u8,
            place: [number(left)?, number(top)?, number(width)?, number(height)?],
        });
    }
    Some(page)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: &str = "level\tpage_num\tblock_num\tpar_num\tline_num\tword_num\tleft\ttop\twidth\theight\tconf\ttext\r\n";

    #[test]
    fn the_table_becomes_lines_and_paragraphs() {
        let table = HEAD.to_owned()
            + "1\t1\t0\t0\t0\t0\t0\t0\t800\t600\t-1\t\r\n\
               5\t1\t1\t1\t1\t1\t10\t20\t30\t12\t96.3\tEvery\r\n\
               5\t1\t1\t1\t1\t2\t50\t20\t30\t12\t41.9\ttrce\r\n\
               5\t1\t1\t1\t2\t1\t10\t40\t30\t12\t90\thas\r\n\
               5\t1\t1\t2\t1\t1\t10\t80\t30\t12\t95\t \r\n\
               5\t1\t1\t2\t1\t2\t10\t80\t30\t12\t95\tপাতা\r\n";
        let page = page_from(&table).unwrap();
        assert_eq!(page.lines[0].words[1].place, [50, 20, 30, 12]);
        let reading = Reading { pages: vec![page] };
        assert_eq!(reading.plain(), "Every trce\r\nhas\r\n\r\nপাতা\r\n");
        assert_eq!(reading.marked(), "Every trce(?)\r\nhas\r\n\r\nপাতা\r\n");
        assert_eq!(
            reading.proof(ScanTo::Text),
            "1 page read. 1 of 4 words are unclear."
        );
    }

    #[test]
    fn an_answer_that_is_no_table_is_refused() {
        for answer in ["", "hello", &(HEAD.to_owned() + "5\t1\n")] {
            assert_eq!(page_from(answer), None);
        }
        assert_eq!(page_from(HEAD), Some(ReadPage::default()));
    }

    #[test]
    fn pages_are_named_in_words() {
        assert_eq!(in_words(&[]), None);
        assert_eq!(in_words(&[2]).unwrap(), "page 2");
        assert_eq!(in_words(&[2, 5, 7]).unwrap(), "pages 2, 5 and 7");
    }

    #[test]
    fn three_pages_are_read_at_once_and_never_more() {
        let (now, most) = (AtomicUsize::new(0), AtomicUsize::new(0));
        let work = |i: usize| {
            most.fetch_max(now.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
            // The first ones take longest, and the order must not suffer.
            thread::sleep(Duration::from_millis(60 - 5 * i as u64));
            now.fetch_sub(1, Ordering::SeqCst);
            Ok(i)
        };
        let mut heard = Vec::new();
        let results = side_by_side(10, AT_ONCE, &work, &mut |n| heard.push(n)).unwrap();
        assert_eq!(results, (0..10).collect::<Vec<_>>());
        assert_eq!(heard, (1..=10).collect::<Vec<_>>());
        assert_eq!(most.into_inner(), 3);
    }

    #[test]
    fn after_a_failure_nothing_new_starts() {
        let started = AtomicUsize::new(0);
        let work = |i: usize| {
            started.fetch_add(1, Ordering::SeqCst);
            thread::sleep(Duration::from_millis(10));
            if i == 1 {
                Err(Problem::NoWords)
            } else {
                Ok(())
            }
        };
        let result = side_by_side(100, AT_ONCE, &work, &mut |_| {});
        assert!(matches!(result, Err(Problem::NoWords)));
        assert!(started.into_inner() < 10);
    }
}
