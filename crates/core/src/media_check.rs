//! Looks at a new video or sound as if nobody knew where it came from.

use std::path::Path;

use crate::convert::{Job, Passed, Problem, Stage};
use crate::engines::Engine;
use crate::formats::Format::{self, Gif};
use crate::formats::{Recognised, recognise};
use crate::look::{Allowed, Look};
use crate::media::{Faults, number, open, picture_filter, probe, ratio, tags};
use crate::media_plan::{How, Media, Part, Plan, Stream, StreamKind, Target};
use crate::process::{RunError, Said};

/// Two lengths are the same when they differ by less than this, or by less than one picture.
const TOLERANCE: f64 = 0.1;
/// Where to compare the pictures of two videos, as parts of the length. One good place is enough.
const PLACES: [f64; 6] = [0.5, 0.2, 0.8, 0.35, 0.65, 0.0];

/// Looks at the new file as if nobody knew where it came from, then decodes all of it.
pub(crate) fn verify(
    job: &mut Job,
    media: &Media,
    plan: &Plan,
    faults: Faults,
) -> Result<Passed, Problem> {
    (job.on_stage)(Stage::Checking);
    let wrong = |why: String| Problem::CheckFailed(why);
    match recognise(job.output)? {
        Recognised::Known { format, .. } if format == job.to => {}
        other => return Err(wrong(format!("{other:?} instead of {:?}", job.to))),
    }
    let new = probe(job.engines, job.output, job.to, job.cancel).map_err(|e| match e {
        Problem::Damaged(log) => Problem::CheckFailed(log),
        other => other,
    })?;
    let streams: Vec<&Stream> = new
        .streams
        .iter()
        .filter(|s| s.kind != StreamKind::Other)
        .collect();
    if streams.len() != plan.parts.len() {
        return Err(wrong(format!("{} streams", streams.len())));
    }
    let ends = decode(job, &streams)?;
    let longest = ends.iter().flatten().copied().fold(0.0, f64::max);
    for ((part, stream), length) in plan.parts.iter().zip(streams).zip(ends) {
        let Some(original) = media.streams.iter().find(|s| s.index == part.stream) else {
            continue;
        };
        check_stream(part, original, stream, plan.target, job.to).map_err(wrong)?;
        let Some(length) = length else { continue };
        if part.kind == StreamKind::Video && part.how != How::Copy {
            check_pictures(job, original, stream, length)?;
        }
        if stream.codec.starts_with("pcm_") {
            check_samples(job, original, stream)?;
        }
        let tolerance = TOLERANCE.max(original.one_picture());
        if original
            .seconds
            .is_some_and(|s| (s - length).abs() <= tolerance)
        {
            continue;
        }
        // A sound has no pauses, so a part of it is missing. A video may stand still at its end.
        let may_stand_still = part.kind == StreamKind::Video && faults.0 == 0;
        if original.seconds.is_some() && !may_stand_still {
            return Err(Problem::Damaged(format!("only {length} s could be read")));
        }
        // The packets of the original are measured in the same way as those of the new file.
        let measured = measure(job, original)?;
        if (measured - length).abs() > tolerance {
            return Err(wrong(format!("{length} s instead of {measured} s")));
        }
    }
    if plan.clean {
        let left = tags(job.engines, job.output, job.to, job.cancel)?;
        if !left.is_empty() || new.streams.iter().any(|s| s.kind == StreamKind::Other) {
            return Err(wrong(format!("still in it: {}", left.join(", "))));
        }
    }
    let mut notes = plan.notes.clone();
    let size = |path| std::fs::metadata(path).map(|m| m.len());
    if plan.smallest && size(job.output)? >= size(job.input).map_err(Problem::Input)? {
        notes.push("This is not smaller than the original, which was already packed well.".into());
    }
    if faults.0 > 0 {
        notes.push("A few moments of this file are damaged. The new file shows them too.".into());
    }
    let has = |kind| plan.parts.iter().any(|part| part.kind == kind);
    let same = match (has(StreamKind::Video), has(StreamKind::Sound)) {
        (true, true) => "sound and picture match",
        (true, false) => "the picture matches",
        _ => "as long as the original",
    };
    Ok(Passed {
        proof: format!("Checked. {}, {same}.", length_of_time(longest)),
        notes,
    })
}

/// A length as people read it: "48 min 12 s".
fn length_of_time(seconds: f64) -> String {
    if seconds < 9.95 {
        // "2 s" and "2.4 s", but never "2.0 s".
        return format!("{} s", (seconds * 10.0).round() / 10.0);
    }
    let all = seconds.round() as u64;
    match (all / 3600, all / 60 % 60, all % 60) {
        (0, 0, s) => format!("{s} s"),
        (0, min, 0) => format!("{min} min"),
        (0, min, s) => format!("{min} min {s} s"),
        (h, 0, _) => format!("{h} h"),
        (h, min, _) => format!("{h} h {min} min"),
    }
}

