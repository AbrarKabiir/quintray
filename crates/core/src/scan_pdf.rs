//! Puts the words behind a scan, so that a PDF reader can find and copy them. The scan itself is not
//! touched: qpdf lays a page with invisible words over each of its pages.

use std::ffi::OsString;
use std::fmt::Write as _;
use std::fs::{self, File};
use std::io::BufWriter;
use std::path::{Path, PathBuf};

use crate::convert::Problem;
use crate::documents::{Document, recognise};
use crate::engines::{Engine, Engines};
use crate::pages::qpdf;
use crate::pdf::{self, Depth, Page};
use crate::pdf_writer::{Ref, Writer};
use crate::picture_pdf::{self, Area};
use crate::process::Cancel;
use crate::scan::{ReadPage, Reading, Word};
use crate::sys;

/// The pages as they are, before the words come.
pub(crate) struct Base {
    files: Vec<PathBuf>,
    pages: Vec<Page>,
    /// Where on its page the scan is. A photo has white paper around it.
    areas: Vec<Area>,
}

/// Collects the pages of all inputs. Photos become pages here.
pub(crate) fn base(
    engines: &Engines,
    inputs: &[PathBuf],
    work: &Path,
    cancel: &Cancel,
) -> Result<Base, Problem> {
    let mut base = Base {
        files: Vec::new(),
        pages: Vec::new(),
        areas: Vec::new(),
    };
    for (i, input) in inputs.iter().enumerate() {
        let about = |problem: Problem| problem.about(input, inputs.len());
        if recognise(input).map_err(about)? == Document::Pdf {
            let pdf = pdf::look(engines, input, Depth::Whole, cancel, &mut |_| {});
            let pdf = pdf.map_err(about)?;
            if !pdf.may_change {
                return Err(about(Problem::Forbidden));
            }
            base.files.push(input.clone());
            base.areas.extend(pdf.pages.iter().map(|page| Area {
                left: 0.0,
                bottom: 0.0,
                width: page.width,
                height: page.height,
            }));
            base.pages.extend(pdf.pages);
        } else {
            let file = work.join(format!("photo {i}.pdf"));
            File::create_new(&file)?;
            let one = std::slice::from_ref(input);
            let album = picture_pdf::write(engines, one, &file, work, cancel, &mut |_| {});
            let album = album.map_err(about)?;
            base.pages.extend(album.pages);
            base.areas.extend(album.areas);
            base.files.push(file);
        }
    }
    Ok(base)
}

/// Writes the finished PDF and checks it: every page still looks like the scan, and a program that
/// knows nothing of Tesseract finds every word.
pub(crate) fn write(
    engines: &Engines,
    base: &Base,
    reading: &Reading,
    to: &Path,
    work: &Path,
    cancel: &Cancel,
) -> Result<(), Problem> {
    let words = work.join("words.pdf");
    write_words(engines, base, reading, &words)?;

    let mut args: Vec<OsString> = vec![sys::any_length(&base.files[0])?, "--pages".into()];
    for (i, file) in base.files.iter().enumerate() {
        args.push(if i == 0 {
            ".".into()
        } else {
            sys::any_length(file)?
        });
        args.push("1-z".into());
    }
    args.extend(["--".into(), "--overlay".into(), sys::any_length(&words)?]);
    args.extend(["--".into(), sys::any_length(to)?]);
    qpdf(engines, &args, cancel)?;
    Ok(())
}

pub(crate) fn check(
    engines: &Engines,
    base: &Base,
    reading: &Reading,
    new: &Path,
    cancel: &Cancel,
) -> Result<(), Problem> {
    let mut hoped = base.pages.clone();
    for (page, read) in hoped.iter_mut().zip(&reading.pages) {
        for word in read.words() {
            page.text += &word.text;
        }
    }
    pdf::check(engines, new, &hoped, cancel).map(drop)
}

/// A PDF with nothing but invisible words, each where it stands on the scan.
fn write_words(
    engines: &Engines,
    base: &Base,
    reading: &Reading,
    to: &Path,
) -> Result<(), Problem> {
    let mut pdf = Writer::new(BufWriter::new(File::create_new(to)?))?;
    let font = font(engines, &mut pdf)?;
    let pages = base.pages.iter().zip(&base.areas).zip(&reading.pages);
    for ((page, area), read) in pages {
        let content = pdf.stream("", orders(read, area).as_bytes())?;
        pdf.page(
            (page.width, page.height),
            content,
            &format!("/Font << /F {font} 0 R >>"),
        )?;
    }
    pdf.finish()?;
    Ok(())
}

