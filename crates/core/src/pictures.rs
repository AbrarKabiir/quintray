//! The adapter for ImageMagick, which converts pictures.

use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

use tempfile::TempDir;

use crate::convert::{Job, Passed, Problem, Stage};
use crate::engines::{Engine, Engines};
use crate::formats::Format::{self, Avif, Bmp, Heic, Jpg, Png, Tiff, Webp};
use crate::look::{Allowed, Look, LookError, colour_numbers};
use crate::output::check_space;
use crate::process::{Cancel, Run};

/// Below this many pixels a picture is more likely an icon than a photo.
const SMALL: u64 = 256 * 256;

/// Where a picture's colours come from, and so what has to happen to them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Colours {
    /// Red, green and blue. They stay as they are, together with their profile.
    Keep,
    /// The container says "Display P3" with a number. The new file needs a real profile.
    NameP3,
    /// Ink colours, or a format that has no place for a profile.
    ToSrgb,
}

pub(crate) fn convert(job: &mut Job) -> Result<Passed, Problem> {
    let Job {
        engines, from, to, ..
    } = *job;
    (job.on_stage)(Stage::Converting(0.0));
    let work = own_folder(engines)?;

    let facts = probe(engines, job.input, from, work.path(), job.cancel)?;
    let pixels = facts.width * facts.height;
    let bytes_per_pixel = if matches!(to, Png | Tiff | Bmp) { 4 } else { 1 };
    let folder = job.output.parent().unwrap_or(Path::new("."));
    check_space(folder, pixels * bytes_per_pixel)?;

    let before = look(engines, job.input, from, job.cancel)?;

    let colours = colours(job.input, from, to, &facts)?;
    let log = engines
        .run(Engine::ImageMagick)
        .env("MAGICK_TEMPORARY_PATH", work.path())
        .args([format!("{}:-[0]", coder(from))])
        .args(plan(to, colours, pixels <= SMALL))
        .args([format!("{}:-", coder(to))])
        .input(job.input)
        .save_to(job.output)
        .finish(job.cancel)
        .map_err(|e| Problem::from_run(e, Engine::ImageMagick))?;
    if tells_of_damage(&log) {
        return Err(Problem::Damaged(log));
    }

    (job.on_stage)(Stage::Checking);
    verify(job, before, colours, facts.pages)
}

/// Looks at a picture that a person brought.
pub(crate) fn look(
    engines: &Engines,
    input: &Path,
    from: Format,
    cancel: &Cancel,
) -> Result<Look, Problem> {
    Look::of(engines, input, from, cancel).map_err(|e| match e {
        LookError::Run(e) => Problem::from_run(e, Engine::Ffmpeg),
        LookError::Decode(image::ImageError::Unsupported(_) | image::ImageError::Limits(_)) => {
            Problem::Unsupported(
                "Quintray cannot check this rare kind of picture, so it leaves it.",
            )
        }
        LookError::Decode(e) => Problem::Damaged(e.to_string()),
    })
}

/// Looks at a picture that Quintray made. If it does not open, that is no fault of the original.
pub(crate) fn look_at_new(
    engines: &Engines,
    path: &Path,
    format: Format,
    cancel: &Cancel,
) -> Result<Look, Problem> {
    Look::of(engines, path, format, cancel).map_err(|e| match e {
        LookError::Run(crate::process::RunError::Failed { log, .. }) => Problem::CheckFailed(log),
        LookError::Run(e) => Problem::from_run(e, Engine::Ffmpeg),
        LookError::Decode(e) => Problem::CheckFailed(e.to_string()),
    })
}

/// Everything that is written into a picture goes, but the colour profile stays.
pub(crate) const ONLY_PROFILE: [&str; 2] = ["+profile", "!icc,*"];

/// All that ImageMagick finds in the notes of a picture, one in each line.
pub(crate) fn notes(
    engines: &Engines,
    path: &Path,
    format: Format,
    cancel: &Cancel,
) -> Result<String, Problem> {
    let work = own_folder(engines)?;
    let said = page_run(engines, &work)
        .args([&format!("{}:-[0]", coder(format)), "-ping"])
        .args(["-format", "%[EXIF:*]", "info:"])
        .input(path)
        .read(cancel)
        .map_err(|e| Problem::from_run(e, Engine::ImageMagick))?;
    Ok(String::from_utf8_lossy(&said.stdout).into_owned())
}