fn check_stream(
    part: &Part,
    original: &Stream,
    new: &Stream,
    target: Option<Target>,
    to: Format,
) -> Result<(), String> {
    let codec = match part.how {
        How::Copy => original.codec.as_str(),
        How::Encode(codec) => codec.name(),
    };
    if new.kind != part.kind || new.codec != codec {
        return Err(format!("{:?} {} instead of {codec}", new.kind, new.codec));
    }
    if part.kind != StreamKind::Video {
        return Ok(());
    }
    let (width, height) = original.upright();
    let (new_width, new_height) = new.upright();
    let right = match (part.how, target) {
        (_, Some(target)) => (target.width, target.height) == (new_width, new_height),
        (How::Copy, None) => (width, height) == (new_width, new_height),
        (How::Encode(_), None) if to == Gif => {
            let shape = f64::from(new_width) * f64::from(height) / f64::from(width);
            new_width <= 480 && (shape - f64::from(new_height)).abs() <= 2.0
        }
        (How::Encode(_), None) => (width / 2 * 2, height / 2 * 2) == (new_width, new_height),
    };
    if right {
        Ok(())
    } else {
        Err(format!(
            "{new_width} x {new_height} from {width} x {height}"
        ))
    }
}

/// A graphics chip can write a perfect video of nothing. So one picture that is not plain has to be
/// the same in both files.
fn check_pictures(job: &Job, original: &Stream, new: &Stream, length: f64) -> Result<(), Problem> {
    // The original goes through the same filter, so the colours have to be the same.
    let filter = picture_filter(original, false);
    // A GIF leaves pictures out, and times are rounded. So the neighbours may fit too.
    let around = 0.1;
    let neighbours = (2.0 * around * original.frames_per_second).clamp(3.0, 24.0) as usize;
    let allowed = match job.to {
        Gif => Allowed::FEW_COLOURS,
        _ => Allowed::LITTLE,
    };
    let mut only_plain = true;
    for place in PLACES {
        let at = place * length;
        let from = (at - around).max(0.0);
        let before = pictures(
            job, job.input, job.from, original, from, neighbours, &filter,
        )?;
        let after = pictures(job, job.output, job.to, new, at, 1, "null")?;
        let Some(after) = after.first() else { continue };
        let same = before.iter().find(|b| b.is_same_as(after, allowed));
        if same.is_some_and(|before| !before.is_plain(allowed)) {
            return Ok(());
        }
        only_plain &= same.is_some() || before.is_empty();
    }
    if only_plain {
        return Ok(());
    }
    Err(Problem::CheckFailed("it shows different pictures".into()))
}

/// The pictures from this moment on, made small. None when the file ends before.
fn pictures(
    job: &Job,
    path: &Path,
    format: Format,
    stream: &Stream,
    from: f64,
    count: usize,
    filter: &str,
) -> Result<Vec<Look>, Problem> {
    const SIZE: usize = 128;
    let said = job
        .engines
        .run(Engine::Ffmpeg)
        .args(["-v", "error", "-nostdin", "-ss", &format!("{from:.3}")])
        .args(open(format))
        .args(["-map", &format!("0:{}", stream.index)])
        .args(["-frames:v", &count.to_string()])
        .args(["-fps_mode", "passthrough"])
        .args(["-vf", &format!("{filter},scale={SIZE}:{SIZE}:flags=area")])
        .args(["-pix_fmt", "rgb24", "-f", "rawvideo", "-"])
        .input(path)
        .read(job.cancel);
    match said {
        Ok(Said { stdout, .. }) => {
            let (each, _) = stdout.as_chunks::<{ SIZE * SIZE * 3 }>();
            Ok(each
                .iter()
                .filter_map(|p| Look::of_pixels(SIZE, p))
                .collect())
        }
        Err(RunError::Failed { .. }) => Ok(Vec::new()),
        Err(e) => Err(Problem::from_run(e, Engine::Ffmpeg)),
    }
}

