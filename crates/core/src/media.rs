//! The adapter for FFmpeg: videos and sounds.

use std::fs::File;
use std::io::{self, Read};
use std::path::Path;
use std::time::Duration;

use serde::Deserialize;

use crate::convert::{Job, Problem, Stage};
use crate::engines::{Chip, Engine, Engines};
use crate::formats::Format::{self, Avi, Flac, Gif, M4a, Mkv, Mov, Mp3, Mp4, Ogg, Wav, Webm};
use crate::media_plan::{Codec, How, Media, Part, Plan, Stream, StreamKind, plans};
use crate::output::check_space;
use crate::process::{Cancel, RunError, Said};

/// Two lengths are the same when they differ by less than this, or by less than one picture.
const TOLERANCE: f64 = 0.1;
/// A scratch is a fault or two. With more than one in ten seconds, a file is broken.
const SECONDS_PER_FAULT: f64 = 10.0;

pub(crate) fn convert(job: &mut Job) -> Result<Vec<String>, Problem> {
    (job.on_stage)(Stage::Converting(0.0));
    if is_shorter_than_it_says(job.input).map_err(Problem::Input)? {
        return Err(Problem::Damaged("shorter than its header says".into()));
    }
    let media = probe(job.engines, job.input, job.from, job.cancel)?;
    let plans = plans(&media, job.to, job.smallest)?;
    if let Some(folder) = job.output.parent() {
        // The best guess for a copy. A new encoding is rarely larger.
        let size = std::fs::metadata(job.input).map_err(Problem::Input)?.len();
        let all = plans.iter().any(|p| p.parts.len() > 1);
        check_space(folder, if all { size } else { 1_000_000 })?;
    }
    let mut problem = Problem::NoPicture;
    for (plan, chip) in plans.iter().flat_map(|plan| makers(job.engines, plan)) {
        let made = run(job, &media, plan, chip);
        match made.and_then(|faults| verify(job, &media, plan, faults)) {
            Ok(notes) => return Ok(notes),
            Err(e @ Problem::Stuck(_)) if chip.is_some() => {
                job.engines.chip_hangs();
                problem = e;
            }
            // Another way to make the file may work. For all other problems it does not matter.
            Err(e @ (Problem::Refused(..) | Problem::CheckFailed(_))) => problem = e,
            Err(e) => return Err(e),
        }
    }
    Err(problem)
}

/// The graphics chip is fast, so it goes first. Software always works, and it packs better.
fn makers<'a>(engines: &Engines, plan: &'a Plan) -> Vec<(&'a Plan, Option<Chip>)> {
    let h264 = plan.parts.iter().any(|p| p.how == How::Encode(Codec::H264));
    let chip = (h264 && !plan.smallest).then(|| engines.chip()).flatten();
    let mut makers = vec![(plan, None)];
    if chip.is_some() {
        makers.insert(0, (plan, chip));
    }
    makers
}

/// AVI and WAV start with their size, and FFmpeg does not mind when it is wrong.
fn is_shorter_than_it_says(path: &Path) -> io::Result<bool> {
    let mut file = File::open(path)?;
    let mut start = [0; 8];
    if file.read_exact(&mut start).is_err() || !start.starts_with(b"RIFF") {
        return Ok(false);
    }
    let [_, _, _, _, size @ ..] = start;
    let size = u32::from_le_bytes(size);
    // Programs that write a stream do not know the size and leave a very large number.
    Ok(size < 0x7fff_0000 && u64::from(size) + 8 > file.metadata()?.len())
}

// ---- probe ----

#[derive(Deserialize)]
struct ProbeOutput {
    #[serde(default)]
    streams: Vec<ProbeStream>,
    #[serde(default)]
    format: ProbeFormat,
    #[serde(default)]
    packets: Vec<ProbePacket>,
}

#[derive(Deserialize, Default)]
struct ProbeFormat {
    duration: Option<String>,
}

#[derive(Deserialize)]
struct ProbePacket {
    #[serde(default)]
    side_data_list: Vec<SideData>,
}

#[derive(Deserialize)]
struct SideData {
    side_data_type: Option<String>,
    rotation: Option<f64>,
}

