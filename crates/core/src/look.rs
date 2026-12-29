//! What a picture looks like, seen by a decoder that did not write it.

use std::io::Cursor;
use std::path::Path;

use image::{DynamicImage, ImageDecoder, ImageError, ImageFormat, ImageReader, Limits};

use crate::engines::{Engine, Engines};
use crate::formats::Format;
use crate::process::{Cancel, RunError};

/// The picture is compared as a grid of this many cells each way.
const CELLS: usize = 32;

/// How different two looks at the same picture may be. From 0 to 255.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Allowed {
    one_cell: f32,
    average: f32,
}

impl Allowed {
    /// The colours were stored with a small loss.
    pub const LITTLE: Allowed = Allowed::new(30.0, 8.0);
    /// A GIF had to do with 256 colours.
    pub const FEW_COLOURS: Allowed = Allowed::new(80.0, 32.0);
    /// The colours were moved from one profile to another.
    pub const OTHER_PROFILE: Allowed = Allowed::new(110.0, 40.0);

    const fn new(one_cell: f32, average: f32) -> Self {
        Allowed { one_cell, average }
    }
}

#[derive(Debug, thiserror::Error)]
pub(crate) enum LookError {
    #[error(transparent)]
    Run(#[from] RunError),
    #[error(transparent)]
    Decode(#[from] ImageError),
}

impl From<std::io::Error> for LookError {
    fn from(error: std::io::Error) -> Self {
        LookError::Run(RunError::Input(error))
    }
}

/// A picture the right way up, made small enough to compare.
#[derive(Debug, Clone)]
pub(crate) struct Look {
    pub width: usize,
    pub height: usize,
    /// Red, green, blue and opacity. A clear pixel counts as black, whatever colour hides in it.
    cells: Vec<[f32; 4]>,
    pub see_through: bool,
    pub grey: bool,
    pub profile: Option<Vec<u8>>,
    /// It says when, where or with which camera it was taken.
    pub photo_data: bool,
}

impl Look {
    /// Decodes the whole file. HEIC and AVIF go through FFmpeg, all others through Rust.
    pub fn of(
        engines: &Engines,
        path: &Path,
        format: Format,
        cancel: &Cancel,
    ) -> Result<Look, LookError> {
        let bytes = std::fs::read(path)?;
        let known = match format {
            Format::Jpg => ImageFormat::Jpeg,
            Format::Png => ImageFormat::Png,
            Format::Webp => ImageFormat::WebP,
            Format::Tiff => ImageFormat::Tiff,
            Format::Bmp => ImageFormat::Bmp,
            _ => {
                let picture = through_ffmpeg(engines, path, format, cancel)?;
                let exif = exif_in_container(&bytes);
                return Ok(Look::new(picture, profile_in_container(&bytes), exif));
            }
        };
        let mut reader = ImageReader::with_format(Cursor::new(&bytes), known);
        let mut limits = Limits::default();
        // Enough for the 200 megapixels of the largest phone cameras.
        limits.max_alloc = Some(2 * 1024 * 1024 * 1024);
        reader.limits(limits);
        let mut decoder = reader.into_decoder()?;
        let profile = decoder.icc_profile()?;
        let exif = match format {
            Format::Tiff => is_photo_data(&bytes),
            _ => decoder.exif_metadata()?.is_some_and(|e| is_photo_data(&e)),
        };
        let turn = decoder.orientation()?;
        let mut picture = DynamicImage::from_decoder(decoder)?;
        picture.apply_orientation(turn);
        Ok(Look::new(picture, profile, exif))
    }

    /// One picture of a video, as a square of plain red, green and blue bytes.
    pub fn of_pixels(size: usize, pixels: &[u8]) -> Option<Look> {
        let size = u32::try_from(size).ok()?;
        let picture = image::RgbImage::from_raw(size, size, pixels.to_vec())?;
        Some(Look::new(picture.into(), None, false))
    }

    /// Hardly anything is in it, so a picture of one colour could pass for it.
    pub fn is_plain(&self, allowed: Allowed) -> bool {
        let count = self.cells.len().max(1) as f32;
        let mut average = [0.0; 4];
        for cell in &self.cells {
            for (sum, value) in average.iter_mut().zip(cell) {
                *sum += value / count;
            }
        }
        let away = |cell: &[f32; 4]| {
            let each = cell.iter().zip(&average).map(|(a, b)| (a - b).abs());
            each.fold(0.0, f32::max)
        };
        let sum: f32 = self.cells.iter().map(away).sum();
        sum <= 2.0 * allowed.average * count
    }

    fn new(picture: DynamicImage, profile: Option<Vec<u8>>, photo_data: bool) -> Look {
        let picture = picture.into_rgba8();
        let (width, height) = (picture.width() as usize, picture.height() as usize);
        let (pixels, _) = picture.as_raw().as_chunks::<4>();
        let see_through = pixels.iter().any(|p| p[3] < 250);
        let grey = pixels.iter().all(|&[r, g, b, _]| r == g && g == b);
        // In a picture smaller than the grid, neighbours share a pixel.
        let span = |i: usize, size: usize| {
            let from = i * size / CELLS;
            from..((i + 1) * size / CELLS).max(from + 1)
        };
        let mut cells = Vec::with_capacity(CELLS * CELLS);
        for row in 0..CELLS {
            for column in 0..CELLS {
                let mut sum = [0_u64; 4];
                let mut count = 0;
                for y in span(row, height) {
                    let columns = span(column, width);
                    let line = pixels.get(y * width + columns.start..y * width + columns.end);
                    for &[r, g, b, a] in line.unwrap_or(&[]) {
                        let a = u64::from(a);
                        for (sum, colour) in sum.iter_mut().zip([r, g, b]) {
                            *sum += u64::from(colour) * a;
                        }
                        sum[3] += a * 255;
                        count += 255;
                    }
                }
                cells.push(sum.map(|s| s as f32 / count.max(1) as f32));
            }
        }
        Look {
            width,
            height,
            cells,
            see_through,
            grey,
            profile,
            photo_data,
        }
    }

    /// The same picture on white paper.
    pub fn on_white(mut self) -> Look {
        for [r, g, b, a] in &mut self.cells {
            for colour in [r, g, b] {
                *colour += 255.0 - *a;
            }
            *a = 255.0;
        }
        self
    }

    pub fn is_same_as(&self, other: &Look, allowed: Allowed) -> bool {
        let differences: Vec<f32> = self
            .cells
            .iter()
            .zip(&other.cells)
            .map(|(a, b)| {
                let each = a.iter().zip(b).map(|(a, b)| (a - b).abs());
                each.fold(0.0, f32::max)
            })
            .collect();
        let wrong = differences
            .iter()
            .filter(|d| **d > allowed.one_cell)
            .count();
        let sum: f32 = differences.iter().sum();
        // One row of cells is 3 percent, so a picture that stops just before its end is noticed.
        wrong * 50 <= differences.len() && sum <= allowed.average * differences.len() as f32
    }
}

/// FFmpeg joins the tiles, turns the picture and hands it over as plain pixels.
fn through_ffmpeg(
    engines: &Engines,
    path: &Path,
    format: Format,
    cancel: &Cancel,
) -> Result<DynamicImage, LookError> {
    let streams = engines
        .run(Engine::Ffprobe)
        .args(["-v", "error", "-show_entries", "stream=index"])
        .args(["-of", "csv=p=0", "fd:"])
        .input(path)
        .read(cancel)?;
    let pixels = |filter: &[&str], cancel: &Cancel| {
        engines
            .run(Engine::Ffmpeg)
            .args(["-v", "error", "-nostdin", "-xerror", "-i", "fd:"])
            .args(filter.iter().copied())
            .args(["-frames:v", "1", "-f", "image2pipe", "-"])
            .input(path)
            .read(cancel)
    };
    // AVIF keeps the opacity as a second, grey picture.
    let two = String::from_utf8_lossy(&streams.stdout).lines().count() == 2;
    let see_through = [
        "-filter_complex",
        "[0:v:0][0:v:1]alphamerge,format=rgba",
        "-c:v",
        "pam",
    ];
    let said = if two && format == Format::Avif {
        pixels(&see_through, cancel)?
    } else {
        pixels(&["-c:v", "ppm"], cancel)?
    };
    Ok(image::load_from_memory_with_format(
        &said.stdout,
        ImageFormat::Pnm,
    )?)
}

fn find(bytes: &[u8], what: &[u8]) -> Option<usize> {
    bytes.windows(what.len()).position(|part| part == what)
}

/// HEIC and AVIF keep the colour profile in a box named `colr` with the type `prof`.
fn profile_in_container(bytes: &[u8]) -> Option<Vec<u8>> {
    let name = find(bytes, b"colrprof")?;
    let start = name.checked_sub(4)?;
    let size = u32::from_be_bytes(*bytes.get(start..)?.first_chunk()?) as usize;
    bytes.get(name + 8..start + size).map(<[u8]>::to_vec)
}

/// The other type of that box: two numbers for the colours and for the brightness.
pub(crate) fn colour_numbers(start: &[u8]) -> Option<(u16, u16)> {
    if find(start, b"colrprof").is_some() {
        return None;
    }
    let numbers = start.get(find(start, b"colrnclx")? + 8..)?;
    let &[a, b, c, d] = numbers.first_chunk()?;
    Some((u16::from_be_bytes([a, b]), u16::from_be_bytes([c, d])))
}

/// The data of a photo can lie anywhere in the container, so this looks for its first bytes.
fn exif_in_container(bytes: &[u8]) -> bool {
    let is_start = |part: &[u8]| part == b"MM\0*" || part == b"II*\0";
    let mut starts = bytes
        .windows(4)
        .enumerate()
        .filter(|(_, part)| is_start(part));
    starts.any(|(at, _)| is_photo_data(&bytes[at..]))
}

/// EXIF and TIFF start with the same kind of list. This looks in it for a date, camera or place.
fn is_photo_data(tiff: &[u8]) -> bool {
    const CAMERA: u16 = 0x0110;
    const DATE: u16 = 0x0132;
    const PLACE: u16 = 0x8825;
    let big = tiff.starts_with(b"MM");
    let two = |at: usize| {
        let pair = *tiff.get(at..)?.first_chunk()?;
        Some(if big {
            u16::from_be_bytes(pair)
        } else {
            u16::from_le_bytes(pair)
        })
    };
    let four = |at: usize| {
        let all = *tiff.get(at..)?.first_chunk()?;
        Some(if big {
            u32::from_be_bytes(all)
        } else {
            u32::from_le_bytes(all)
        })
    };
    let Some(list) = four(4).map(|at| at as usize) else {
        return false;
    };
    let length = two(list).unwrap_or(0);
    (0..usize::from(length))
        .filter_map(|i| two(list + 2 + i * 12))
        .any(|tag| [CAMERA, DATE, PLACE].contains(&tag))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgba, RgbaImage};

    fn drawn(change: impl Fn(u32, u32, [u8; 4]) -> [u8; 4]) -> Look {
        let picture = RgbaImage::from_fn(200, 150, |x, y| {
            Rgba(change(x, y, [x as u8, y as u8, 90, 255]))
        });
        Look::new(picture.into(), None, false)
    }

    #[test]
    fn small_losses_pass_and_wrong_pictures_do_not() {
        let original = drawn(|_, _, p| p);
        let blurred = drawn(|x, y, [r, g, b, a]| [r ^ (x % 8) as u8, g ^ (y % 8) as u8, b, a]);
        assert!(original.is_same_as(&blurred, Allowed::LITTLE));

        // What engines have really been seen to write: a grey end, black, a turn, wrong channels.
        let cut = drawn(|_, y, p| if y > 143 { [128, 128, 128, 255] } else { p });
        let black = drawn(|_, _, _| [0, 0, 0, 255]);
        let upside_down = drawn(|x, y, [_, _, b, a]| [199 - x as u8, 149 - y as u8, b, a]);
        let swapped = drawn(|_, _, [r, g, b, a]| [b, g, r, a]);
        let clear = drawn(|_, _, [r, g, b, _]| [r, g, b, 0]);
        for (name, wrong) in [
            ("cut", cut),
            ("black", black),
            ("upside down", upside_down),
            ("swapped", swapped),
            ("clear", clear),
        ] {
            assert!(!original.is_same_as(&wrong, Allowed::LITTLE), "{name}");
        }
    }

    #[test]
    fn hidden_colours_do_not_count() {
        let red_hole = drawn(|x, _, p| if x < 50 { [255, 0, 0, 0] } else { p });
        let black_hole = drawn(|x, _, p| if x < 50 { [0, 0, 0, 0] } else { p });
        assert!(red_hole.is_same_as(&black_hole, Allowed::LITTLE));
        let white = drawn(|x, _, p| if x < 50 { [255; 4] } else { p });
        assert!(red_hole.on_white().is_same_as(&white, Allowed::LITTLE));
    }

    #[test]
    fn photo_data_is_found_in_both_byte_orders() {
        let entry = |tag: u16| {
            [
                &[1, 0][..],
                &tag.to_le_bytes(),
                &[2, 0, 1, 0, 0, 0, 0, 0, 0, 0],
            ]
            .concat()
        };
        let file = |tag| [&b"II*\0\x08\0\0\0"[..], &entry(tag)].concat();
        assert!(is_photo_data(&file(0x8825)));
        assert!(!is_photo_data(&file(0x0112)));
        assert!(is_photo_data(
            b"MM\0*\0\0\0\x08\0\x01\x01\x10\0\x02\0\0\0\x01\0\0\0\0"
        ));
        assert!(!is_photo_data(b"MM\0*\xff\xff\xff\xff"));
        assert!(!is_photo_data(b""));
    }
}