/// Writes the picture to a new file. `settings` come last, so they win against the usual ones.
pub(crate) fn write(
    engines: &Engines,
    (input, from): (&Path, Format),
    (path, to): (&Path, Format),
    (colours, settings): (Colours, &[String]),
    work: &Path,
    cancel: &Cancel,
) -> Result<(), Problem> {
    File::create_new(path)?;
    let log = engines
        .run(Engine::ImageMagick)
        .env("MAGICK_TEMPORARY_PATH", work)
        .args([format!("{}:-[0]", coder(from))])
        .args(plan(to, colours, false))
        .args(settings)
        .args([format!("{}:-", coder(to))])
        .input(input)
        .save_to(path)
        .finish(cancel)
        .map_err(|e| Problem::from_run(e, Engine::ImageMagick))?;
    if tells_of_damage(&log) {
        return Err(Problem::Damaged(log));
    }
    Ok(())
}

/// A photo from inside a PDF. The PDF knows how it lies and what its colours mean, so nothing about
/// that is changed or written down.
pub(crate) fn write_plain_jpg(
    engines: &Engines,
    (input, is_jpg): (&Path, bool),
    path: &Path,
    ((width, height), quality, grey): ((u32, u32), u8, bool),
    cancel: &Cancel,
) -> Result<(), Problem> {
    let work = own_folder(engines)?;
    File::create_new(path)?;
    let log = page_run(engines, &work)
        .args([if is_jpg { "jpg:-" } else { "png:-" }])
        .args(["-resize", &format!("{width}x{height}!"), "-strip"])
        .args(["-type", if grey { "Grayscale" } else { "TrueColor" }])
        .args(["-quality", &quality.to_string(), "jpg:-"])
        .input(input)
        .save_to(path)
        .finish(cancel)
        .map_err(|e| Problem::from_run(e, Engine::ImageMagick))?;
    if tells_of_damage(&log) {
        return Err(Problem::Damaged(log));
    }
    Ok(())
}

/// The picture upright, in the usual colours and exactly this large.
pub(crate) fn draw(
    engines: &Engines,
    input: &Path,
    from: Format,
    (width, height): (u32, u32),
    cancel: &Cancel,
) -> Result<image::RgbImage, Problem> {
    let work = own_folder(engines)?;
    let said = page_run(engines, &work)
        .args([format!("{}:-[0]", coder(from))])
        .args(plan(Bmp, Colours::ToSrgb, false))
        .args(["-resize", &format!("{width}x{height}!"), "png:-"])
        .input(input)
        .read(cancel)
        .map_err(|e| Problem::from_run(e, Engine::ImageMagick))?;
    if tells_of_damage(&said.log) {
        return Err(Problem::Damaged(said.log));
    }
    let picture = image::load_from_memory_with_format(&said.stdout, image::ImageFormat::Png);
    Ok(picture
        .map_err(|e| Problem::Damaged(e.to_string()))?
        .into_rgb8())
}

/// A small JPG of a picture, upright and in the usual colours, only to look at.
pub(crate) fn small(
    engines: &Engines,
    input: &Path,
    from: Format,
    longest: u32,
    cancel: &Cancel,
) -> Result<Vec<u8>, Problem> {
    let work = own_folder(engines)?;
    let said = page_run(engines, &work)
        .args([format!("{}:-[0]", coder(from))])
        .args(plan(Bmp, Colours::ToSrgb, false))
        .args(["-resize", &format!("{longest}x{longest}>")])
        .args(["-quality", "80", "jpg:-"])
        .input(input)
        .read(cancel)
        .map_err(|e| Problem::from_run(e, Engine::ImageMagick))?;
    if said.stdout.is_empty() {
        return Err(Problem::Damaged(said.log));
    }
    Ok(said.stdout)
}

/// The settings that make a page easy to read. The brightest spots nearby are taken for the paper,
/// and dividing by them removes shadows. After it the paper is white everywhere.
const EVEN_LIGHT: [&str; 20] = [
    "-colorspace",
    "Gray",
    "-set",
    "option:size-now",
    "%wx%h",
    "(",
    "+clone",
    "-resize",
    "12.5%",
    "-statistic",
    "Maximum",
    "7x7",
    "-blur",
    "0x6",
    "-resize",
    "%[size-now]!",
    ")",
    "-compose",
    "Divide_Src",
    "-composite",
];

/// A grey picture of a page, upright by its own notes and without shadows. Goes to a new PNG.
pub(crate) fn even_light(
    engines: &Engines,
    input: &Path,
    from: Format,
    to: &Path,
    cancel: &Cancel,
) -> Result<(), Problem> {
    // About 350 pixels for each inch of an A4 page. More does not help the reader.
    const LARGEST: &str = "4200x4200>";
    let work = own_folder(engines)?;
    let run = page_run(engines, &work)
        .args([format!("{}:-[0]", coder(from))])
        .args(plan(Bmp, Colours::ToSrgb, false))
        .args(["-resize", LARGEST])
        .args(EVEN_LIGHT);
    let log = save_page(run, input, to, cancel)?;
    if tells_of_damage(&log) {
        return Err(Problem::Damaged(log));
    }
    Ok(())
}

