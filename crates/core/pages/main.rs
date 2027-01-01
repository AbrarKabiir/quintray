//! `quintray-pages`: the only program that lets PDFium touch a PDF.
//!
//! PDFium is a large library in C++, and a PDF can come from anywhere. If one makes it crash, only
//! this small program ends, and Quintray says that the file is damaged (ADR 14). It reads a file and
//! answers with one line of JSON for each thing it found, see `quintray_core::pdf::Line`. For the search
//! it reads other files too, see `quintray_core::find::read`.

use std::cell::OnceCell;
use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::{env, error};

use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use pdfium_render::prelude::*;
use quintray_core::find::index::{Piece, Place};
use quintray_core::find::read::{self, Order, Reply, Skip};
use quintray_core::find::see::Letters;
use quintray_core::find::words::is_garbled;
use quintray_core::pdf::{
    About, Drawn, FEW_LETTERS, Line, NO_LIBRARY, Page, compared_at, library_version, sketch_of,
};
use serde::Serialize;

type Any<T> = Result<T, Box<dyn error::Error>>;

fn main() -> ExitCode {
    quintray_core::process::crash_in_private();
    let args: Vec<OsString> = env::args_os().skip(1).collect();
    let library = PathBuf::from(env::var_os("QUINTRAY_PDFIUM").unwrap_or_default());
    let pdfium = match Pdfium::bind_to_library(&library) {
        Ok(library) => Pdfium::new(library),
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(NO_LIBRARY);
        }
    };
    let said = if args.first().is_some_and(|arg| arg == "--version") {
        library_version(&library)
            .map(|version| println!("{version}"))
            .map_err(Into::into)
    } else {
        run(&pdfium, &args)
    };
    match said {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn run(pdfium: &Pdfium, args: &[OsString]) -> Any<()> {
    let words: Vec<_> = args.iter().map(|arg| arg.to_string_lossy()).collect();
    let words: Vec<_> = words.iter().map(AsRef::as_ref).collect();
    match words.as_slice() {
        // `look sketch 0 <file>`: draw every page too, and look at all pages.
        ["look", how, most, _] => look(pdfium, &args[3], *how == "sketch", most.parse()?),
        // `draw jpg 0 3 150 "notes page " <folder> <file>`: three pages, from the first one on.
        ["draw", format, first, count, dpi, prefix, _, _] => {
            let order = Draw {
                format,
                first: first.parse()?,
                count: count.parse()?,
                dpi: dpi.parse()?,
                prefix,
                folder: PathBuf::from(&args[6]),
            };
            draw(pdfium, &order, &args[7])
        }
        // `where 17 <file>`: the letters of one page, and where each is. Counted from 0.
        ["where", page, _] => say(&places(pdfium, page.parse()?, &args[2])?),
        // `read`: the files stand in the standard input, one in each line.
        ["read"] => read(pdfium),
        _ => Err("unknown order".into()),
    }
}

/// Reads files for the search, one after the other.
fn read(pdfium: &Pdfium) -> Any<()> {
    for line in io::stdin().lines() {
        let order: Order = serde_json::from_str(&line?)?;
        let pages = |path: &Path, on_piece: &mut dyn FnMut(Piece)| words(pdfium, path, on_piece);
        let mut lost = None;
        let end = read::answer(&order, &pages, &mut |piece| {
            lost = lost.take().or(say(&Reply::Piece(piece)).err());
        });
        // Nobody listens any more.
        if let Some(error) = lost {
            return Err(error);
        }
        say(&Reply::End(end))?;
    }
    Ok(())
}

/// What PDFium makes of a hyphen at the end of a line. The word goes on in the next one.
const SPLIT: char = '\u{2}';
/// The smallest gap between two words, as a part of the height of the letters. In PDFs from Edge
/// real gaps were 0.16 and more, and all others 0.05 and less.
const GAP: f32 = 0.12;

/// The letters of a page in the order in which they are read.
///
/// Bangla letters are joined, and programs write down which letters a joined sign stands for. PDFium
/// then forgets how wide the sign is and sees a gap behind it, so half of all words fall apart. The
/// sign itself still knows where it ends.
fn letters(page: &PdfPage) -> Any<String> {
    let mut text = String::new();
    each_letter(page, &mut |letter, _| text.push(letter))?;
    Ok(text)
}

/// The same, and each letter comes with its sign on the page. A space that nobody has drawn has none.
fn each_letter(
    page: &PdfPage,
    on_letter: &mut dyn FnMut(char, Option<&PdfPageTextChar>),
) -> Any<()> {
    let page_text = page.text()?;
    let chars = page_text.chars();
    let mut last: Option<PdfPageTextChar> = None;
    let mut is_gap = false;
    let mut is_split = false;
    // Only a page in one of these scripts needs them.
    let signs = OnceCell::new();
    let all_signs = || {
        let texts = page
            .objects()
            .iter()
            .filter(|object| object.as_text_object().is_some());
        texts
            .filter_map(|text| Some(text.bounds().ok()?.to_rect()))
            .collect::<Vec<_>>()
    };
    for c in chars.iter() {
        let Some(letter) = c.unicode_char() else {
            continue;
        };
        if letter == ' ' && c.is_generated().unwrap_or(false) {
            is_gap = true;
            continue;
        }
        if letter == SPLIT {
            is_split = true;
            continue;
        }
        if std::mem::take(&mut is_split) && !letter.is_lowercase() {
            on_letter('-', None);
        }
        if is_gap {
            let is_joined = last.as_ref().is_some_and(|last| {
                [last.unicode_char(), Some(letter)]
                    .iter()
                    .flatten()
                    .all(|c| joins(*c))
                    && touch(last, &c, signs.get_or_init(all_signs))
            });
            if !is_joined {
                on_letter(' ', None);
            }
            is_gap = false;
        }
        on_letter(letter, Some(&c));
        last = Some(c);
    }
    Ok(())
}

/// Where each letter of a page is, as parts of the page as people see it. The page can lie on its
/// side in the file, and PDFium knows how it is turned.
fn places(pdfium: &Pdfium, page: i32, path: &OsStr) -> Any<Letters> {
    /// PDFium counts in whole pixels, so the page is thought of as very large.
    const FINE: i32 = 20_000;
    let document = open(pdfium, path).map_err(|line| format!("{line:?}"))?;
    let page = document.pages().get(page)?;
    let config = PdfRenderConfig::new().set_fixed_size(FINE, FINE);
    let place = |c: &PdfPageTextChar| {
        let bounds = c.loose_bounds().ok()?;
        let corner = |x, y| page.points_to_pixels(x, y, &config).ok();
        let one = corner(bounds.left(), bounds.top())?;
        let other = corner(bounds.right(), bounds.bottom())?;
        let part = |n: i32| (n as f32 / FINE as f32).clamp(0.0, 1.0);
        Some([
            part(one.0.min(other.0)),
            part(one.1.min(other.1)),
            part(one.0.max(other.0)),
            part(one.1.max(other.1)),
        ])
    };
    let mut letters = Letters::default();
    each_letter(&page, &mut |letter, sign| {
        letters.text.push(letter);
        letters.places.push(sign.and_then(place));
    })?;
    Ok(letters)
}

/// Letters of the scripts of India and Bangladesh.
fn joins(letter: char) -> bool {
    matches!(letter, '\u{0900}'..='\u{0DFF}')
}

/// Whether the signs between two letters stand so close that nobody would see a gap.
fn touch(left: &PdfPageTextChar, right: &PdfPageTextChar, signs: &[PdfRect]) -> bool {
    let edges = |c: &PdfPageTextChar| Some(c.text_object().ok()?.bounds().ok()?.to_rect());
    let (Some(from), Some(to)) = (edges(left), edges(right)) else {
        return false;
    };
    let middle = f32::midpoint(from.bottom().value, from.top().value);
    let mut between: Vec<_> = signs
        .iter()
        .filter(|sign| sign.bottom().value <= middle && middle <= sign.top().value)
        .map(|sign| (sign.left().value, sign.right().value))
        .filter(|(start, _)| (from.left().value..to.left().value).contains(start))
        .collect();
    between.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut end = from.right().value;
    let mut widest: f32 = 0.0;
    for (start, stop) in between
        .into_iter()
        .chain([(to.left().value, to.left().value)])
    {
        widest = widest.max(start - end);
        end = end.max(stop);
    }
    let size = left.scaled_font_size().value.max(1.0);
    widest / size < GAP
}

/// The words of each page. Returns the pages that have to be read like a photo.
fn words(pdfium: &Pdfium, path: &Path, on_piece: &mut dyn FnMut(Piece)) -> Result<Vec<u32>, Skip> {
    let document = open(pdfium, path.as_os_str()).map_err(|line| match line {
        Line::Locked => Skip::Password,
        Line::Damaged(why) => Skip::Damaged(why),
        _ => Skip::Damaged(String::new()),
    })?;
    let mut scans = Vec::new();
    let mut trouble = None;
    let mut good = false;
    for (number, page) in (1..).zip(document.pages().iter()) {
        // One bad page does not hide the others.
        match letters(&page) {
            Ok(text) => {
                good = true;
                // Looking for pictures takes time, and a page with words needs none.
                let has_words = text
                    .chars()
                    .filter(|c| c.is_alphanumeric())
                    .nth(FEW_LETTERS);
                let is_scan =
                    || has_words.is_none() && describe(&page, false).is_ok_and(|p| p.is_scan());
                if is_garbled(&text) || is_scan() {
                    scans.push(number);
                }
                on_piece(Piece {
                    place: Place::Page(number),
                    text,
                });
            }
            Err(error) => trouble = Some(error.to_string()),
        }
    }
    match trouble {
        Some(why) if !good => Err(Skip::Damaged(why)),
        _ => Ok(scans),
    }
}

fn say(line: &impl Serialize) -> Any<()> {
    let mut out = io::stdout().lock();
    serde_json::to_writer(&mut out, line)?;
    out.write_all(b"\n")?;
    // Quintray shows the progress, so each line leaves at once.
    out.flush()?;
    Ok(())
}

fn look(pdfium: &Pdfium, path: &OsString, sketches: bool, most: usize) -> Any<()> {
    let document = match open(pdfium, path) {
        Ok(document) => document,
        Err(line) => return say(&line),
    };
    let pages = document.pages().len();
    say(&Line::About(About {
        pages: pages.try_into()?,
        signed: !document.signatures().is_empty(),
        guarded: !matches!(
            document.permissions().security_handler_revision(),
            Ok(PdfSecurityHandlerRevision::Unprotected)
        ),
    }))?;
    let most = if most == 0 { usize::MAX } else { most };
    for number in (0..pages).take(most) {
        let page = match document.pages().get(number) {
            Ok(page) => page,
            Err(error) => {
                let what = format!("page {}: {error}", number + 1);
                return say(&Line::Damaged(what));
            }
        };
        say(&Line::Page(describe(&page, sketches)?))?;
    }
    Ok(())
}

/// The file is opened for reading only.
fn open<'a>(pdfium: &'a Pdfium, path: &OsStr) -> Result<PdfDocument<'a>, Line> {
    let file = File::open(path).map_err(|error| Line::Damaged(error.to_string()))?;
    pdfium
        .load_pdf_from_reader(file, None)
        .map_err(|error| match error {
            PdfiumError::PdfiumLibraryInternalError(PdfiumInternalError::PasswordError) => {
                Line::Locked
            }
            other => Line::Damaged(other.to_string()),
        })
}