/// Raw samples have no checksum, and any number is a sound. So the original is decoded once more,
/// and every sample has to be equal.
fn check_samples(job: &Job, original: &Stream, new: &Stream) -> Result<(), Problem> {
    let sum = |path: &Path, format: Format, stream: &Stream| {
        job.engines
            .run(Engine::Ffmpeg)
            .args(["-v", "error", "-nostdin"])
            .args(open(format))
            .args(["-map", &format!("0:{}", stream.index)])
            .args(["-c:a", new.codec.as_str()])
            .args(["-f", "hash", "-hash", "murmur3", "-"])
            .input(path)
            .read(job.cancel)
            .map(|said| said.stdout)
            .map_err(|e| Problem::from_run(e, Engine::Ffmpeg))
    };
    if sum(job.input, job.from, original)? == sum(job.output, job.to, new)? {
        Ok(())
    } else {
        Err(Problem::CheckFailed("the sound is different".into()))
    }
}

/// Decodes the new file from start to end. Gives back how long each video and sound really is.
fn decode(job: &Job, streams: &[&Stream]) -> Result<Vec<Option<f64>>, Problem> {
    let mut args = Vec::new();
    let mut decoded = Vec::new();
    for (i, stream) in streams.iter().enumerate() {
        if matches!(stream.kind, StreamKind::Video | StreamKind::Sound) {
            args.extend(["-map".to_owned(), format!("0:{}", stream.index)]);
            decoded.push(i);
        }
    }
    let mut times = vec![(None, 0.0_f64); decoded.len()];
    let log = job
        .engines
        .run(Engine::Ffmpeg)
        .args(["-v", "repeat+error", "-nostdin"])
        .args(open(job.to))
        .args(args)
        .args(["-fps_mode", "passthrough", "-f", "null"])
        .args(["-stats_mux_pre", "pipe:1"])
        .args(["-stats_mux_pre_fmt", "{sidx} {pts} {tb} {size}", "-"])
        .input(job.output)
        .lines(job.cancel, |line| {
            let mut words = line.split(' ');
            let stream = words.next().and_then(|w| w.parse::<usize>().ok());
            let at = number(words.next());
            let step = words.next().and_then(ratio);
            let size = number(words.next());
            if let (Some(i), Some(at), Some(step), Some(size)) = (stream, at, step, size)
                && let (Some(time), Some(place)) = (times.get_mut(i), decoded.get(i))
                && let Some(stream) = streams.get(*place)
            {
                let long = match stream.kind {
                    // Two bytes for each sample of each loudspeaker.
                    StreamKind::Sound => size / 2.0 / f64::from(stream.channels.max(1)) * step,
                    _ => stream.one_picture(),
                };
                time.0.get_or_insert(at * step);
                time.1 = time.1.max(at * step + long);
            }
        })
        .map_err(|e| match e {
            RunError::Failed { log, .. } => Problem::CheckFailed(log),
            other => Problem::from_run(other, Engine::Ffmpeg),
        })?;
    if !log.trim().is_empty() {
        return Err(Problem::CheckFailed(log));
    }
    let mut lengths = vec![None; streams.len()];
    for (place, (start, end)) in decoded.into_iter().zip(times) {
        let Some(start) = start else {
            return Err(Problem::CheckFailed("a stream is empty".into()));
        };
        if let Some(length) = lengths.get_mut(place) {
            *length = Some(end - start);
        }
    }
    Ok(lengths)
}

/// Reads through the packets of one stream of the original, without decoding them.
pub(crate) fn measure(job: &Job, stream: &Stream) -> Result<f64, Problem> {
    let Said { stdout, .. } = job
        .engines
        .run(Engine::Ffprobe)
        .args(["-v", "error", "-select_streams"])
        .args([stream.index.to_string()])
        .args(["-show_entries", "packet=pts_time,duration_time"])
        .args(["-of", "csv=p=0"])
        .args(open(job.from))
        .input(job.input)
        .read(job.cancel)
        .map_err(|e| Problem::from_run(e, Engine::Ffprobe))?;
    let (mut start, mut end) = (f64::INFINITY, f64::NEG_INFINITY);
    for line in String::from_utf8_lossy(&stdout).lines() {
        let mut words = line.split(',');
        let Some(at) = number(words.next()) else {
            continue;
        };
        let long = match stream.kind {
            StreamKind::Video => stream.one_picture(),
            _ => number(words.next()).unwrap_or(0.0),
        };
        start = start.min(at);
        end = end.max(at + long);
    }
    if end < start {
        return Err(Problem::Damaged("a stream is empty".into()));
    }
    Ok(end - start)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_length_reads_well() {
        for (seconds, hoped) in [
            (0.04, "0 s"),
            (2.0, "2 s"),
            (2.44, "2.4 s"),
            (9.96, "10 s"),
            (59.6, "1 min"),
            (364.2, "6 min 4 s"),
            (2892.0, "48 min 12 s"),
            (3600.0, "1 h"),
            (7265.0, "2 h 1 min"),
        ] {
            assert_eq!(length_of_time(seconds), hoped);
        }
    }
}