#[derive(Deserialize)]
struct ProbeStream {
    index: usize,
    codec_type: Option<String>,
    codec_name: Option<String>,
    pix_fmt: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
    field_order: Option<String>,
    color_transfer: Option<String>,
    channels: Option<u32>,
    sample_fmt: Option<String>,
    bits_per_raw_sample: Option<String>,
    r_frame_rate: Option<String>,
    start_time: Option<String>,
    duration: Option<String>,
    #[serde(default)]
    disposition: Disposition,
    #[serde(default)]
    tags: Tags,
    #[serde(default)]
    side_data_list: Vec<SideData>,
}

#[derive(Deserialize, Default)]
struct Disposition {
    attached_pic: u8,
    default: u8,
}

#[derive(Deserialize, Default)]
struct Tags {
    #[serde(rename = "DURATION")]
    end: Option<String>,
}

/// Asks what is in the file. This reads its start and, for MP4, its table of contents.
pub(crate) fn probe(
    engines: &Engines,
    path: &Path,
    format: Format,
    cancel: &Cancel,
) -> Result<Media, Problem> {
    let said = engines
        .run(Engine::Ffprobe)
        .args(["-v", "warning", "-read_intervals", "%+#4", "-show_entries"])
        .args(["format=duration\
            :stream=index,codec_type,codec_name,pix_fmt,width,height,field_order,color_transfer,\
            channels,sample_fmt,bits_per_raw_sample,r_frame_rate,start_time,duration\
            :stream_disposition=attached_pic,default:stream_tags=DURATION\
            :stream_side_data=side_data_type,rotation:packet_side_data=side_data_type"])
        .args(["-of", "json"])
        .args(open(format))
        .input(path)
        .read(cancel)
        .map_err(|e| Problem::from_run(e, Engine::Ffprobe))?;
    let found: ProbeOutput =
        serde_json::from_slice(&said.stdout).map_err(|e| Problem::Damaged(e.to_string()))?;
    let locked = found.packets.iter().any(|p| {
        let kinds = p
            .side_data_list
            .iter()
            .filter_map(|s| s.side_data_type.as_deref());
        kinds.into_iter().any(|kind| kind == "Encryption info")
    });
    let mut media = Media {
        streams: found.streams.into_iter().map(Stream::from).collect(),
        locked,
        is_ogg: format == Ogg,
        seconds: number(found.format.duration.as_deref()),
    };
    if said.log.contains("Estimating duration") {
        for stream in &mut media.streams {
            stream.seconds = None;
        }
    }
    Ok(media)
}

/// The file comes in as an open handle. The engine may not open anything that the file points to.
fn open(format: Format) -> Vec<&'static str> {
    let mut args = vec!["-protocol_whitelist", "fd"];
    args.extend(match format {
        Mp4 | Mov | M4a => &["-f", "mov"][..],
        Mkv | Webm => &["-f", "matroska"],
        Avi => &["-f", "avi"],
        Wav => &["-f", "wav"],
        Flac => &["-f", "flac"],
        Ogg => &["-f", "ogg"],
        Gif => &["-f", "gif"],
        // A few music files start like an MP3 and are something else.
        _ => &[],
    });
    args.extend(["-i", "fd:"]);
    args
}