fn describe(page: &PdfPage, sketched: bool) -> Any<Page> {
    let (width, height) = (page.width().value, page.height().value);
    // Not `all()`: it looks for text in the page as it is stored, and finds none on a turned one.
    let letters = page.text()?;
    let letters = letters.chars();
    let text = letters.iter().filter_map(|c| c.unicode_char()).collect();
    let whole = (width * height).max(1.0);
    let mut pictures = 0;
    let mut covered: f32 = 0.0;
    for object in page.objects().iter() {
        if object.as_image_object().is_some() {
            pictures += 1;
            if let Ok(place) = object.bounds() {
                covered = covered.max(place.width().value * place.height().value / whole);
            }
        }
    }
    Ok(Page {
        width,
        height,
        turn: page.rotation().map_or(0, |turn| turn.as_degrees() as u16),
        text,
        pictures,
        covered: covered.min(1.0),
        sketch: if sketched { sketch(page)? } else { Vec::new() },
    })
}

/// The page drawn small. A new page is compared by it.
fn sketch(page: &PdfPage) -> Any<Vec<u8>> {
    let (width, height) = compared_at(page.width().value, page.height().value);
    let config = PdfRenderConfig::new().set_target_size(width.try_into()?, height.try_into()?);
    let drawn = page.render_with_config(&config)?.as_image()?;
    Ok(sketch_of(&drawn.into_rgb8()))
}