/// Letters without a shape. Tesseract brings the file for exactly this. Every letter is half as wide
/// as it is high, and its number in the font is its number in Unicode.
fn font<W: std::io::Write>(engines: &Engines, pdf: &mut Writer<W>) -> Result<Ref, Problem> {
    const CMAP: &str = "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
        /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n\
        /CMapName /Adobe-Identify-UCS def\n/CMapType 2 def\n\
        1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n\
        1 beginbfrange\n<0000> <FFFF> <0000>\nendbfrange\n\
        endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n";
    let shapes = engines
        .path(Engine::Tesseract)
        .with_file_name("tessdata")
        .join("pdf.ttf");
    let shapes = fs::read(shapes).map_err(|_| Problem::EngineMissing(Engine::Tesseract))?;
    let file = pdf.stream(&format!("/Length1 {}", shapes.len()), &shapes)?;
    // Every letter has the same shape, number 1, which is empty.
    let which = pdf.stream("", &[0, 1].repeat(65_536))?;
    let meaning = pdf.stream("", CMAP.as_bytes())?;
    let about = pdf.object(&format!(
        "<< /Type /FontDescriptor /FontName /GlyphLessFont /Flags 5 /FontBBox [0 0 500 1000] \
         /ItalicAngle 0 /Ascent 1000 /Descent -1 /CapHeight 1000 /StemV 80 /FontFile2 {file} 0 R >>"
    ))?;
    let letters = pdf.object(&format!(
        "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /GlyphLessFont /DW 500 \
         /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> \
         /CIDToGIDMap {which} 0 R /FontDescriptor {about} 0 R >>"
    ))?;
    Ok(pdf.object(&format!(
        "<< /Type /Font /Subtype /Type0 /BaseFont /GlyphLessFont /Encoding /Identity-H \
         /DescendantFonts [{letters} 0 R] /ToUnicode {meaning} 0 R >>"
    ))?)
}

/// The words of a page in the language of PDF. "3 Tr" makes them invisible.
fn orders(read: &ReadPage, area: &Area) -> String {
    let mut orders = String::from("BT 3 Tr\n");
    for line in &read.lines {
        for word in &line.words {
            let Spot {
                matrix,
                height,
                stretch,
            } = spot(word, read, area);
            let [a, b, c, d, e, f] = matrix;
            // Writing into a String cannot fail.
            let _ = write!(
                orders,
                "/F {height:.2} Tf {stretch:.2} Tz {a:.5} {b:.5} {c:.5} {d:.5} {e:.2} {f:.2} Tm <"
            );
            // The space keeps this word away from the next one when somebody copies them.
            for unit in word.text.encode_utf16().chain([0x20]) {
                let _ = write!(orders, "{unit:04X}");
            }
            orders += "> Tj\n";
        }
    }
    orders + "ET"
}

/// Where a word stands on the page, in points from the lower left corner.
struct Spot {
    matrix: [f32; 6],
    height: f32,
    /// In percent of the usual width.
    stretch: f32,
}

/// Tesseract read a page that had been turned until its lines were level. This turns the places
/// back.
fn spot(word: &Word, read: &ReadPage, area: &Area) -> Spot {
    let view = read.view;
    let (sin, cos) = view.turned.to_radians().sin_cos();
    let [left, top, wide, high] = word.place.map(|n| n as f32);
    // From the middle of the turned page to the lower left corner of the word.
    let x = left - view.size_read.0 as f32 / 2.0;
    let y = top + high - view.size_read.1 as f32 / 2.0;
    let (x, y) = (x * cos + y * sin, y * cos - x * sin);
    let scale = area.width / view.size.0 as f32;
    let letters = word.text.encode_utf16().count().max(1) as f32;
    let high = (high * scale).max(1.0);
    Spot {
        matrix: [
            cos,
            sin,
            -sin,
            cos,
            area.left + area.width / 2.0 + x * scale,
            area.bottom + area.height / 2.0 - y * scale,
        ],
        height: high,
        stretch: 100.0 * wide * scale / (letters * high / 2.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::View;

    #[test]
    fn a_place_is_turned_back() {
        // A page of 200 x 100 pixels that lay on its side, and was turned by 90 degrees to be read.
        let read = ReadPage {
            lines: Vec::new(),
            view: View {
                turned: 90.0,
                size: (200, 100),
                size_read: (100, 200),
            },
        };
        let word = Word {
            text: "four".into(),
            score: 90,
            place: [10, 20, 40, 10],
        };
        let area = Area {
            left: 100.0,
            bottom: 50.0,
            width: 400.0,
            height: 200.0,
        };
        let spot = spot(&word, &read, &area);
        // As it was read, its lower left corner is 10 from the left and 30 from the top. Turned back,
        // that is 30 from the left and 10 from the bottom, here twice as large and inside the area.
        let [a, b, .., e, f] = spot.matrix;
        assert!(a.abs() < 0.001 && (b - 1.0).abs() < 0.001, "reads upwards");
        assert!(
            (e - 160.0).abs() < 0.01 && (f - 70.0).abs() < 0.01,
            "{e} {f}"
        );
        assert!((spot.height - 20.0).abs() < 0.01);
        assert!((spot.stretch - 200.0).abs() < 0.1, "{}", spot.stretch);
    }
}
