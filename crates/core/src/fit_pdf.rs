//! Makes a PDF fit by saving the photos inside it with fewer pixels. Words, lines and links are not
//! touched, and a page never becomes a picture.
//!
//! qpdf replaces the stored photo itself (ADR 20). So a photo that is used on ten pages is changed
//! once, and one that lies inside a group is found too.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::{fs, thread};

use image::{DynamicImage, GrayImage, RgbImage};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use tempfile::TempDir;

use crate::convert::{Done, Problem, Stage};
use crate::engines::{Engine, Engines};
use crate::fit::Job;
use crate::output::{check_space, size};
use crate::pages::{ask_qpdf, notes_about, open, qpdf};
use crate::pdf::{self, Page};
use crate::process::Cancel;
use crate::{pictures, sys};

/// How many photos are made smaller at the same time.
const LANES: usize = 4;
/// Fewer pixels than this is a logo or a line, and not a photo.
const SMALL: u64 = 200 * 200;

/// Everything that was not packed yet gets packed.
const PACKED: [&str; 4] = [
    "--compress-streams=y",
    "--compression-level=9",
    "--object-streams=generate",
    "--remove-unreferenced-resources=yes",
];

/// One step on the way down: so many dots for each inch of the page, and how well a JPG is saved.
#[derive(Debug, Clone, Copy)]
struct Level {
    dpi: u16,
    quality: u8,
}

/// From hardly any difference to clearly soft.
const LEVELS: [Level; 11] = [
    Level::new(300, 85),
    Level::new(250, 82),
    Level::new(220, 80),
    Level::new(200, 75),
    Level::new(170, 72),
    Level::new(150, 70),
    Level::new(130, 65),
    Level::new(110, 60),
    Level::new(96, 55),
    Level::new(80, 50),
    Level::new(72, 40),
];

impl Level {
    const fn new(dpi: u16, quality: u8) -> Self {
        Level { dpi, quality }
    }

    fn in_words(self) -> String {
        let use_ = match self.dpi {
            200.. => "Good in print.",
            110.. => "Good on a screen.",
            _ => "They look soft. The text stays sharp.",
        };
        format!(
            "A photo as large as a page has {} dots for each inch now. {use_}",
            self.dpi
        )
    }
}

/// A photo inside the PDF that can be replaced safely.
struct Photo {
    /// Its name in qpdf's JSON: "obj:27 0 R".
    key: String,
    dict: Map<String, Value>,
    width: u32,
    height: u32,
    grey: bool,
    bytes: u64,
    /// The photo by itself, as JPG or PNG.
    file: PathBuf,
    is_jpg: bool,
}

/// What qpdf says about the inside of a PDF.
#[derive(Deserialize)]
struct Inside {
    qpdf: (Head, BTreeMap<String, Object>),
}

#[derive(Deserialize)]
struct Head {
    pdfversion: String,
    maxobjectid: u64,
}

#[derive(Deserialize)]
struct Object {
    stream: Option<Stream>,
    value: Option<Value>,
}

#[derive(Deserialize)]
struct Stream {
    dict: Map<String, Value>,
}

struct Maker<'a, 'b> {
    job: &'a mut Job<'b>,
    /// The PDF packed as well as it goes. Each try starts from it, so the text is packed only once.
    packed: PathBuf,
    head: Head,
    photos: Vec<Photo>,
    /// The longest side of the largest page, in inches.
    longest: f32,
    work: TempDir,
    tries: u32,
}

/// A whole PDF that was tried.
struct Made {
    path: PathBuf,
    bytes: u64,
    /// `None` when the photos are as they were.
    level: Option<Level>,
}