/// By how many degrees the lines on this page have to be turned to the right to be level.
pub(crate) fn skew(engines: &Engines, page: &Path, cancel: &Cancel) -> Result<f32, Problem> {
    let work = own_folder(engines)?;
    let said = page_run(engines, &work)
        .args(["png:-", "-resize", "1600x1600>", "-deskew", "40%"])
        .args(["-format", "%[deskew:angle]", "info:"])
        .input(page)
        .read(cancel)
        .map_err(|e| Problem::from_run(e, Engine::ImageMagick))?;
    let angle = String::from_utf8_lossy(&said.stdout).trim().parse();
    // It says nothing for an empty page.
    Ok(angle.unwrap_or_default())
}

/// Turns a page to the right around its middle. The paper gets larger, so that no corner is lost.
pub(crate) fn turn(
    engines: &Engines,
    page: &Path,
    degrees: f32,
    to: &Path,
    cancel: &Cancel,
) -> Result<(), Problem> {
    let work = own_folder(engines)?;
    let run = page_run(engines, &work)
        .args(["png:-", "-background", "white"])
        .args(["-rotate", &degrees.to_string()]);
    save_page(run, page, to, cancel).map(drop)
}

/// ImageMagick puts large pictures into files while it works, and leaves them there when it is
/// stopped. So each run gets a folder that disappears with it.
pub(crate) fn own_folder(engines: &Engines) -> Result<TempDir, Problem> {
    Ok(tempfile::Builder::new()
        .prefix("quintray-")
        .tempdir_in(engines.scratch())?)
}

fn page_run(engines: &Engines, work: &TempDir) -> Run {
    engines
        .run(Engine::ImageMagick)
        .env("MAGICK_TEMPORARY_PATH", work.path())
}

/// The next program reads it at once, so it is packed quickly and not well.
fn save_page(run: Run, from: &Path, to: &Path, cancel: &Cancel) -> Result<String, Problem> {
    File::create_new(to)?;
    run.args(["+repage", "-strip", "-depth", "8"])
        .args(["-define", "png:compression-level=1", "png:-"])
        .input(from)
        .save_to(to)
        .finish(cancel)
        .map_err(|e| Problem::from_run(e, Engine::ImageMagick))
}

pub(crate) struct Facts {
    width: u64,
    height: u64,
    pub pages: u64,
    colour_space: String,
}

/// Reads only the start of the file. A picture that cannot be opened at all fails here.
pub(crate) fn probe(
    engines: &Engines,
    input: &Path,
    from: Format,
    work: &Path,
    cancel: &Cancel,
) -> Result<Facts, Problem> {
    let said = engines
        .run(Engine::ImageMagick)
        .env("MAGICK_TEMPORARY_PATH", work)
        .args([&format!("{}:-", coder(from)), "-ping"])
        .args(["-format", "%w %h %n %[colorspace]\n", "info:"])
        .input(input)
        .read(cancel)
        .map_err(|e| Problem::from_run(e, Engine::ImageMagick))?;
    let text = String::from_utf8_lossy(&said.stdout);
    let words: Vec<&str> = text.split_whitespace().take(4).collect();
    let number = |i: usize| words.get(i).and_then(|w: &&str| w.parse().ok());
    match (number(0), number(1), number(2), words.get(3)) {
        (Some(width), Some(height), Some(pages), Some(colour_space)) => Ok(Facts {
            width,
            height,
            pages,
            colour_space: (*colour_space).to_owned(),
        }),
        _ => Err(Problem::Damaged(said.log)),
    }
}

pub(crate) fn colours(
    input: &Path,
    from: Format,
    to: Format,
    facts: &Facts,
) -> Result<Colours, Problem> {
    const P3: u16 = 12;
    const HDR: [u16; 2] = [16, 18];
    let mut p3 = false;
    if matches!(from, Heic | Avif) {
        let mut start = Vec::new();
        File::open(input)
            .and_then(|file| file.take(256 * 1024).read_to_end(&mut start))
            .map_err(Problem::Input)?;
        if let Some((primaries, brightness)) = colour_numbers(&start) {
            if HDR.contains(&brightness) {
                return Err(Problem::Unsupported(
                    "This is an HDR picture. Quintray cannot keep its colours right yet, so it leaves it.",
                ));
            }
            p3 = primaries == P3;
        }
    }
    let known = ["sRGB", "Gray", "RGB"].contains(&facts.colour_space.as_str());
    Ok(match (known, p3) {
        _ if to == Bmp => Colours::ToSrgb,
        (false, _) => Colours::ToSrgb,
        (true, true) => Colours::NameP3,
        (true, false) => Colours::Keep,
    })
}