impl From<ProbeStream> for Stream {
    fn from(s: ProbeStream) -> Self {
        let is =
            |value: &Option<String>, of: &[&str]| value.as_deref().is_some_and(|v| of.contains(&v));
        let kind = match s.codec_type.as_deref() {
            Some("video") if s.disposition.attached_pic == 1 => StreamKind::Cover,
            Some("video") => StreamKind::Video,
            Some("audio") => StreamKind::Sound,
            Some("subtitle") => StreamKind::Subtitle,
            _ => StreamKind::Other,
        };
        let turn = s
            .side_data_list
            .iter()
            .find_map(|d| d.rotation)
            .unwrap_or(0.0);
        let start = number(s.start_time.as_deref()).unwrap_or(0.0);
        // Matroska writes down where a stream ends, not how long it is.
        let from_end = || Some(clock(s.tags.end.as_deref()?)? - start);
        let bits: u32 = s
            .bits_per_raw_sample
            .and_then(|b| b.parse().ok())
            .unwrap_or(0);
        Stream {
            index: s.index,
            kind,
            pixels: s.pix_fmt.unwrap_or_default(),
            width: s.width.unwrap_or(0),
            height: s.height.unwrap_or(0),
            is_turned: (turn.abs() as i64) % 180 == 90,
            is_interlaced: is(&s.field_order, &["tt", "bb", "tb", "bt"]),
            is_hdr: is(&s.color_transfer, &["smpte2084", "arib-std-b67"]),
            channels: s.channels.unwrap_or(0),
            // Lossy sound is decoded to floating point numbers, which says nothing about its depth.
            is_deep: bits > 16 && is(&s.sample_fmt, &["s32", "s32p", "flt", "fltp"]),
            is_default: s.disposition.default == 1,
            frames_per_second: s.r_frame_rate.as_deref().and_then(ratio).unwrap_or(0.0),
            seconds: number(s.duration.as_deref()).or_else(from_end),
            codec: s.codec_name.unwrap_or_default(),
        }
    }
}

fn number(text: Option<&str>) -> Option<f64> {
    text?.parse().ok()
}

/// "30000/1001"
fn ratio(text: &str) -> Option<f64> {
    let (a, b) = text.split_once('/')?;
    let (a, b): (f64, f64) = (a.parse().ok()?, b.parse().ok()?);
    (b > 0.0).then_some(a / b)
}

/// "00:01:02.500000000"
fn clock(text: &str) -> Option<f64> {
    text.split(':').try_fold(0.0, |sum, part| {
        let part: f64 = part.trim().parse().ok()?;
        Some(sum * 60.0 + part)
    })
}

// ---- run ----

/// What the engine complained about while it read the original.
struct Faults(usize);

fn run(job: &mut Job, media: &Media, plan: &Plan, chip: Option<Chip>) -> Result<Faults, Problem> {
    let patience = Duration::from_secs(if chip.is_some() { 15 } else { 60 });
    let total = media.seconds.unwrap_or(0.0);
    let on_stage = &mut *job.on_stage;
    let mut before = 0.0;
    let result = job
        .engines
        .run(Engine::Ffmpeg)
        .args(["-v", "repeat+level+warning", "-nostdin", "-y"])
        .args(["-progress", "pipe:1", "-stats_period", "0.25"])
        .args(open(job.from))
        .args(arguments(media, plan, job.to, chip))
        .args(["-f", muxer(job.to)])
        .args([file(job.output)])
        .patience(patience)
        .input(job.input)
        .lines(job.cancel, |line| {
            let done = line
                .strip_prefix("out_time_us=")
                .and_then(|t| t.parse().ok());
            if let Some(done) = done.map(|us: f64| us / 1e6 / total)
                && done > before
                && done <= 1.0
            {
                before = done;
                on_stage(Stage::Converting(done as f32));
            }
        });
    let log = match result {
        Ok(log) => log,
        Err(RunError::Failed { log, .. }) if is_cut(&log) || cannot_read(&log) => {
            return Err(Problem::Damaged(log));
        }
        Err(RunError::Failed { log, .. }) => return Err(Problem::Refused(Engine::Ffmpeg, log)),
        Err(e) => return Err(Problem::from_run(e, Engine::Ffmpeg)),
    };
    let faults = log.lines().filter(|l| l.contains("[error]")).count();
    // After damage inside a Matroska file, FFmpeg jumps to the next part that it understands.
    let jumped = |l: &str| l.contains("[in#0/matroska") && l.contains("[error]");
    if is_cut(&log) || log.lines().any(jumped) || faults as f64 > 2.0 + total / SECONDS_PER_FAULT {
        return Err(Problem::Damaged(log));
    }
    Ok(Faults(faults))
}

/// The prefix keeps FFmpeg from reading a meaning into the name.
fn file(path: &Path) -> std::ffi::OsString {
    let mut name = std::ffi::OsString::from("file:");
    name.push(path);
    name
}