pub(crate) fn make(job: &mut Job) -> Result<Done, Problem> {
    let before = fs::metadata(job.input()).map_err(Problem::Input)?.len();
    let Some(most) = job.most() else {
        return Err(Problem::Unsupported(
            "This limit is a width, and a PDF has none. Choose a limit with a size.",
        ));
    };
    let inputs = [job.input().to_owned()];
    let originals = open(job.engines, &inputs, job.cancel, job.on_stage)?;
    if before <= most && !job.wish.or_smallest {
        return Err(Problem::FitsAlready);
    }
    let hoped: &[Page] = originals.first().map_or(&[], |pdf| &pdf.pages);
    let work = tempfile::Builder::new()
        .prefix("quintray-fit-")
        .tempdir_in(job.engines.scratch())?;
    check_space(job.engines.scratch(), before * 2)?;

    let packed = work.path().join("packed.pdf");
    let mut args = vec![sys::any_length(job.input())?, "--recompress-flate".into()];
    args.extend(PACKED.map(OsString::from));
    args.push(sys::any_length(&packed)?);
    qpdf(job.engines, &args, job.cancel)?;
    job.tried(1);
    let inside = look_inside(job, &packed)?;
    let (photos, left_alone) = photos(job, &packed, &inside, work.path())?;
    let sides = hoped.iter().map(|page| page.width.max(page.height));
    let mut maker = Maker {
        longest: sides.fold(1.0, f32::max) / 72.0,
        head: inside.qpdf.0,
        job,
        photos,
        packed,
        work,
        tries: 1,
    };
    let made = maker.search(most, before)?;
    let Maker { job, work, .. } = maker;

    check_space(&job.folder, made.bytes)?;
    let output = job.output("pdf")?;
    fs::copy(&made.path, output.partial())?;
    drop(work);
    (job.on_stage)(Stage::Checking);
    pdf::check(job.engines, output.partial(), hoped, job.cancel)?;

    let mut notes = notes_about(&inputs, &originals, "");
    notes.extend(made.level.map(Level::in_words));
    if left_alone > 0 && made.level.is_some() {
        notes.push(match left_alone {
            1 => "One picture is of a rare kind, so it was left as it was.".to_owned(),
            n => format!("{n} pictures are of a rare kind, so they were left as they were."),
        });
    }
    notes.extend(job.note_if_above(made.bytes));
    job.stop_if_cancelled()?;
    Ok(Done {
        path: output.finish()?,
        proof: format!(
            "{} instead of {}. Every page compared with the original.",
            size(made.bytes),
            size(before)
        ),
        notes,
        bytes: Some(made.bytes),
        ..Done::default()
    })
}

impl Maker<'_, '_> {
    /// Finds the best level that fits. Each one is made and weighed, never estimated.
    fn search(&mut self, most: u64, before: u64) -> Result<Made, Problem> {
        let packed = Made {
            path: self.packed.clone(),
            bytes: fs::metadata(&self.packed)?.len(),
            level: None,
        };
        if packed.bytes <= most {
            return Ok(packed);
        }
        let mut smallest = packed;
        let mut best = None;
        let (mut from, mut to) = (0, LEVELS.len());
        while from < to {
            let middle = usize::midpoint(from, to);
            let made = self.write(LEVELS[middle])?;
            if made.bytes <= most {
                to = middle;
                best = Some(made);
            } else {
                from = middle + 1;
                if made.bytes < smallest.bytes {
                    smallest = made;
                }
            }
        }
        match best {
            Some(best) => Ok(best),
            None if smallest.bytes >= before => Err(Problem::NotSmaller),
            None if self.job.wish.or_smallest => Ok(smallest),
            None => Err(Problem::CannotFit {
                smallest: smallest.bytes,
            }),
        }
    }

    fn write(&mut self, level: Level) -> Result<Made, Problem> {
        let folder = self.work.path().join(format!("try-{}", self.tries));
        fs::create_dir(&folder)?;
        let changes = self.smaller_photos(level, &folder)?;
        let path = folder.join("made.pdf");
        let mut args: Vec<OsString> = vec![sys::any_length(&self.packed)?];
        if !changes.is_empty() {
            let list = folder.join("changes.json");
            let head = json!({
                "jsonversion": 2,
                "pdfversion": self.head.pdfversion,
                "pushedinheritedpageresources": false,
                "calledgetallpages": false,
                "maxobjectid": self.head.maxobjectid,
            });
            let all = json!({ "version": 2, "parameters": { "decodelevel": "none" }, "qpdf": [head, changes] });
            fs::write(&list, all.to_string())?;
            let mut arg = OsString::from("--update-from-json=");
            arg.push(sys::any_length(&list)?);
            args.push(arg);
        }
        args.extend(PACKED.map(OsString::from));
        args.push(sys::any_length(&path)?);
        qpdf(self.job.engines, &args, self.job.cancel)?;
        self.tries += 1;
        self.job.tried(self.tries);
        let bytes = fs::metadata(&path)?.len();
        Ok(Made {
            path,
            bytes,
            level: Some(level),
        })
    }

