//! Turns the pages of a PDF into pictures. PDFium draws them, and ImageMagick opens each one to see
//! whether it shows the page.

use std::fs;
use std::path::{Path, PathBuf};

use image::{ImageFormat, ImageReader};

use crate::convert::{Done, Problem, Stage};
use crate::engines::{Engine, Engines};
use crate::formats::Format::{self, Jpg, Png};
use crate::output::{self, Output, check_space};
use crate::pages::{count, stem};
use crate::pdf::{self, Depth, Drawn, Line, Page, compared_at, from_pdfium, sketch_of};
use crate::pictures;
use crate::process::Cancel;
use crate::queue::{Lane, Task};

/// Looking at the PDF is quick. Drawing it is most of the work.
const LOOKING: f32 = 0.2;

#[derive(Debug, Clone)]
pub struct PagePictures {
    pub input: PathBuf,
    /// Which pages, from 0. Without it, all.
    pub pages: Option<Vec<usize>>,
    /// JPG or PNG.
    pub to: Format,
    /// Pixels for each inch of the page.
    pub dpi: u32,
    pub folder: PathBuf,
}

impl Task for PagePictures {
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
        if !matches!(self.to, Jpg | Png) {
            return Err(Problem::Unsupported("Pages can only become JPG or PNG."));
        }
        let mut on_page = |share| on_stage(Stage::Converting(share * LOOKING));
        let pdf = pdf::look(engines, &self.input, Depth::Whole, cancel, &mut on_page)?;
        if !pdf.may_copy {
            return Err(Problem::Forbidden);
        }
        let all = || (0..pdf.pages.len()).collect();
        let mut pages: Vec<usize> = self.pages.clone().unwrap_or_else(all);
        pages.sort_unstable();
        pages.dedup();
        match pages.last() {
            None => return Err(Problem::NoPages),
            Some(last) if *last >= pdf.pages.len() => return Err(Problem::NoSuchPage),
            _ => {}
        }

        let folder = &std::path::absolute(&self.folder)?;
        check_space(folder, self.room_for(&pdf.pages, &pages))?;
        let stem = stem(&self.input);
        let mut naming = |partial: &Path| on_stage(Stage::Naming(partial.to_owned()));
        let digits = pdf.pages.len().to_string().len();
        let name = |page: usize| format!(" page {:0digits$}", page + 1);
        let output = if let [only] = pages[..] {
            let stem = output::shorten(&stem, name(only).len() + 4) + &name(only);
            Output::announced(folder, &stem, self.to.extension(), &mut naming)?
        } else {
            Output::announced_folder(folder, &format!("{stem} as pictures"), &mut naming)?
        };
        let single = pages.len() == 1;

        // One picture is drawn elsewhere first, because PDFium only makes files that are new.
        let work = tempfile::Builder::new()
            .prefix("drawn")
            .tempdir_in(engines.scratch())?;
        let place = if single {
            work.path()
        } else {
            output.partial()
        };
        let mut drawn = Vec::new();
        for run in pages.chunk_by(|a, b| a + 1 == *b) {
            let done = drawn.len();
            let order = Order {
                pages: (run[0], run.len()),
                to: self.to,
                dpi: self.dpi,
                prefix: output::shorten(&stem, " page 12345.jpg".len()) + " page ",
            };
            let new = draw(engines, &self.input, &order, place, cancel, &mut |n| {
                let share = (done + n) as f32 / pages.len() as f32;
                on_stage(Stage::Converting(LOOKING + (1.0 - LOOKING) * share));
            })
            .map_err(|problem| problem.or_full_drive(folder))?;
            drawn.extend(new);
        }
        let mut made = Vec::new();
        for (page, drawn) in pages.iter().zip(drawn) {
            let mut path = place.join(&drawn.name);
            if single {
                fs::copy(&path, output.partial())
                    .map_err(|e| Problem::from(e).or_full_drive(folder))?;
                path = output.partial().to_owned();
            }
            made.push((path, drawn, &pdf.pages[*page]));
        }

        on_stage(Stage::Checking);
        for (path, drawn, page) in &made {
            self.check(engines, path, drawn, page, cancel)?;
        }
        let largest = made
            .iter()
            .map(|(_, drawn, _)| (drawn.width, drawn.height))
            .max();
        let (width, height) = largest.unwrap_or_default();
        Ok(Done {
            path: output.finish()?,
            proof: format!(
                "{} compared with the PDF. The largest is {width} × {height}.",
                count(made.len(), "picture")
            ),
            notes: Vec::new(),
            ..Done::default()
        })
    }
}