fn muxer(format: Format) -> &'static str {
    match format {
        Mkv => "matroska",
        M4a => "ipod",
        other => other.extension(),
    }
}

/// The original ends in the middle. FFmpeg often calls that a success.
fn is_cut(log: &str) -> bool {
    [
        "ended prematurely",
        "partial file",
        "Packet corrupt",
        "corrupt input packet",
        "runcat",
        "filesize and duration do not match",
    ]
    .iter()
    .any(|words| log.contains(words))
}

fn cannot_read(log: &str) -> bool {
    log.lines().any(|line| {
        line.contains("Error opening input") || line.contains("[in#0") && line.contains("[error]")
    })
}

fn arguments(media: &Media, plan: &Plan, to: Format, chip: Option<Chip>) -> Vec<String> {
    let mut args: Vec<String> = Vec::new();
    let mut add = |list: &[&str]| args.extend(list.iter().map(|a| (*a).to_owned()));
    if let Some(sound) = media.streams.iter().find(|s| s.kind == StreamKind::Sound)
        && media.is_ogg
    {
        // OGG keeps the title and artist with the sound, all others with the file.
        add(&["-map_metadata:g", &format!("0:s:{}", sound.index)]);
    }
    for (i, part) in plan.parts.iter().enumerate() {
        let Some(stream) = media.streams.iter().find(|s| s.index == part.stream) else {
            continue;
        };
        let option = |name: &str| format!("-{name}:{i}");
        if part.how == How::Encode(Codec::Gif) {
            // One set of 256 colours for each picture. One set for all would need the whole film in
            // memory first.
            let filter = format!(
                "[0:{}]{},split[a][b];[a]palettegen=stats_mode=single[p];[b][p]paletteuse=new=1",
                part.stream,
                picture_filter(stream, true)
            );
            add(&["-filter_complex", &filter]);
            continue;
        }
        add(&["-map", &format!("0:{}", part.stream)]);
        match part.how {
            How::Copy => {
                add(&[&option("c"), "copy"]);
                if stream.codec == "hevc" && matches!(to, Mp4 | Mov) {
                    // The name under which Apple's players look for it.
                    add(&[&option("tag"), "hvc1"]);
                }
                if part.kind == StreamKind::Cover {
                    add(&[&option("disposition"), "attached_pic"]);
                }
            }
            How::Encode(codec) => {
                add(&[&option("c"), encoder(codec, chip)]);
                if part.kind == StreamKind::Video {
                    add(&[&option("filter"), &picture_filter(stream, false)]);
                }
                let per_channel = |kbit: u32| format!("{}k", kbit * stream.channels.clamp(1, 6));
                match codec {
                    Codec::H264 => match chip {
                        Some(Chip::Intel) => add(&[&option("global_quality"), "23"]),
                        Some(Chip::Nvidia) => add(&[&option("cq"), "23", &option("b"), "0"]),
                        Some(Chip::Amd) => {
                            add(&[&option("rc"), "cqp", &option("qp_i"), "22"]);
                            add(&[&option("qp_p"), "24"]);
                        }
                        None if plan.smallest => {
                            add(&[&option("crf"), "28", &option("preset"), "slow"]);
                        }
                        None => add(&[&option("crf"), "23", &option("preset"), "medium"]),
                    },
                    Codec::Vp9 => {
                        let (crf, deadline, speed) = match plan.smallest {
                            true => ("38", "good", "4"),
                            false => ("30", "realtime", "5"),
                        };
                        add(&[&option("crf"), crf, &option("b"), "0"]);
                        add(&[&option("deadline"), deadline, &option("cpu-used"), speed]);
                        add(&[&option("row-mt"), "1", &option("tile-columns"), "2"]);
                    }
                    Codec::Aac => add(&[&option("b"), &per_channel(96)]),
                    Codec::Opus => {
                        add(&[&option("b"), &per_channel(64)]);
                        // It knows only the usual places for loudspeakers.
                        let layouts = "aformat=channel_layouts=7.1|5.1|stereo|mono";
                        add(&[&option("filter"), layouts]);
                    }
                    Codec::Mp3 => {
                        add(&[&option("q"), "2"]);
                        if stream.channels > 2 {
                            add(&[&option("ac"), "2"]);
                        }
                    }
                    Codec::Vorbis => add(&[&option("q"), "6"]),
                    Codec::Flac if stream.is_deep => add(&[&option("sample_fmt"), "s32"]),
                    Codec::Flac => add(&[&option("sample_fmt"), "s16"]),
                    _ => {}
                }
            }
        }
    }
    add(match to {
        // The table of contents goes to the front, so that a browser can start at once.
        Mp4 | M4a | Mov => &["-movflags", "+faststart"],
        Mp3 => &["-id3v2_version", "3"],
        Wav => &["-rf64", "auto"],
        _ => &[],
    });
    args
}

