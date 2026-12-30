//! Makes one PDF from pictures, one on each page.
//!
//! A JPG goes in as it is, so it loses nothing. Quintray writes the file itself, which takes less
//! code than teaching a library to leave the photos alone. PDFium then draws every page, and each is
//! compared with the picture as ImageMagick shows it.

use std::fs::{self, File};
use std::io::{self, BufWriter, Cursor, Write};
use std::path::{Path, PathBuf};

use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, RgbImage, imageops};

use crate::convert::{self, Done, Problem, Request, Stage};
use crate::documents::{Document, recognise};
use crate::engines::Engines;
use crate::formats::Format::{Avif, Gif, Heic, Jpg, Png, Webp};
use crate::output::{Output, check_space};
use crate::pages::{count, joined_name, size_of_all};
use crate::pdf::{self, DRAWN, Page, sketch_of};
use crate::pdf_writer::Writer;
use crate::pictures;
use crate::process::Cancel;
use crate::queue::{Lane, Task};

/// The short and the long side of A4 in points.
const A4: (f32, f32) = (595.28, 841.89);

#[derive(Debug, Clone)]
pub struct Album {
    /// In the order of the pages.
    pub inputs: Vec<PathBuf>,
    pub folder: PathBuf,
}

impl Task for Album {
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
        let first = self.inputs.first().ok_or(Problem::NoPages)?;
        let folder = &std::path::absolute(&self.folder)?;
        check_space(folder, size_of_all(&self.inputs))?;
        let name = joined_name(first, self.inputs.len());
        let output = Output::announced(folder, &name, "pdf", &mut |partial| {
            on_stage(Stage::Naming(partial.to_owned()));
        })?;
        let work = tempfile::Builder::new()
            .prefix("pictures")
            .tempdir_in(engines.scratch())?;
        let mut on_page = |ready: usize| {
            on_stage(Stage::Converting(ready as f32 / self.inputs.len() as f32));
        };
        let new = output.partial();
        let bound = write(
            engines,
            &self.inputs,
            new,
            work.path(),
            cancel,
            &mut on_page,
        )
        .map_err(|problem| problem.or_full_drive(folder))?;

        on_stage(Stage::Checking);
        pdf::check(engines, new, &bound.pages, cancel)
            .map_err(|problem| problem.or_full_drive(folder))?;
        let mut notes = Vec::new();
        if bound.told_more {
            notes.push("The date, camera and place of the photos are not in the PDF.".into());
        }
        Ok(Done {
            path: output.finish()?,
            proof: format!(
                "{} compared with the pictures.",
                count(bound.pages.len(), "page")
            ),
            notes,
            ..Done::default()
        })
    }
}

/// What `write` has put into a file.
pub(crate) struct Bound {
    /// How they have to look.
    pub pages: Vec<Page>,
    /// Where on its page each picture is.
    pub areas: Vec<Area>,
    /// A photo had a date, a camera or a place, which stay out of the PDF.
    pub told_more: bool,
}

/// A part of a page, in points from its lower left corner.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Area {
    pub left: f32,
    pub bottom: f32,
    pub width: f32,
    pub height: f32,
}

/// Writes one page for each picture into `to`, which is there and empty. Nothing is checked yet.
pub(crate) fn write(
    engines: &Engines,
    inputs: &[PathBuf],
    to: &Path,
    work: &Path,
    cancel: &Cancel,
    on_page: &mut dyn FnMut(usize),
) -> Result<Bound, Problem> {
    let file = File::options().write(true).open(to)?;
    let mut pdf = Writer::new(BufWriter::new(file))?;
    let mut bound = Bound {
        pages: Vec::new(),
        areas: Vec::new(),
        told_more: false,
    };
    for input in inputs {
        let picture = read(engines, input, work, cancel)
            .map_err(|problem| problem.about(input, inputs.len()))?;
        bound.told_more |= picture.told_more;
        let place = Place::on_a4(picture.shown_size());
        add(&mut pdf, &picture, &place)?;
        let page = picture.as_page(engines, &place, cancel);
        bound
            .pages
            .push(page.map_err(|problem| problem.about(input, inputs.len()))?);
        bound.areas.push(Area {
            left: place.left,
            bottom: place.bottom,
            width: place.width,
            height: place.height,
        });
        on_page(bound.pages.len());
    }
    pdf.finish()?;
    Ok(bound)
}

