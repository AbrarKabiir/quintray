//! `quintray-pages`: the only program that lets PDFium touch a PDF.
//!
//! PDFium is a large library in C++, and a PDF can come from anywhere. If one makes it crash, only
//! this small program ends, and Quintray says that the file is damaged (ADR 14). It reads a file and
//! answers with one line of JSON for each thing it found, see `quintray_core::pdf::Line`. For the search
//! it reads other files too, see `quintray_core::find::read`.

use std::ffi::OsString;
use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::{env, error};

use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use pdfium_render::prelude::*;
use quintray_core::find::index::Piece;
use quintray_core::find::read::{self, Order, Reply, Skip};
use quintray_core::pdf::{
    About, Drawn, Line, NO_LIBRARY, Page, compared_at, library_version, sketch_of,
};
use serde::Serialize;

type Any<T> = Result<T, Box<dyn error::Error>>;

fn main() -> ExitCode {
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

fn words(_: &Pdfium, _: &Path, _: &mut dyn FnMut(Piece)) -> Result<Vec<u32>, Skip> {
    Err(Skip::OtherKind)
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
fn open<'a>(pdfium: &'a Pdfium, path: &OsString) -> Result<PdfDocument<'a>, Line> {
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