    /// The new entry of each photo that gets smaller. One that would grow stays as it is.
    fn smaller_photos(&self, level: Level, folder: &Path) -> Result<Map<String, Value>, Problem> {
        // The job itself also holds the way to tell the window something. That belongs to one thread,
        // so the lanes get only what they need.
        let (engines, cancel) = (self.job.engines, self.job.cancel);
        let (photos, longest) = (&self.photos, self.longest);
        let next = AtomicUsize::new(0);
        let changes = Mutex::new(Map::new());
        let work = &|| -> Result<(), Problem> {
            while let Some(photo) = photos.get(next.fetch_add(1, Ordering::Relaxed)) {
                if let Some(entry) = photo.smaller(engines, longest, level, folder, cancel)? {
                    let mut changes = changes.lock().unwrap_or_else(|e| e.into_inner());
                    changes.insert(photo.key.clone(), entry);
                }
            }
            Ok(())
        };
        thread::scope(|scope| {
            let lanes: Vec<_> = (0..LANES).map(|_| scope.spawn(work)).collect();
            lanes.into_iter().try_for_each(|lane| {
                let stopped = || Err(Problem::Stuck(Engine::ImageMagick));
                lane.join().unwrap_or_else(|_| stopped())
            })
        })?;
        Ok(changes.into_inner().unwrap_or_else(|e| e.into_inner()))
    }
}

impl Photo {
    /// The photo again with fewer pixels. `None` when it would not get smaller.
    fn smaller(
        &self,
        engines: &Engines,
        longest: f32,
        level: Level,
        folder: &Path,
        cancel: &Cancel,
    ) -> Result<Option<Value>, Problem> {
        let most = (longest * f32::from(level.dpi)).max(1.0);
        let share = (most / self.width.max(self.height) as f32).min(1.0);
        let whole = |side: u32| ((side as f32 * share).round() as u32).max(1);
        let (width, height) = (whole(self.width), whole(self.height));
        let name: String = self
            .key
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .collect();
        let path = folder.join(name + ".jpg");
        pictures::write_plain_jpg(
            engines,
            (&self.file, self.is_jpg),
            &path,
            ((width, height), level.quality, self.grey),
            cancel,
        )?;
        if fs::metadata(&path)?.len() >= self.bytes {
            fs::remove_file(path)?;
            return Ok(None);
        }
        let mut dict = self.dict.clone();
        for gone in ["/Length", "/DecodeParms"] {
            dict.remove(gone);
        }
        dict.insert("/Width".into(), width.into());
        dict.insert("/Height".into(), height.into());
        dict.insert("/BitsPerComponent".into(), 8.into());
        dict.insert("/Filter".into(), "/DCTDecode".into());
        // qpdf reads the file itself. Its path has no letters that we did not choose.
        Ok(Some(
            json!({ "stream": { "dict": dict, "datafile": path } }),
        ))
    }
}

fn look_inside(job: &Job, pdf: &Path) -> Result<Inside, Problem> {
    let args = [
        "--json=2".into(),
        "--json-key=qpdf".into(),
        "--json-stream-data=none".into(),
        sys::any_length(pdf)?,
    ];
    let said = ask_qpdf(job.engines, &args, job.cancel)?;
    serde_json::from_slice(&said.stdout).map_err(|error| Problem::Damaged(error.to_string()))
}

/// Takes every photo out that can be replaced, and counts the pictures that cannot.
fn photos(
    job: &Job,
    pdf: &Path,
    inside: &Inside,
    work: &Path,
) -> Result<(Vec<Photo>, usize), Problem> {
    let objects = &inside.qpdf.1;
    let is = |dict: &Map<String, Value>, key: &str, value: &str| {
        dict.get(key).and_then(Value::as_str) == Some(value)
    };
    // The see-through parts of a picture are a picture of their own. They stay sharp.
    let masks: Vec<&str> = objects
        .values()
        .filter_map(|object| object.stream.as_ref())
        .flat_map(|stream| ["/SMask", "/Mask"].map(|key| stream.dict.get(key)))
        .filter_map(|mask| mask?.as_str())
        .collect();
    let mut photos = Vec::new();
    let mut left_alone = 0;
    for (key, object) in objects {
        let Some(Stream { dict }) = &object.stream else {
            continue;
        };
        let reference = key.trim_start_matches("obj:");
        if !is(dict, "/Subtype", "/Image") || masks.contains(&reference) {
            continue;
        }
        let number = |key: &str| dict.get(key).and_then(Value::as_u64).unwrap_or(0);
        let (width, height) = (number("/Width"), number("/Height"));
        if width * height < SMALL {
            continue;
        }
        let photo = match can_be_replaced(dict, objects) {
            Some(grey) => take_out(job, (pdf, work), key, dict, (width, height), grey)?,
            None => None,
        };
        match photo {
            Some(photo) => photos.push(photo),
            None => left_alone += 1,
        }
    }
    Ok((photos, left_alone))
}

