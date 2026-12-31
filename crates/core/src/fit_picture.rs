//! Finds the best quality at which a picture fits. First it gives up a little quality, and only then
//! pixels.

use std::fs;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use crate::clean;
use crate::convert::{Done, Problem, Stage};
use crate::fit::Job;
use crate::formats::Format::{self, Avif, Jpg, Png, Webp};
use crate::look::{Allowed, Look};
use crate::output::{check_space, size};
use crate::pictures::{self, Colours, ONLY_PROFILE};

/// So many times it may guess a smaller width. Each guess comes much closer than the one before.
const ROUNDS: u32 = 8;
/// Narrower than this, a photo is only a stamp.
const NARROWEST: u32 = 240;
/// Below this limit the notes that a camera writes would take room that the picture needs.
const NO_ROOM_FOR_NOTES: u64 = 300_000;

/// One way to write the picture.
#[derive(Debug, Clone, Copy)]
struct Shape {
    to: Format,
    width: u32,
    /// `None` is the usual one, or no loss at all for a PNG.
    quality: Option<u8>,
}

/// A picture that was written, still in the folder for half-done work.
struct Made {
    path: PathBuf,
    shape: Shape,
    bytes: u64,
}

struct Maker<'a, 'b> {
    job: &'a mut Job<'b>,
    from: Format,
    colours: Colours,
    work: TempDir,
    tries: u32,
    /// The size of the original.
    before: u64,
}

pub(crate) fn make(job: &mut Job, from: Format) -> Result<Done, Problem> {
    (job.on_stage)(Stage::Converting(0.0));
    let before_bytes = fs::metadata(job.input()).map_err(Problem::Input)?.len();
    let work = pictures::own_folder(job.engines)?;
    let facts = pictures::probe(job.engines, job.input(), from, work.path(), job.cancel)?;
    let before = pictures::look(job.engines, job.input(), from, job.cancel)?;
    let full = before.width as u32;
    let width = job.widest().map_or(full, |most| most.min(full));
    if width == full && job.has_room_for(before_bytes) {
        return Err(Problem::FitsAlready);
    }

    let mut maker = Maker {
        colours: pictures::colours(job.input(), from, Jpg, &facts)?,
        job,
        from,
        work,
        tries: 0,
        before: before_bytes,
    };
    let made = maker.search(width, before.see_through)?;
    let Maker { job, colours, .. } = maker;

    check_space(&job.folder, made.bytes)?;
    let output = job.output(made.shape.to.extension())?;
    let bytes = fs::read(&made.path)?;
    let to = made.shape.to;
    let bytes = if job.wish.clean {
        clean::tidy(bytes, to)
    } else {
        bytes
    };
    fs::write(output.partial(), &bytes)?;
    (job.on_stage)(Stage::Checking);
    let mut notes = Vec::new();
    if facts.pages > 1 {
        let pages = facts.pages;
        notes.push(format!("Only the first of {pages} pictures is in it."));
    }
    let after = check(job, output.partial(), made.shape, &before, colours)?;
    if job.wish.clean {
        clean::check(job, output.partial(), to, &after)?;
        notes.push("No place, time or camera is in it.".into());
    } else if before.photo_data && !after.photo_data {
        notes.push("The date, camera and place were left out to save room.".into());
    }
    notes.extend(job.note_if_above(made.bytes));
    job.stop_if_cancelled()?;
    Ok(Done {
        path: output.finish()?,
        proof: format!(
            "Checked. {} instead of {}, {} × {}.",
            size(made.bytes),
            size(before_bytes),
            after.width,
            after.height
        ),
        notes,
        bytes: Some(made.bytes),
        ..Done::default()
    })
}

impl Maker<'_, '_> {
    fn search(&mut self, width: u32, see_through: bool) -> Result<Made, Problem> {
        let to = match (self.from, see_through) {
            (Webp | Avif, _) => self.from,
            // A JPG would fill the see-through parts with white.
            (_, true) => Png,
            (Png, false) => {
                // A drawing often only has to be packed better.
                let made = self.write(Shape {
                    to: Png,
                    width,
                    quality: None,
                })?;
                if self.job.most().is_some_and(|most| made.bytes <= most) {
                    return Ok(made);
                }
                Jpg
            }
            _ => Jpg,
        };
        if self.job.most().is_none() {
            return self.write(Shape {
                to,
                width,
                quality: None,
            });
        }
        if to == Png {
            self.fewer_pixels(width)
        } else {
            self.less_quality(to, width)
        }
    }

    /// A PNG loses nothing, so only its width can give.
    fn fewer_pixels(&mut self, mut width: u32) -> Result<Made, Problem> {
        let mut last = None;
        for _ in 0..ROUNDS {
            let made = self.write(Shape {
                to: Png,
                width,
                quality: None,
            })?;
            if self.job.has_room_for(made.bytes) {
                return Ok(made);
            }
            let next = self.narrower(width, made.bytes, 0.55);
            last = Some(made);
            if next == width {
                break;
            }
            width = next;
        }
        self.too_large(last)
    }

