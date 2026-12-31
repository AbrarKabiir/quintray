//! Takes out where, when and with which camera a photo or a video was made. The picture itself is
//! copied and not saved again, whenever the format allows that.

use std::fs;
use std::path::Path;

use crate::convert::{self, Done, Problem, Stage};
use crate::fit::Job;
use crate::formats::Format::{self, Avif, Bmp, Gif, Heic, Jpg, Mov, Mp4, Png};
use crate::formats::Kind;
use crate::look::{Allowed, Look};
use crate::media::{self, Pass};
use crate::media_check::verify;
use crate::media_plan::{How, Part, Plan, StreamKind};
use crate::output::check_space;
use crate::pictures::{self, Colours};
use crate::strip::without_notes;

pub(crate) const ONLY_THESE: &str = "Quintray can take the place out of photos and videos only.";
/// Programs of Adobe start their notes with this address, in every kind of picture.
const ADOBE_NOTES: &[u8] = b"http://ns.adobe.com/xap/";

pub(crate) fn make(job: &mut Job, from: Format) -> Result<Done, Problem> {
    match from.kind() {
        // Neither has a place for such notes.
        Kind::Picture if matches!(from, Gif | Bmp) => Err(Problem::NothingToRemove),
        Kind::Picture => picture(job, from),
        Kind::Video => video(job, from),
        Kind::Sound => Err(Problem::Unsupported(ONLY_THESE)),
    }
}

// ---- pictures ----

fn picture(job: &mut Job, from: Format) -> Result<Done, Problem> {
    (job.on_stage)(Stage::Converting(0.0));
    let before = pictures::look(job.engines, job.input(), from, job.cancel)?;
    let original = fs::read(job.input()).map_err(Problem::Input)?;
    let has_notes = before.photo_data || holds(&original, ADOBE_NOTES);
    let mut notes = Vec::new();
    let (to, colours, bytes) = match without_notes(&original, from) {
        Some(copy) if copy == original => return Err(Problem::NothingToRemove),
        Some(copy) => (from, Colours::Keep, copy),
        None if !has_notes => return Err(Problem::NothingToRemove),
        None => {
            let to = match from {
                Avif => Avif,
                Heic if !before.see_through => Jpg,
                _ => Png,
            };
            if to != Png {
                notes.push(format!("The picture was saved again, as {}.", to.name()));
            }
            let (colours, bytes) = save_again(job, from, to)?;
            (to, colours, bytes)
        }
    };
    job.stop_if_cancelled()?;

    check_space(&job.folder, bytes.len() as u64)?;
    let output = job.output(to.extension())?;
    fs::write(output.partial(), &bytes)?;
    (job.on_stage)(Stage::Checking);
    let after = pictures::look_at_new(job.engines, output.partial(), to, job.cancel)?;
    let failed = |why: &str| Err(Problem::CheckFailed(why.to_owned()));
    if (after.width, after.height) != (before.width, before.height) {
        return failed("the size is wrong");
    }
    let allowed = match colours {
        Colours::ToSrgb => Allowed::OTHER_PROFILE,
        _ => Allowed::LITTLE,
    };
    if !before.is_same_as(&after, allowed) {
        return failed("it shows a different picture");
    }
    if colours == Colours::Keep && !before.grey && after.profile != before.profile {
        return failed("the colour profile is missing");
    }
    check(job, output.partial(), to, &after)?;
    job.stop_if_cancelled()?;
    Ok(Done {
        path: output.finish()?,
        proof: "Checked. The same picture, and no place, time or camera is in it.".into(),
        notes,
        bytes: Some(bytes.len() as u64),
        ..Done::default()
    })
}