fn encoder(codec: Codec, chip: Option<Chip>) -> &'static str {
    match codec {
        Codec::H264 => chip.map_or("libx264", Chip::encoder),
        Codec::Vp9 => "libvpx-vp9",
        Codec::Mp3 => "libmp3lame",
        Codec::Vorbis => "libvorbis",
        Codec::Opus => "libopus",
        other => other.name(),
    }
}

/// Turns any picture into one that every player can show.
fn picture_filter(stream: &Stream, gif: bool) -> String {
    let mut steps = Vec::new();
    if stream.is_interlaced {
        steps.push("bwdif");
    }
    if stream.is_hdr {
        steps.push(
            "zscale=t=linear:npl=100,format=gbrpf32le,zscale=p=bt709,\
             tonemap=hable:desat=0,zscale=t=bt709:m=bt709:r=tv",
        );
    }
    if gif {
        steps.push("fps=12.5");
        steps.push("scale='trunc(min(480,iw)/2)*2':-2:flags=lanczos");
    } else {
        // Both encoders store colours for blocks of 2 x 2, so an odd line has to go.
        steps.push("scale=trunc(iw/2)*2:trunc(ih/2)*2");
        steps.push("format=yuv420p");
    }
    steps.join(",")
}

// ---- verify ----

/// Looks at the new file as if nobody knew where it came from, then decodes all of it.
fn verify(
    job: &mut Job,
    media: &Media,
    plan: &Plan,
    faults: Faults,
) -> Result<Vec<String>, Problem> {
    (job.on_stage)(Stage::Checking);
    let wrong = |why: String| Problem::CheckFailed(why);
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
    for ((part, stream), length) in plan.parts.iter().zip(streams).zip(ends) {
        let Some(original) = media.streams.iter().find(|s| s.index == part.stream) else {
            continue;
        };
        check_stream(part, original, stream, job.to).map_err(wrong)?;
        let Some(length) = length else { continue };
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
    let mut notes = plan.notes.clone();
    let size = |path| std::fs::metadata(path).map(|m| m.len());
    if plan.smallest && size(job.output)? >= size(job.input).map_err(Problem::Input)? {
        notes.push("This is not smaller than the original, which was already packed well.".into());
    }
    if faults.0 > 0 {
        notes.push("A few moments of this file are damaged. The new file shows them too.".into());
    }
    Ok(notes)
}

fn check_stream(part: &Part, original: &Stream, new: &Stream, to: Format) -> Result<(), String> {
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
    let upright = |s: &Stream| match s.is_turned {
        true => (s.height, s.width),
        false => (s.width, s.height),
    };
    let (width, height) = upright(original);
    let (new_width, new_height) = upright(new);
    let right = match part.how {
        How::Copy => (width, height) == (new_width, new_height),
        How::Encode(_) if to == Gif => {
            let shape = f64::from(new_width) * f64::from(height) / f64::from(width);
            new_width <= 480 && (shape - f64::from(new_height)).abs() <= 2.0
        }
        How::Encode(_) => (width / 2 * 2, height / 2 * 2) == (new_width, new_height),
    };
    if right {
        Ok(())
    } else {
        Err(format!(
            "{new_width} x {new_height} from {width} x {height}"
        ))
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
fn measure(job: &Job, stream: &Stream) -> Result<f64, Problem> {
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