/// A picture in a form that can be put into a PDF without touching it again.
struct Picture {
    packing: Packing,
    data: Vec<u8>,
    width: u32,
    height: u32,
    /// 1 for grey, 3 for red, green and blue.
    channels: u8,
    profile: Option<Vec<u8>>,
    /// How it has to be turned to be upright.
    turn: Orientation,
    /// It had a date, a camera or a place, which stay out of the PDF.
    told_more: bool,
    /// The same picture as a file, for ImageMagick.
    file: PathBuf,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Packing {
    Jpg,
    Png,
}

/// Brings any picture into one of the two forms. A photo stays a JPG, a drawing loses nothing.
fn read(engines: &Engines, input: &Path, work: &Path, cancel: &Cancel) -> Result<Picture, Problem> {
    let Document::Picture(format) = recognise(input)? else {
        return Err(Problem::Unknown);
    };
    if format == Jpg
        && let Some(picture) = from_jpg(input)?
    {
        return Ok(picture);
    }
    if format == Png {
        return from_png(input);
    }
    let to = match format {
        Heic | Avif | Webp => Jpg,
        // It may move, and Quintray does not read it yet.
        Gif => return Err(Problem::Unknown),
        _ => Png,
    };
    // Checked like every other conversion.
    let request = Request {
        input: input.to_owned(),
        to,
        folder: work.to_owned(),
        smallest: false,
    };
    let file = convert::convert(engines, &request, cancel, &mut |_| {})?.path;
    match to {
        Jpg => from_jpg(&file)?.ok_or(Problem::Unknown),
        _ => from_png(&file),
    }
}

/// `None` for the rare kinds that not every PDF reader shows, such as ink colours.
fn from_jpg(file: &Path) -> Result<Option<Picture>, Problem> {
    let bytes = fs::read(file).map_err(Problem::Input)?;
    let damaged = |e: image::ImageError| Problem::Damaged(e.to_string());
    let reader = ImageReader::with_format(Cursor::new(&bytes), ImageFormat::Jpeg);
    let mut decoder = reader.into_decoder().map_err(damaged)?;
    let (profile, turn) = (
        decoder.icc_profile().map_err(damaged)?,
        decoder.orientation().map_err(damaged)?,
    );
    // Reads it to the end, so a photo that is cut off is noticed here.
    DynamicImage::from_decoder(decoder).map_err(damaged)?;
    let Some(plain) = without_notes(&bytes) else {
        return Ok(None);
    };
    Ok(Some(Picture {
        packing: Packing::Jpg,
        told_more: plain.told_more,
        data: plain.data,
        width: plain.width,
        height: plain.height,
        channels: plain.channels,
        profile,
        turn,
        file: file.to_owned(),
    }))
}

struct PlainJpg {
    data: Vec<u8>,
    width: u32,
    height: u32,
    channels: u8,
    told_more: bool,
}

/// Copies a JPG without the parts that only talk about the photo: where, when, with which camera.
/// The picture itself is copied byte for byte.
fn without_notes(jpg: &[u8]) -> Option<PlainJpg> {
    const START: [u8; 2] = [0xff, 0xd8];
    let mut rest = jpg.strip_prefix(&START)?;
    let mut data = START.to_vec();
    let mut size = None;
    let mut told_more = false;
    loop {
        // Any number of 0xff may stand before the kind of the next part.
        let kind = loop {
            let (first, others) = rest.split_first()?;
            rest = others;
            if *first == 0xff && *rest.first()? != 0xff {
                break *rest.first()?;
            }
        };
        rest = &rest[1..];
        let length = usize::from(u16::from_be_bytes([*rest.first()?, *rest.get(1)?]));
        let part = rest.get(..length)?;
        match kind {
            // Notes of cameras and programs. Number 14 says how the colours are stored.
            0xe0..=0xed | 0xef | 0xfe => told_more |= part.get(2..6) == Some(b"Exif"),
            // The usual ways to store a picture. The others start with the same bytes.
            0xc0..=0xc2 => {
                let number = |i: usize| {
                    Some(u32::from(u16::from_be_bytes([
                        *part.get(i)?,
                        *part.get(i + 1)?,
                    ])))
                };
                let (bits, channels) = (*part.get(2)?, *part.get(7)?);
                if bits != 8 || !matches!(channels, 1 | 3) {
                    return None;
                }
                size = Some((number(5)?, number(3)?, channels));
                data.extend([0xff, kind]);
                data.extend(part);
            }
            0xc3 | 0xc5..=0xc7 | 0xc9..=0xcb | 0xcd..=0xcf => return None,
            // The picture itself. Everything from here on belongs to it.
            0xda => {
                data.extend([0xff, kind]);
                data.extend(rest);
                let (width, height, channels) = size?;
                return Some(PlainJpg {
                    data,
                    width,
                    height,
                    channels,
                    told_more,
                });
            }
            _ => {
                data.extend([0xff, kind]);
                data.extend(part);
            }
        }
        rest = &rest[length..];
    }
}

/// Packs a drawing again without loss, on white paper where it was see-through. A PDF can hold the
/// packed rows of a PNG as they are.
fn from_png(file: &Path) -> Result<Picture, Problem> {
    let bytes = fs::read(file).map_err(Problem::Input)?;
    let damaged = |e: image::ImageError| Problem::Damaged(e.to_string());
    let reader = ImageReader::with_format(Cursor::new(&bytes), ImageFormat::Png);
    let mut decoder = reader.into_decoder().map_err(damaged)?;
    let (profile, turn) = (
        decoder.icc_profile().map_err(damaged)?,
        decoder.orientation().map_err(damaged)?,
    );
    let told_more = decoder.exif_metadata().map_err(damaged)?.is_some();
    let drawing = DynamicImage::from_decoder(decoder).map_err(damaged)?;
    let (width, height) = (drawing.width(), drawing.height());
    let grey = !drawing.color().has_color() && !drawing.color().has_alpha();
    let flat: DynamicImage = if grey {
        drawing.into_luma8().into()
    } else {
        on_white(&drawing).into()
    };
    let mut png = Vec::new();
    flat.write_to(&mut Cursor::new(&mut png), ImageFormat::Png)
        .map_err(|e| Problem::Windows(io::Error::other(e)))?;
    drop(flat);
    Ok(Picture {
        packing: Packing::Png,
        data: rows_of(&png).ok_or_else(|| Problem::Windows(io::Error::other("no rows")))?,
        width,
        height,
        channels: if grey { 1 } else { 3 },
        profile,
        turn,
        told_more,
        file: file.to_owned(),
    })
}

fn on_white(drawing: &DynamicImage) -> RgbImage {
    let mut flat = RgbImage::new(drawing.width(), drawing.height());
    for (to, from) in flat.pixels_mut().zip(drawing.to_rgba8().pixels()) {
        let [red, green, blue, there] = from.0.map(u32::from);
        let mix = |colour: u32| ((colour * there + 255 * (255 - there) + 127) / 255) as u8;
        to.0 = [mix(red), mix(green), mix(blue)];
    }
    flat
}

/// The packed rows of a PNG, which lie in one or more parts with the name IDAT.
fn rows_of(png: &[u8]) -> Option<Vec<u8>> {
    let mut rest = png.get(8..)?;
    let mut rows = Vec::new();
    loop {
        let (length, others) = rest.split_first_chunk::<4>()?;
        let length = u32::from_be_bytes(*length) as usize;
        let (name, others) = others.split_first_chunk::<4>()?;
        match name {
            b"IDAT" => rows.extend(others.get(..length)?),
            b"IEND" => return Some(rows),
            _ => {}
        }
        rest = others.get(length + 4..)?;
    }
}

impl Picture {
    /// Width and height after the turn.
    fn shown_size(&self) -> (u32, u32) {
        use Orientation::{Rotate90, Rotate90FlipH, Rotate270, Rotate270FlipH};
        match self.turn {
            Rotate90 | Rotate270 | Rotate90FlipH | Rotate270FlipH => (self.height, self.width),
            _ => (self.width, self.height),
        }
    }