/// What to draw, and where to.
struct Draw<'a> {
    format: &'a str,
    first: i32,
    /// 0 for all.
    count: i32,
    dpi: f32,
    /// Comes before the number of the page in each name.
    prefix: &'a str,
    folder: PathBuf,
}

/// Draws pages into files. Returns after the last one, and says a line after each.
fn draw(pdfium: &Pdfium, order: &Draw, path: &OsString) -> Any<()> {
    let document = match open(pdfium, path) {
        Ok(document) => document,
        Err(line) => return say(&line),
    };
    let pages = document.pages();
    let count = if order.count == 0 {
        pages.len()
    } else {
        order.count
    };
    let last = (order.first + count).min(pages.len());
    let digits = pages.len().to_string().len();
    for number in order.first..last {
        let page = match pages.get(number) {
            Ok(page) => page,
            Err(error) => {
                let what = format!("page {}: {error}", number + 1);
                return say(&Line::Damaged(what));
            }
        };
        let (width, height) = pixels(&page, order.dpi);
        let config = PdfRenderConfig::new()
            .set_fixed_size(width, height)
            .use_print_quality(true);
        let drawn = page.render_with_config(&config)?.as_image()?.into_rgb8();
        let name = format!("{}{:0digits$}.{}", order.prefix, number + 1, order.format);
        // Never over a file that is there.
        let file = BufWriter::new(File::create_new(order.folder.join(&name))?);
        match order.format {
            "jpg" => JpegEncoder::new_with_quality(file, 92).encode_image(&drawn)?,
            _ => drawn.write_with_encoder(PngEncoder::new(file))?,
        }
        say(&Line::Drawn(Drawn {
            name,
            width: drawn.width(),
            height: drawn.height(),
        }))?;
    }
    Ok(())
}

/// The size of a page at this many pixels for each inch. A poster is drawn coarser, so that no
/// picture gets larger than 60 megapixels.
fn pixels(page: &PdfPage, dpi: f32) -> (i32, i32) {
    const MOST: f32 = 60_000_000.0;
    let (width, height) = (page.width().value / 72.0, page.height().value / 72.0);
    let dpi = dpi.min((MOST / (width * height).max(0.01)).sqrt());
    let side = |inches: f32| (inches * dpi).round().clamp(1.0, 60_000.0) as i32;
    (side(width), side(height))
}
