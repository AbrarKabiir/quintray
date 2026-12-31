//! The adapter for FFmpeg: videos and sounds.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{self, Read};
use std::path::Path;
use std::time::Duration;

use serde::Deserialize;

use crate::convert::{Job, Passed, Problem, Stage};
use crate::engines::{Chip, Engine, Engines};
use crate::formats::Format::{self, Avi, Flac, Gif, M4a, Mkv, Mov, Mp3, Mp4, Ogg, Wav, Webm};
use crate::media_check::verify;
use crate::media_plan::{Codec, How, Media, Plan, Stream, StreamKind, Target, plans};
use crate::output::check_space;
use crate::process::{Cancel, RunError};

/// A scratch is a fault or two. With more than one in ten seconds, a file is broken.
const SECONDS_PER_FAULT: f64 = 10.0;

pub(crate) fn convert(job: &mut Job) -> Result<Passed, Problem> {
    (job.on_stage)(Stage::Converting(0.0));
    let media = probe_whole(job.engines, job.input, job.from, job.cancel)?;
    let plans = plans(&media, job.to, job.smallest)?;
    if let Some(folder) = job.output.parent() {
        // The best guess for a copy. A new encoding is rarely larger.
        let size = std::fs::metadata(job.input).map_err(Problem::Input)?.len();
        let all = plans.iter().any(|p| p.parts.len() > 1);
        check_space(folder, if all { size } else { 1_000_000 })?;
    }
    let mut problem = Problem::NoPicture;
    for (plan, chip) in plans.iter().flat_map(|plan| makers(job.engines, plan)) {
        let made = run(job, &media, plan, chip, Pass::Only);
        match made.and_then(|faults| verify(job, &media, plan, faults)) {
            Ok(passed) => return Ok(passed),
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

/// Asks what is in the file of a person, unless it is cut off.
pub(crate) fn probe_whole(
    engines: &Engines,
    path: &Path,
    format: Format,
    cancel: &Cancel,
) -> Result<Media, Problem> {
    if is_shorter_than_it_says(path).map_err(Problem::Input)? {
        return Err(Problem::Damaged("shorter than its header says".into()));
    }
    probe(engines, path, format, cancel)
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

/// What every program writes into a video. It says nothing about the person.
const HARMLESS: [&str; 8] = [
    "major_brand",
    "minor_version",
    "compatible_brands",
    "handler_name",
    "vendor_id",
    "encoder",
    "language",
    "duration",
];

#[derive(Deserialize)]
struct TagOutput {
    #[serde(default)]
    streams: Vec<Tagged>,
    #[serde(default)]
    chapters: Vec<Tagged>,
    #[serde(default)]
    format: Tagged,
}

#[derive(Deserialize, Default)]
struct Tagged {
    #[serde(default)]
    tags: BTreeMap<String, String>,
}

/// The names of all notes in a video, such as "location" and "creation_time".
pub(crate) fn tags(
    engines: &Engines,
    path: &Path,
    format: Format,
    cancel: &Cancel,
) -> Result<Vec<String>, Problem> {
    let said = engines
        .run(Engine::Ffprobe)
        .args(["-v", "error", "-of", "json"])
        .args(["-show_entries", "format_tags:stream_tags:chapter_tags"])
        .args(open(format))
        .input(path)
        .read(cancel)
        .map_err(|e| Problem::from_run(e, Engine::Ffprobe))?;
    let found: TagOutput =
        serde_json::from_slice(&said.stdout).map_err(|e| Problem::Damaged(e.to_string()))?;
    let all = found.streams.into_iter().chain(found.chapters);
    let names = all
        .chain([found.format])
        .flat_map(|part| part.tags.into_keys());
    Ok(names
        .filter(|name| !HARMLESS.contains(&name.to_lowercase().as_str()))
        .collect())
}

/// The file comes in as an open handle. The engine may not open anything that the file points to.
pub(crate) fn open(format: Format) -> Vec<&'static str> {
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

pub(crate) fn number(text: Option<&str>) -> Option<f64> {
    text?.parse().ok()
}

/// "30000/1001"
pub(crate) fn ratio(text: &str) -> Option<f64> {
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
pub(crate) struct Faults(pub usize);

/// To hit a size, x264 goes through the video twice: once to see where it is hard to pack, and once to
/// write it. The folder holds what it found out.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Pass<'a> {
    Only,
    First(&'a Path),
    Second(&'a Path),
}

impl Pass<'_> {
    /// Measuring takes about a third of the time.
    fn share(self, done: f64) -> f32 {
        const FIRST: f64 = 0.35;
        let share = match self {
            Pass::Only => done,
            Pass::First(_) => done * FIRST,
            Pass::Second(_) => FIRST + done * (1.0 - FIRST),
        };
        share as f32
    }
}

pub(crate) fn run(
    job: &mut Job,
    media: &Media,
    plan: &Plan,
    chip: Option<Chip>,
    pass: Pass,
) -> Result<Faults, Problem> {
    let patience = Duration::from_secs(if chip.is_some() { 15 } else { 60 });
    let total = media.seconds.unwrap_or(0.0);
    let on_stage = &mut *job.on_stage;
    let mut before = 0.0;
    let mut to = vec!["-f".into(), muxer(job.to).into(), file(job.output)];
    if let Pass::First(_) = pass {
        to = vec!["-f".into(), "null".into(), "-".into()];
    }
    let result = job
        .engines
        .run(Engine::Ffmpeg)
        .args(["-v", "repeat+level+warning", "-nostdin", "-y"])
        .args(["-progress", "pipe:1", "-stats_period", "0.25"])
        .args(open(job.from))
        .args(arguments(media, plan, job.to, chip, pass))
        .args(to)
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
                on_stage(Stage::Converting(pass.share(done)));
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

fn arguments(
    media: &Media,
    plan: &Plan,
    to: Format,
    chip: Option<Chip>,
    pass: Pass,
) -> Vec<String> {
    let mut args: Vec<String> = Vec::new();
    let mut add = |list: &[&str]| args.extend(list.iter().map(|a| (*a).to_owned()));
    if let Some(sound) = media.streams.iter().find(|s| s.kind == StreamKind::Sound)
        && media.is_ogg
    {
        // OGG keeps the title and artist with the sound, all others with the file.
        add(&["-map_metadata:g", &format!("0:s:{}", sound.index)]);
    }
    if plan.clean {
        // Without "bitexact", FFmpeg writes its own name into the file.
        add(&[
            "-map_metadata",
            "-1",
            "-map_chapters",
            "-1",
            "-fflags",
            "+bitexact",
        ]);
    }
    for (i, part) in plan.parts.iter().enumerate() {
        let Some(stream) = media.streams.iter().find(|s| s.index == part.stream) else {
            continue;
        };
        if matches!(pass, Pass::First(_)) && part.kind != StreamKind::Video {
            continue;
        }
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
                    let mut filter = picture_filter(stream, false);
                    if let Some(Target { width, height, .. }) = plan.target {
                        filter += &format!(",scale={width}:{height}:flags=lanczos");
                    }
                    add(&[&option("filter"), &filter]);
                }
                let per_channel = |kbit: u32| format!("{}k", kbit * stream.channels.clamp(1, 6));
                if let Some(target) = plan.target {
                    match (codec, target.video) {
                        (Codec::H264, Some(bits)) => {
                            add(&[&option("b"), &bits.to_string(), &option("preset"), "medium"]);
                            let (number, folder) = match pass {
                                Pass::First(folder) => ("1", folder),
                                Pass::Second(folder) => ("2", folder),
                                Pass::Only => continue,
                            };
                            let notes = folder.join("film");
                            add(&[&option("pass"), number]);
                            add(&[&option("passlogfile"), &notes.to_string_lossy()]);
                            continue;
                        }
                        (Codec::Aac, _) => {
                            add(&[&option("b"), &target.sound.to_string(), &option("ac"), "2"]);
                            continue;
                        }
                        _ => {}
                    }
                }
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
pub(crate) fn picture_filter(stream: &Stream, gif: bool) -> String {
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