/// For the formats whose notes cannot be cut out.
fn save_again(job: &Job, from: Format, to: Format) -> Result<(Colours, Vec<u8>), Problem> {
    let work = pictures::own_folder(job.engines)?;
    let facts = pictures::probe(job.engines, job.input(), from, work.path(), job.cancel)?;
    let colours = pictures::colours(job.input(), from, to, &facts)?;
    let path = work.path().join("clean");
    pictures::write(
        job.engines,
        (job.input(), from),
        (&path, to),
        (colours, &pictures::ONLY_PROFILE.map(str::to_owned)),
        work.path(),
        job.cancel,
    )?;
    let bytes = tidy(fs::read(&path)?, to);
    Ok((colours, bytes))
}

/// ImageMagick writes the date of today into a PNG. That goes as well.
pub(crate) fn tidy(bytes: Vec<u8>, format: Format) -> Vec<u8> {
    without_notes(&bytes, format).unwrap_or(bytes)
}

/// Two programs that did not write the file look for notes in it.
pub(crate) fn check(job: &Job, path: &Path, to: Format, after: &Look) -> Result<(), Problem> {
    let found = pictures::notes(job.engines, path, to, job.cancel)?;
    let is_a_secret = |line: &str| {
        ["exif:GPS", "exif:Date", "exif:Make", "exif:Model"]
            .iter()
            .any(|start| line.starts_with(start))
    };
    if after.photo_data || found.lines().any(is_a_secret) || holds(&fs::read(path)?, ADOBE_NOTES) {
        return Err(Problem::CheckFailed("there are still notes in it".into()));
    }
    Ok(())
}

fn holds(bytes: &[u8], what: &[u8]) -> bool {
    bytes.windows(what.len()).any(|part| part == what)
}

// ---- videos ----

fn video(job: &mut Job, from: Format) -> Result<Done, Problem> {
    (job.on_stage)(Stage::Converting(0.0));
    let media = media::probe_whole(job.engines, job.input(), from, job.cancel)?;
    if media.locked {
        return Err(Problem::Locked);
    }
    let tags = media::tags(job.engines, job.input(), from, job.cancel)?;
    let of = |kind| media.streams.iter().any(move |stream| stream.kind == kind);
    let tells_by_subtitle = of(StreamKind::Subtitle) && subtitles_tell(from);
    if tags.is_empty() && !of(StreamKind::Other) && !tells_by_subtitle {
        return Err(Problem::NothingToRemove);
    }
    let parts = media.streams.iter().map(|stream| Part {
        stream: stream.index,
        kind: stream.kind,
        how: How::Copy,
    });
    let mut plan = Plan {
        parts: parts
            .filter(|part| !matches!(part.kind, StreamKind::Other | StreamKind::Cover))
            .collect(),
        smallest: false,
        notes: Vec::new(),
        target: None,
        clean: true,
    };
    leave_out_subtitles(&mut plan, from);

    let bytes = fs::metadata(job.input()).map_err(Problem::Input)?.len();
    check_space(&job.folder, bytes)?;
    let output = job.output(from.extension())?;
    let input = job.input().to_owned();
    let mut inner = convert::Job {
        engines: job.engines,
        input: &input,
        from,
        to: from,
        smallest: false,
        output: output.partial(),
        cancel: job.cancel,
        on_stage: &mut *job.on_stage,
    };
    let faults = media::run(&mut inner, &media, &plan, None, Pass::Only)?;
    let passed = verify(&mut inner, &media, &plan, faults)?;
    let bytes = fs::metadata(output.partial())?.len();
    job.stop_if_cancelled()?;
    Ok(Done {
        path: output.finish()?,
        proof: format!("{} No place, time or camera is in it.", passed.proof),
        notes: passed.notes,
        bytes: Some(bytes),
        ..Done::default()
    })
}

fn subtitles_tell(from: Format) -> bool {
    matches!(from, Mp4 | Mov)
}

/// A drone writes its place into the subtitles, once for each second.
pub(crate) fn leave_out_subtitles(plan: &mut Plan, from: Format) {
    let before = plan.parts.len();
    if subtitles_tell(from) {
        plan.parts.retain(|part| part.kind != StreamKind::Subtitle);
    }
    if plan.parts.len() < before {
        plan.notes
            .push("The subtitles were left out, because cameras write the place into them.".into());
    }
}