    /// The page as it should look. ImageMagick draws it, because the check must not trust the numbers
    /// that were used for the PDF.
    fn as_page(&self, engines: &Engines, place: &Place, cancel: &Cancel) -> Result<Page, Problem> {
        // As large as PDFium draws a page to compare it, and by its rule: a picture that ends inside
        // a pixel fills the whole pixel.
        let across = DRAWN as f32 / place.page.0;
        let paper_height = (place.page.1 * across).round();
        let down = paper_height / place.page.1;
        let top = place.page.1 - place.height - place.bottom;
        let (left, right) = whole_pixels(place.left * across, place.width * across);
        let (top, bottom) = whole_pixels(top * down, place.height * down);
        let format = self.packing.format();
        let size = (right - left, bottom - top);
        let small = pictures::draw(engines, &self.file, format, size, cancel)?;
        let white = image::Rgb([255; 3]);
        let mut paper = RgbImage::from_pixel(DRAWN as u32, paper_height as u32, white);
        imageops::replace(&mut paper, &small, left.into(), top.into());
        Ok(Page {
            width: place.page.0,
            height: place.page.1,
            turn: 0,
            text: String::new(),
            pictures: 1,
            covered: place.width * place.height / (place.page.0 * place.page.1),
            sketch: sketch_of(&paper),
        })
    }
}

/// Where a line starts and ends, when both ends are moved out to the next whole pixel.
fn whole_pixels(start: f32, length: f32) -> (u32, u32) {
    // Ends that differ from a whole pixel only because of rounding stay where they are.
    const NOTHING: f32 = 0.01;
    let first = (start + NOTHING).floor().max(0.0) as u32;
    let last = (start + length - NOTHING).ceil() as u32;
    (first, last.max(first + 1))
}

impl Packing {
    fn format(self) -> crate::formats::Format {
        match self {
            Packing::Jpg => Jpg,
            Packing::Png => Png,
        }
    }
}

/// Where a picture stands on its page, in points from the lower left corner.
struct Place {
    page: (f32, f32),
    left: f32,
    bottom: f32,
    width: f32,
    height: f32,
}

impl Place {
    /// In the middle, as large as it fits. The page lies on its side for a wide picture. A small
    /// picture is not blown up: at 72 pixels for each inch it stops growing.
    fn on_a4((width, height): (u32, u32)) -> Self {
        let page = if width > height { (A4.1, A4.0) } else { A4 };
        let (width, height) = (width as f32, height as f32);
        let scale = (page.0 / width).min(page.1 / height).min(1.0);
        let (width, height) = (width * scale, height * scale);
        Place {
            page,
            left: (page.0 - width) / 2.0,
            bottom: (page.1 - height) / 2.0,
            width,
            height,
        }
    }