/// The settings for one conversion. Both profiles lie in the engine's own folder.
fn plan(to: Format, colours: Colours, small: bool) -> Vec<&'static str> {
    let mut args = vec!["-auto-orient", "+repage"];
    match colours {
        Colours::Keep => {}
        Colours::NameP3 => args.extend(["-profile", "icc:display-p3.icc"]),
        // The first uses the file's own profile. The second helps when there is none.
        Colours::ToSrgb => args.extend(["-profile", "icc:srgb.icc", "-colorspace", "sRGB"]),
    }
    if matches!(to, Jpg | Bmp) {
        args.extend(["-background", "white", "-alpha", "remove", "-alpha", "off"]);
    }
    args.extend(match to {
        // Losses that do not show in a photo do show in an icon.
        Jpg if small => &["-quality", "98"][..],
        Jpg => &["-quality", "92"],
        Webp if small => &["-define", "webp:lossless=true"],
        Webp => &["-quality", "90"],
        Avif if small => &["-quality", "90", "-define", "heic:chroma=444"],
        Avif => &["-quality", "75", "-define", "heic:speed=8"],
        // Four times as fast as the normal setting, and not larger.
        Png => &[
            "-define",
            "png:compression-level=4",
            "-define",
            "png:compression-filter=5",
        ],
        Tiff => &["-compress", "lzw"],
        Bmp => &["-strip"],
        _ => &[],
    });
    args
}

/// The name of a format in ImageMagick. With it the engine never guesses from the content.
fn coder(format: Format) -> &'static str {
    match format {
        Bmp => "bmp3",
        other => other.extension(),
    }
}

/// ImageMagick reports success for a photo that ends in the middle, and only warns.
fn tells_of_damage(log: &str) -> bool {
    let log = log.to_lowercase();
    [
        "premature end",
        "truncated",
        "unexpected end",
        "insufficient image data",
        "not enough",
        "bad huffman",
        "found marker",
        "crc error",
        "incorrect data check",
        "decoding error",
    ]
    .iter()
    .any(|words| log.contains(words))
}

/// Opens the new file with a different decoder and compares it with the original.
fn verify(job: &Job, before: Look, colours: Colours, pages: u64) -> Result<Passed, Problem> {
    let to = job.to;
    let failed = |why: &str| Problem::CheckFailed(why.to_owned());
    let after = look_at_new(job.engines, job.output, to, job.cancel)?;

    let mut notes = Vec::new();
    if pages > 1 {
        notes.push(format!(
            "Only the first of {pages} pictures in this file was converted."
        ));
    }
    let see_through = before.see_through;
    let mut hoped = before;
    if matches!(to, Jpg | Bmp) && see_through {
        hoped = hoped.on_white();
        notes.push(format!(
            "{} has no see-through parts, so they are white now.",
            to.name()
        ));
    }
    if hoped.photo_data && !after.photo_data {
        notes.push(format!(
            "The date, camera and place of the photo are not in the {}.",
            to.name()
        ));
    }

    if (after.width, after.height) != (hoped.width, hoped.height) {
        return Err(failed("the size is wrong"));
    }
    let allowed = match colours {
        Colours::ToSrgb => Allowed::OTHER_PROFILE,
        _ => Allowed::LITTLE,
    };
    if !hoped.is_same_as(&after, allowed) {
        return Err(failed("it shows a different picture"));
    }
    let profile_is_right = match colours {
        Colours::ToSrgb => true,
        // A grey picture looks the same with any of these profiles, and PNG refuses them for it.
        _ if hoped.grey => true,
        Colours::NameP3 => after.profile.is_some(),
        Colours::Keep => after.profile == hoped.profile,
    };
    if !profile_is_right {
        return Err(failed("the colour profile is missing"));
    }
    if to == Jpg && !ends_with(job.output, b"\xff\xd9")? {
        return Err(failed("the end is missing"));
    }
    let (width, height) = (after.width, after.height);
    Ok(Passed {
        proof: format!("Checked. Opens at {width} × {height}, same as the original."),
        notes,
    })
}

fn ends_with(path: &Path, end: &[u8]) -> io::Result<bool> {
    Ok(std::fs::read(path)?.ends_with(end))
}