impl PagePictures {
    /// Safe for a page full of photos. Drawings need far less.
    fn room_for(&self, all: &[Page], pages: &[usize]) -> u64 {
        let dots = |page: &Page| page.width * page.height * (self.dpi * self.dpi) as f32 / 5184.0;
        let sum: f32 = pages.iter().map(|i| dots(&all[*i])).sum();
        let bytes_per_dot = if self.to == Jpg { 0.5 } else { 1.5 };
        (sum * bytes_per_dot) as u64
    }

    fn check(
        &self,
        engines: &Engines,
        path: &Path,
        drawn: &Drawn,
        page: &Page,
        cancel: &Cancel,
    ) -> Result<(), Problem> {
        let failed = |why: String| Problem::CheckFailed(why);
        let known = if self.to == Jpg {
            ImageFormat::Jpeg
        } else {
            ImageFormat::Png
        };
        let size = ImageReader::open(path).map(|mut reader| {
            reader.set_format(known);
            reader.into_dimensions()
        })?;
        let size = size.map_err(|e| failed(e.to_string()))?;
        if size != (drawn.width, drawn.height) {
            return Err(failed(format!("{} is {} x {}", drawn.name, size.0, size.1)));
        }
        let small = compared_at(page.width, page.height);
        let seen = pictures::draw(engines, path, self.to, small, cancel).map_err(|p| match p {
            Problem::Damaged(why) => failed(why),
            other => other,
        })?;
        pdf::alike(&sketch_of(&seen), &page.sketch)
            .map_err(|why| failed(format!("{} {why}", drawn.name)))
    }
}

/// Small pictures of some pages, to look at. `first` counts from 0. Each one is a JPG. They end where
/// the PDF ends, so `count` may be too large.
pub fn small(
    engines: &Engines,
    pdf: &Path,
    first: usize,
    count: usize,
    dpi: u32,
) -> Result<Vec<Vec<u8>>, Problem> {
    let work = tempfile::Builder::new()
        .prefix("small")
        .tempdir_in(engines.scratch())?;
    let order = Order {
        pages: (first, count),
        to: Jpg,
        dpi,
        prefix: String::new(),
    };
    let cancel = Cancel::default();
    let drawn = draw_some(engines, pdf, &order, work.path(), &cancel, &mut |_| {})?;
    let read = |page: &Drawn| Ok(fs::read(work.path().join(&page.name))?);
    drawn.iter().map(read).collect()
}

/// What `quintray-pages` shall draw.
pub(crate) struct Order {
    /// The first page from 0, and how many.
    pub pages: (usize, usize),
    pub to: Format,
    pub dpi: u32,
    /// Comes before the number of the page in the name of the file.
    pub prefix: String,
}

/// Lets PDFium draw some pages into a folder, and every one of them. `on_page` hears how many are ready.
pub(crate) fn draw(
    engines: &Engines,
    pdf: &Path,
    order: &Order,
    folder: &Path,
    cancel: &Cancel,
    on_page: &mut dyn FnMut(usize),
) -> Result<Vec<Drawn>, Problem> {
    let drawn = draw_some(engines, pdf, order, folder, cancel, on_page)?;
    if drawn.len() != order.pages.1 {
        return Err(Problem::Damaged("a page is missing".into()));
    }
    Ok(drawn)
}

/// The same, but it is no mistake to ask for more pages than there are.
fn draw_some(
    engines: &Engines,
    pdf: &Path,
    order: &Order,
    folder: &Path,
    cancel: &Cancel,
    on_page: &mut dyn FnMut(usize),
) -> Result<Vec<Drawn>, Problem> {
    let mut drawn = Vec::new();
    let mut trouble = None;
    let (first, count) = order.pages;
    engines
        .run(Engine::Pdfium)
        .args(["draw", order.to.extension()])
        .args([first.to_string(), count.to_string(), order.dpi.to_string()])
        .args([&order.prefix])
        .args([std::path::absolute(folder)?, std::path::absolute(pdf)?])
        .lines(cancel, |line| match serde_json::from_str(line) {
            Ok(Line::Drawn(new)) => {
                drawn.push(new);
                on_page(drawn.len());
            }
            Ok(Line::Damaged(why)) => trouble = Some(why),
            other => trouble = Some(format!("{other:?}")),
        })
        .map_err(from_pdfium)?;
    match trouble {
        Some(why) => Err(Problem::Damaged(why)),
        None => Ok(drawn),
    }
}
