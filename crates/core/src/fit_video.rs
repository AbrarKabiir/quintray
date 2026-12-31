//! Makes a video fit. Its length and the limit say how many bits a second may have. When that is too
//! little for so many pixels, a smaller picture looks better than a blocky one.

use std::fs;

use crate::clean;
use crate::convert::{self, Done, Problem, Stage};
use crate::fit::Job;
use crate::formats::Format::{self, Mp4};
use crate::media::{self, Faults, Pass};
use crate::media_check::{measure, verify};
use crate::media_plan::{Codec, How, Media, Plan, StreamKind, Target, plans};
use crate::output::{check_space, size};

/// Bits for each pixel of each picture. Below this, x264 shows blocks.
const ENOUGH: f64 = 0.045;
/// Less than this for a second of video is a slide show.
const LEAST_VIDEO: f64 = 60_000.0;
const LEAST_SOUND: f64 = 32_000.0;
/// What an MP4 needs beside picture and sound.
const PACKED: f64 = 0.975;
/// The shorter side never gets smaller than this.
const LOWEST: f64 = 144.0;
const TRIES: u32 = 5;
/// After a try that was too large, a smaller one has to use so much of the room.
const WELL_USED: f64 = 0.85;

/// A video that fits.
struct Try {
    bits: f64,
    bytes: u64,
    target: Option<Target>,
    faults: Faults,
}

pub(crate) fn make(job: &mut Job, from: Format) -> Result<Done, Problem> {
    (job.on_stage)(Stage::Converting(0.0));
    let before = fs::metadata(job.input()).map_err(Problem::Input)?.len();
    let media = media::probe_whole(job.engines, job.input(), from, job.cancel)?;
    let mut plan = plan(&media)?;
    if job.wish.clean {
        plan.clean = true;
        clean::leave_out_subtitles(&mut plan, from);
    }
    let film = media
        .streams
        .iter()
        .find(|stream| stream.kind == StreamKind::Video)
        .ok_or(Problem::NoPicture)?;
    let (width, height) = film.upright();
    let width_now = job.widest().map_or(width, |most| most.min(width));
    if width_now == width && job.has_room_for(before) && !job.wish.or_smallest {
        return Err(Problem::FitsAlready);
    }
    check_space(
        &job.folder,
        job.most().map_or(before, |most| most.min(before)),
    )?;
    let output = job.output("mp4")?;
    let input = job.input().to_owned();
    let most = job.most();
    let mut inner = convert::Job {
        engines: job.engines,
        input: &input,
        from,
        to: Mp4,
        smallest: false,
        output: output.partial(),
        cancel: job.cancel,
        on_stage: &mut *job.on_stage,
    };
    let seconds = match film.seconds.or(media.seconds) {
        Some(seconds) if seconds > 0.0 => seconds,
        _ => measure(&inner, film)?,
    };
    let sound = media
        .streams
        .iter()
        .any(|stream| stream.kind == StreamKind::Sound);
    let shape = Shape {
        width,
        height,
        width_now,
        rate: film.frames_per_second,
    };

    let mut budget = None;
    if let Some(most) = most {
        let wanted = most as f64 * 8.0 * PACKED / seconds;
        let least = LEAST_VIDEO + if sound { LEAST_SOUND } else { 0.0 };
        if wanted < least {
            let smallest = (least * seconds / 8.0 / PACKED).ceil() as u64;
            if smallest >= before {
                return Err(Problem::CannotShrink);
            }
            if !job.wish.or_smallest {
                return Err(Problem::CannotFit { smallest });
            }
        }
        budget = Some(wanted.max(least));
    }
    // What the finished file is weighed against. A person who takes the smallest one gets it.
    let most = match (most, budget) {
        (Some(most), Some(bits)) => Some(most.max((bits * seconds / 8.0 / PACKED).ceil() as u64)),
        _ => None,
    };

    let passes = tempfile::Builder::new()
        .prefix("quintray-film-")
        .tempdir_in(job.engines.scratch())?;
    let kept = passes.path().join("best.mp4");
    let mut too_much: Option<f64> = None;
    let mut best: Option<Try> = None;
    let mut last_is_best = false;
    for _ in 0..TRIES {
        plan.target = Some(shape.target(budget, sound));
        let faults = if budget.is_some() {
            media::run(&mut inner, &media, &plan, None, Pass::First(passes.path()))?;
            media::run(&mut inner, &media, &plan, None, Pass::Second(passes.path()))?
        } else {
            media::run(&mut inner, &media, &plan, None, Pass::Only)?
        };
        let bytes = fs::metadata(output.partial())?.len();
        let target = plan.target;
        let fits = most.is_none_or(|most| bytes <= most);
        last_is_best = fits && best.as_ref().is_none_or(|best| bytes > best.bytes);
        let bits = budget.unwrap_or_default();
        if last_is_best {
            best = Some(Try {
                bits,
                bytes,
                target,
                faults,
            });
        }
        let Some(most) = most else { break };
        budget = Some(match (fits, &best, too_much) {
            // Next time as much less as it was too much, and a little more than that.
            (false, None, _) => bits * most as f64 / bytes as f64 * 0.97,
            (false, Some(best), _) => (best.bits * bits).sqrt(),
            // The room is well used, or this video has no use for more.
            (true, _, None) => break,
            (true, ..) if bytes as f64 >= most as f64 * WELL_USED => break,
            (true, _, Some(high)) => (bits * high).sqrt(),
        });
        if !fits {
            too_much = Some(bits);
        } else if last_is_best {
            fs::copy(output.partial(), &kept)?;
        }
    }
    let Some(Try {
        bytes: made,
        target,
        faults,
        ..
    }) = best
    else {
        return Err(Problem::Unsupported(
            "Quintray tried five times, and this video was too large each time.",
        ));
    };
    if !last_is_best {
        fs::copy(&kept, output.partial())?;
    }
    plan.target = target;
    let passed = verify(&mut inner, &media, &plan, faults)?;
    let mut notes = passed.notes;
    if let Some(Target {
        width: new,
        height: high,
        ..
    }) = target
        && new < width / 2 * 2
    {
        notes.push(format!(
            "The picture is {new} × {high} now, instead of {width} × {height}."
        ));
    }
    if job.wish.clean {
        notes.push("No place, time or camera is in it.".into());
    }
    notes.extend(job.note_if_above(made));
    job.stop_if_cancelled()?;
    Ok(Done {
        path: output.finish()?,
        proof: format!(
            "{} {} instead of {}.",
            passed.proof,
            size(made),
            size(before)
        ),
        notes,
        bytes: Some(made),
        ..Done::default()
    })
}