/// `Some(true)` for a grey photo and `Some(false)` for one in colour. `None` when a JPG in its place
/// could look different: ink, palettes, black and white, and colours that stand for a hole.
fn can_be_replaced(dict: &Map<String, Value>, objects: &BTreeMap<String, Object>) -> Option<bool> {
    let plain = dict.get("/BitsPerComponent").and_then(Value::as_u64) == Some(8)
        && dict.get("/ImageMask").is_none_or(|mask| mask == false)
        && !matches!(dict.get("/Mask"), Some(Value::Array(_)));
    let filters = match dict.get("/Filter") {
        None => Vec::new(),
        Some(Value::Array(all)) => all.iter().filter_map(Value::as_str).collect(),
        Some(one) => one.as_str().into_iter().collect(),
    };
    let known = [
        "/DCTDecode",
        "/FlateDecode",
        "/LZWDecode",
        "/RunLengthDecode",
        "/ASCII85Decode",
        "/ASCIIHexDecode",
    ];
    if !plain || !filters.iter().all(|filter| known.contains(filter)) {
        return None;
    }
    // A mask that was mixed into the colours fits only pixel by pixel.
    let mask = dict.get("/SMask").and_then(Value::as_str);
    let mask = mask.and_then(|mask| objects.get(&format!("obj:{mask}")));
    if mask.is_some_and(|mask| {
        mask.stream
            .as_ref()
            .is_some_and(|s| s.dict.contains_key("/Matte"))
    }) {
        return None;
    }
    let follow = |value: &Value| -> Option<Value> {
        let text = value.as_str().filter(|text| text.ends_with(" R"));
        match text {
            Some(reference) => objects.get(&format!("obj:{reference}"))?.value.clone(),
            None => Some(value.clone()),
        }
    };
    let colours = follow(dict.get("/ColorSpace")?)?;
    let count = match &colours {
        Value::String(name) => match name.as_str() {
            "/DeviceRGB" => 3,
            "/DeviceGray" => 1,
            _ => return None,
        },
        Value::Array(parts) => match parts.first()?.as_str()? {
            "/CalRGB" => 3,
            "/CalGray" => 1,
            "/ICCBased" => {
                let profile = objects.get(&format!("obj:{}", parts.get(1)?.as_str()?))?;
                profile.stream.as_ref()?.dict.get("/N")?.as_u64()?
            }
            _ => return None,
        },
        _ => return None,
    };
    match count {
        1 => Some(true),
        3 => Some(false),
        _ => None,
    }
}

/// Puts one photo into a file of its own. `None` when its bytes are not what the PDF says.
fn take_out(
    job: &Job,
    (pdf, work): (&Path, &Path),
    key: &str,
    dict: &Map<String, Value>,
    (width, height): (u64, u64),
    grey: bool,
) -> Result<Option<Photo>, Problem> {
    let (Ok(width), Ok(height)) = (u32::try_from(width), u32::try_from(height)) else {
        return Ok(None);
    };
    let is_jpg = dict.get("/Filter").and_then(Value::as_str) == Some("/DCTDecode");
    let id = key
        .trim_start_matches("obj:")
        .trim_end_matches(" R")
        .replace(' ', ",");
    let form = if is_jpg {
        "--raw-stream-data"
    } else {
        "--filtered-stream-data"
    };
    let args = [
        format!("--show-object={id}").into(),
        form.into(),
        sys::any_length(pdf)?,
    ];
    let said = ask_qpdf(job.engines, &args, job.cancel)?;
    let file = work.join(format!("photo-{}", id.replace(',', "-")));
    if is_jpg {
        // The count of colours in the file has to be the one in the PDF.
        let kind = image::ImageReader::with_format(
            std::io::Cursor::new(&said.stdout),
            image::ImageFormat::Jpeg,
        );
        let fits = kind.into_decoder().is_ok_and(|decoder| {
            use image::ImageDecoder as _;
            let colours = decoder.color_type().channel_count();
            decoder.dimensions() == (width, height) && colours == if grey { 1 } else { 3 }
        });
        if !fits {
            return Ok(None);
        }
        fs::File::create_new(&file)?.write_all(&said.stdout)?;
    } else {
        let picture: Option<DynamicImage> = if grey {
            GrayImage::from_raw(width, height, said.stdout).map(Into::into)
        } else {
            RgbImage::from_raw(width, height, said.stdout).map(Into::into)
        };
        let Some(picture) = picture else {
            return Ok(None);
        };
        let saved = picture.save_with_format(&file, image::ImageFormat::Png);
        saved.map_err(|error| Problem::Damaged(error.to_string()))?;
    }
    Ok(Some(Photo {
        key: key.to_owned(),
        bytes: dict
            .get("/Length")
            .and_then(Value::as_u64)
            .unwrap_or(u64::MAX),
        dict: dict.clone(),
        width,
        height,
        grey,
        file,
        is_jpg,
    }))
}