    /// Six numbers that move, turn and stretch a square of 1 x 1 to this place.
    fn matrix(&self, turn: Orientation) -> [f32; 6] {
        let (w, h) = (self.width, self.height);
        let (left, bottom) = (self.left, self.bottom);
        let (right, top) = (left + w, bottom + h);
        match turn {
            Orientation::NoTransforms => [w, 0.0, 0.0, h, left, bottom],
            Orientation::FlipHorizontal => [-w, 0.0, 0.0, h, right, bottom],
            Orientation::Rotate180 => [-w, 0.0, 0.0, -h, right, top],
            Orientation::FlipVertical => [w, 0.0, 0.0, -h, left, top],
            Orientation::Rotate90FlipH => [0.0, -h, -w, 0.0, right, top],
            Orientation::Rotate90 => [0.0, -h, w, 0.0, left, top],
            Orientation::Rotate270FlipH => [0.0, h, w, 0.0, left, bottom],
            Orientation::Rotate270 => [0.0, h, -w, 0.0, right, bottom],
        }
    }
}

/// Puts a picture into the file and draws it on a page of its own.
fn add<W: Write>(pdf: &mut Writer<W>, picture: &Picture, place: &Place) -> io::Result<()> {
    let (channels, plain) = match picture.channels {
        1 => (1, "/DeviceGray"),
        _ => (3, "/DeviceRGB"),
    };
    let colours = match &picture.profile {
        Some(profile) if fits(profile, channels) => {
            let number = pdf.stream(&format!("/N {channels} /Alternate {plain}"), profile)?;
            format!("[/ICCBased {number} 0 R]")
        }
        _ => plain.to_owned(),
    };
    let Picture { width, height, .. } = picture;
    let packing = match picture.packing {
        Packing::Jpg => "/DCTDecode".to_owned(),
        Packing::Png => format!(
            "/FlateDecode /DecodeParms << /Predictor 15 /Colors {channels} /Columns {width} >>"
        ),
    };
    let image = pdf.stream(
        &format!(
            "/Type /XObject /Subtype /Image /Width {width} /Height {height} /BitsPerComponent 8 \
             /ColorSpace {colours} /Interpolate true /Filter {packing}"
        ),
        &picture.data,
    )?;
    let [a, b, c, d, e, f] = place.matrix(picture.turn);
    let order = format!("q {a:.3} {b:.3} {c:.3} {d:.3} {e:.3} {f:.3} cm /P Do Q");
    let content = pdf.stream("", order.as_bytes())?;
    pdf.page(
        place.page,
        content,
        &format!("/XObject << /P {image} 0 R >>"),
    )
}

/// A profile says in its head for how many channels it is made.
fn fits(profile: &[u8], channels: u8) -> bool {
    match profile.get(16..20) {
        Some(b"RGB ") => channels == 3,
        Some(b"GRAY") => channels == 1,
        _ => false,
    }
}