    fn less_quality(&mut self, to: Format, mut width: u32) -> Result<Made, Problem> {
        let range = qualities(to);
        let mut last = None;
        for _ in 0..ROUNDS {
            let lowest = self.write(Shape {
                to,
                width,
                quality: Some(*range.start()),
            })?;
            if self.job.has_room_for(lowest.bytes) {
                return self.best(lowest, range);
            }
            let next = self.narrower(width, lowest.bytes, 0.6);
            last = Some(lowest);
            if next == width {
                break;
            }
            width = next;
        }
        self.too_large(last)
    }

    /// `lowest` fits. Halves the range of qualities until the highest one that fits is found.
    fn best(&mut self, lowest: Made, range: RangeInclusive<u8>) -> Result<Made, Problem> {
        let (mut fits, mut too_much) = (*range.start(), *range.end() + 1);
        let mut best = lowest;
        while too_much - fits > 1 {
            let middle = fits.midpoint(too_much);
            let made = self.write(Shape {
                quality: Some(middle),
                ..best.shape
            })?;
            if self.job.has_room_for(made.bytes) {
                fits = middle;
                best = made;
            } else {
                too_much = middle;
            }
        }
        Ok(best)
    }

    /// The next width to try, after this one needed so many bytes.
    fn narrower(&self, width: u32, bytes: u64, power: f64) -> u32 {
        let most = self.job.most().unwrap_or(bytes);
        let share = (most as f64 / bytes as f64).powf(power).min(0.95);
        ((f64::from(width) * share) as u32).max(NARROWEST.min(width))
    }

    fn too_large(&self, last: Option<Made>) -> Result<Made, Problem> {
        match last {
            Some(made) if made.bytes >= self.before => Err(Problem::CannotShrink),
            Some(made) if self.job.wish.or_smallest => Ok(made),
            Some(made) => Err(Problem::CannotFit {
                smallest: made.bytes,
            }),
            None => Err(Problem::CannotShrink),
        }
    }

    fn write(&mut self, shape: Shape) -> Result<Made, Problem> {
        let path = self.work.path().join(format!("try-{}", self.tries));
        let room = self.job.most().is_none_or(|most| most > NO_ROOM_FOR_NOTES);
        let notes = room && !self.job.wish.clean;
        let settings = settings(shape, notes);
        pictures::write(
            self.job.engines,
            (self.job.input(), self.from),
            (&path, shape.to),
            (self.colours, &settings),
            self.work.path(),
            self.job.cancel,
        )?;
        self.tries += 1;
        self.job.tried(self.tries);
        let bytes = fs::metadata(&path)?.len();
        Ok(Made { path, shape, bytes })
    }
}

/// Below the first number the losses are easy to see. Above the last one, nobody sees a difference.
fn qualities(to: Format) -> RangeInclusive<u8> {
    match to {
        Webp => 50..=90,
        Avif => 35..=75,
        _ => 60..=92,
    }
}

fn settings(shape: Shape, notes: bool) -> Vec<String> {
    let mut args = vec!["-resize".to_owned(), format!("{}x>", shape.width)];
    if !notes {
        args.extend(ONLY_PROFILE.map(str::to_owned));
    }
    if let Some(quality) = shape.quality {
        args.extend(["-quality".to_owned(), quality.to_string()]);
    }
    match shape.to {
        // One row after the other. The other kind packs a little better, but when such a file is cut
        // off it only looks less sharp, and no check would notice.
        Jpg => args.extend(["-interlace".to_owned(), "None".to_owned()]),
        Png => args.extend(["-define".to_owned(), "png:compression-level=9".to_owned()]),
        _ => {}
    }
    args
}

/// A decoder that did not write the file opens it and compares it with the original.
fn check(
    job: &Job,
    path: &Path,
    shape: Shape,
    before: &Look,
    colours: Colours,
) -> Result<Look, Problem> {
    let after = pictures::look_at_new(job.engines, path, shape.to, job.cancel)?;
    let failed = |why: String| Err(Problem::CheckFailed(why));
    let width = (before.width as u32).min(shape.width);
    let height = before.height as f64 * f64::from(width) / before.width as f64;
    if after.width as u32 != width || (after.height as f64 - height).abs() > 1.0 {
        let (wide, high) = (after.width, after.height);
        return failed(format!("{wide} x {high} and not {width} x {height:.0}"));
    }
    let allowed = match colours {
        Colours::ToSrgb => Allowed::OTHER_PROFILE,
        _ => Allowed::LITTLE,
    };
    if !before.is_same_as(&after, allowed) {
        return failed("it shows a different picture".into());
    }
    let profile_is_right = match colours {
        Colours::ToSrgb => true,
        _ if before.grey => true,
        Colours::NameP3 => after.profile.is_some(),
        Colours::Keep => after.profile == before.profile,
    };
    if !profile_is_right {
        return failed("the colour profile is missing".into());
    }
    Ok(after)
}