/// The first picture and the first sound, both written again, so that both obey the limit.
fn plan(media: &Media) -> Result<Plan, Problem> {
    let mut plan = plans(media, Mp4, true)?.swap_remove(0);
    let sounds = plan
        .parts
        .iter()
        .filter(|part| part.kind == StreamKind::Sound)
        .count();
    let main = media
        .streams
        .iter()
        .filter(|stream| stream.kind == StreamKind::Sound)
        .max_by_key(|stream| (stream.is_default, usize::MAX - stream.index))
        .map(|stream| stream.index);
    plan.parts
        .retain(|part| part.kind != StreamKind::Sound || Some(part.stream) == main);
    for part in &mut plan.parts {
        if part.kind == StreamKind::Sound {
            part.how = How::Encode(Codec::Aac);
        }
    }
    if sounds > 1 {
        plan.notes.push(format!(
            "Only one of {sounds} sound tracks is in it, to save room."
        ));
    }
    plan.smallest = false;
    Ok(plan)
}

/// The picture of the original, upright, and how wide it may be.
struct Shape {
    width: u32,
    height: u32,
    width_now: u32,
    rate: f64,
}

impl Shape {
    /// Shares the bits out, and picks a size at which they are enough.
    fn target(&self, budget: Option<f64>, sound: bool) -> Target {
        let (width, height) = (f64::from(self.width), f64::from(self.height));
        let mut share = f64::from(self.width_now) / width;
        let mut bits = (None, 192_000);
        if let Some(budget) = budget {
            let sound = if sound {
                (budget * 0.12).clamp(LEAST_SOUND, 192_000.0)
            } else {
                0.0
            };
            let video = budget - sound;
            let rate = if self.rate > 0.0 {
                self.rate.min(60.0)
            } else {
                30.0
            };
            let pixels = video / (rate * ENOUGH);
            let lowest = (LOWEST / width.min(height)).min(1.0);
            let enough = (pixels / (width * height)).sqrt().max(lowest);
            share = share.min(enough);
            bits = (Some(video as u64), sound as u64);
        }
        // Blocks of 2 x 2 pixels share a colour, so both sides are even.
        let even = |side: f64| ((side * share / 2.0).round() as u32 * 2).max(2);
        let (video, sound) = bits;
        // Never wider than allowed, also after rounding.
        let new = even(width).min(self.width_now / 2 * 2).max(2);
        Target {
            width: new,
            height: even(height),
            video,
            sound,
        }
    }
}
