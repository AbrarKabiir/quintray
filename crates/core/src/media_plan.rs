//! Decides what happens to each stream of a video or a sound. It starts no engine.

use crate::convert::Problem;
use crate::formats::Format::{self, Flac, Gif, M4a, Mkv, Mov, Mp3, Mp4, Ogg, Wav, Webm};
use crate::formats::Kind;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StreamKind {
    Video,
    Sound,
    Subtitle,
    /// The picture of an album. It looks like a video with one frame.
    Cover,
    #[default]
    Other,
}

/// What ffprobe says about one stream.
#[derive(Debug, Clone, Default)]
pub struct Stream {
    pub index: usize,
    pub kind: StreamKind,
    pub codec: String,
    /// The way pixels are stored, such as `yuv420p`.
    pub pixels: String,
    pub width: u32,
    pub height: u32,
    /// Phones film sideways and write down the turn.
    pub is_turned: bool,
    pub is_interlaced: bool,
    pub is_hdr: bool,
    pub channels: u32,
    /// Sound with more than 16 bits, from a studio and not from a film.
    pub is_deep: bool,
    pub is_default: bool,
    pub frames_per_second: f64,
    pub seconds: Option<f64>,
}

impl Stream {
    /// How long one picture of a video is on the screen. Sound has none.
    pub fn one_picture(&self) -> f64 {
        if self.frames_per_second > 0.0 {
            1.0 / self.frames_per_second
        } else {
            0.0
        }
    }

    /// Width and height as a person sees them.
    pub fn upright(&self) -> (u32, u32) {
        if self.is_turned {
            (self.height, self.width)
        } else {
            (self.width, self.height)
        }
    }
}

/// A whole file.
#[derive(Debug, Clone, Default)]
pub struct Media {
    pub streams: Vec<Stream>,
    /// Encrypted, like a rented film.
    pub locked: bool,
    pub is_ogg: bool,
    pub seconds: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Codec {
    H264,
    Vp9,
    Gif,
    Aac,
    Mp3,
    Vorbis,
    Opus,
    Flac,
    Pcm16,
    Pcm24,
    MovText,
    WebVtt,
    SubRip,
}

impl Codec {
    /// The name ffprobe gives it.
    pub fn name(self) -> &'static str {
        match self {
            Codec::H264 => "h264",
            Codec::Vp9 => "vp9",
            Codec::Gif => "gif",
            Codec::Aac => "aac",
            Codec::Mp3 => "mp3",
            Codec::Vorbis => "vorbis",
            Codec::Opus => "opus",
            Codec::Flac => "flac",
            Codec::Pcm16 => "pcm_s16le",
            Codec::Pcm24 => "pcm_s24le",
            Codec::MovText => "mov_text",
            Codec::WebVtt => "webvtt",
            Codec::SubRip => "subrip",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum How {
    /// Moved over as it is. Fast, and nothing is lost.
    Copy,
    Encode(Codec),
}

/// One stream of the new file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Part {
    /// Its place in the original.
    pub stream: usize,
    pub kind: StreamKind,
    pub how: How,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub parts: Vec<Part>,
    pub smallest: bool,
    pub notes: Vec<String>,
    /// Set when the new file has to fit under a limit.
    pub target: Option<Target>,
    /// Leave out all that is written about the film: place, time, camera, title.
    pub clean: bool,
}

/// How large a picture may be, and how many bits a second gets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Target {
    pub width: u32,
    pub height: u32,
    /// `None` when only the width counts.
    pub video: Option<u64>,
    pub sound: u64,
}

const PICTURE_SUBTITLES: [&str; 4] = ["hdmv_pgs_subtitle", "dvd_subtitle", "dvb_subtitle", "xsub"];

/// The ways to make this file, best first. The second one is there for when a copy fails.
pub fn plans(media: &Media, to: Format, smallest: bool) -> Result<Vec<Plan>, Problem> {
    if media.locked {
        return Err(Problem::Locked);
    }
    let first = plan(media, to, smallest)?;
    let video_is_copied = first
        .parts
        .iter()
        .any(|p| p.kind == StreamKind::Video && p.how == How::Copy);
    let mut plans = vec![first];
    if video_is_copied {
        plans.push(encode_all(media, to)?);
    }
    Ok(plans)
}

fn encode_all(media: &Media, to: Format) -> Result<Plan, Problem> {
    let mut media = media.clone();
    for stream in &mut media.streams {
        if matches!(stream.kind, StreamKind::Video | StreamKind::Sound) {
            stream.codec = "unknown".into();
        }
    }
    plan(&media, to, false)
}

fn plan(media: &Media, to: Format, smallest: bool) -> Result<Plan, Problem> {
    let of = |kind| media.streams.iter().filter(move |s| s.kind == kind);
    let video = of(StreamKind::Video).next();
    let has_sound = of(StreamKind::Sound).next().is_some();
    if video.is_none() && !has_sound {
        return Err(Problem::Damaged("no video and no sound".into()));
    }
    let mut notes = Vec::new();
    let mut parts = Vec::new();
    let mut add = |stream: &Stream, how| {
        parts.push(Part {
            stream: stream.index,
            kind: stream.kind,
            how,
        });
    };
    if to == Gif {
        add(video.ok_or(Problem::NoPicture)?, How::Encode(Codec::Gif));
        if has_sound {
            notes.push("A GIF has no sound.".into());
        }
    } else if to.kind() == Kind::Sound {
        let tracks = of(StreamKind::Sound).count();
        let main = of(StreamKind::Sound)
            .find(|s| s.is_default)
            .or(of(StreamKind::Sound).next())
            .ok_or(Problem::NoSound)?;
        add(main, sound(main, to));
        if tracks > 1 {
            notes.push(format!(
                "Only one of {tracks} sound tracks fits into {}.",
                to.name()
            ));
        }
        if let Some(cover) = of(StreamKind::Cover).next() {
            if matches!(to, Mp3 | M4a | Flac) {
                add(cover, How::Copy);
            } else {
                notes.push(format!(
                    "The cover picture does not fit into {}.",
                    to.name()
                ));
            }
        }
    } else {
        if let Some(video) = video {
            let how = if smallest || !stays(video, to) {
                How::Encode(if to == Webm { Codec::Vp9 } else { Codec::H264 })
            } else {
                How::Copy
            };
            add(video, how);
            if how == How::Copy && video.codec == "hevc" && matches!(to, Mp4 | Mov) {
                notes.push(
                    "The picture is stored as HEVC, which some older devices cannot play. \
                     \"Smallest file\" makes one that plays everywhere."
                        .into(),
                );
            }
        }
        for track in of(StreamKind::Sound) {
            add(track, sound(track, to));
        }
        let mut left_out = 0;
        for text in of(StreamKind::Subtitle) {
            match subtitle(&text.codec, to) {
                Some(how) => add(text, how),
                None => left_out += 1,
            }
        }
        if left_out > 0 {
            notes.push(format!(
                "Subtitles that are pictures do not fit into {}, so {left_out} {} left out.",
                to.name(),
                if left_out == 1 { "was" } else { "were" }
            ));
        }
    }
    Ok(Plan {
        parts,
        smallest: smallest && to.kind() == Kind::Video,
        notes,
        target: None,
        clean: false,
    })
}

/// Can this picture move into the new container and still play where people expect it to?
fn stays(video: &Stream, to: Format) -> bool {
    let codec = video.codec.as_str();
    let plain = matches!(video.pixels.as_str(), "yuv420p" | "yuvj420p");
    match to {
        Mkv => codec != "unknown",
        Webm => matches!(codec, "vp8" | "vp9" | "av1"),
        Mp4 => matches!(codec, "hevc" | "av1") || codec == "h264" && plain,
        Mov => matches!(codec, "h264" | "hevc" | "prores" | "mjpeg"),
        _ => false,
    }
}

fn sound(track: &Stream, to: Format) -> How {
    let codec = track.codec.as_str();
    let pcm = matches!(codec, "pcm_s16le" | "pcm_s24le");
    let (stays, codec) = match to {
        Mkv => (codec != "unknown", Codec::Aac),
        Mp4 | M4a => (
            matches!(codec, "aac" | "alac" | "mp3") && (to, codec) != (M4a, "mp3"),
            Codec::Aac,
        ),
        Mov => (pcm || matches!(codec, "aac" | "alac" | "mp3"), Codec::Aac),
        Webm => (matches!(codec, "opus" | "vorbis"), Codec::Opus),
        Mp3 => (codec == "mp3", Codec::Mp3),
        Ogg => (matches!(codec, "opus" | "vorbis"), Codec::Vorbis),
        Flac => (codec == "flac", Codec::Flac),
        Wav if track.is_deep => (pcm, Codec::Pcm24),
        _ => (pcm, Codec::Pcm16),
    };
    if stays { How::Copy } else { How::Encode(codec) }
}

/// `None` when they are pictures and the container takes only text.
fn subtitle(codec: &str, to: Format) -> Option<How> {
    let encode = |to: Codec| {
        let same = codec == to.name();
        Some(if same { How::Copy } else { How::Encode(to) })
    };
    match to {
        Mkv if codec == "mov_text" => encode(Codec::SubRip),
        Mkv => Some(How::Copy),
        _ if PICTURE_SUBTITLES.contains(&codec) => None,
        Webm => encode(Codec::WebVtt),
        _ => encode(Codec::MovText),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::Format::{Avi, Flac, Gif, M4a, Mkv, Mov, Mp3, Mp4, Ogg, Wav, Webm};

    fn stream(index: usize, kind: StreamKind, codec: &str) -> Stream {
        Stream {
            index,
            kind,
            codec: codec.into(),
            pixels: "yuv420p".into(),
            width: 1920,
            height: 1080,
            channels: 2,
            ..Stream::default()
        }
    }

    fn media(codecs: &[&str]) -> Media {
        let kind = |codec: &str| match codec {
            "h264" | "hevc" | "vp9" | "vp8" | "av1" | "mpeg4" | "prores" => StreamKind::Video,
            "mjpeg" | "png" => StreamKind::Cover,
            "subrip" | "ass" | "hdmv_pgs_subtitle" | "mov_text" | "webvtt" => StreamKind::Subtitle,
            "bin_data" => StreamKind::Other,
            _ => StreamKind::Sound,
        };
        let streams = codecs.iter().enumerate();
        Media {
            streams: streams.map(|(i, c)| stream(i, kind(c), c)).collect(),
            ..Media::default()
        }
    }

    /// "copy" or the codec, for each part of the first plan.
    fn how(codecs: &[&str], to: Format) -> Vec<&'static str> {
        describe(&plans(&media(codecs), to, false).unwrap()[0])
    }

    fn describe(plan: &Plan) -> Vec<&'static str> {
        let how = |part: &Part| match part.how {
            How::Copy => "copy",
            How::Encode(codec) => codec.name(),
        };
        plan.parts.iter().map(how).collect()
    }

    #[test]
    fn only_the_container_changes_when_that_is_enough() {
        assert_eq!(how(&["h264", "aac"], Mkv), ["copy", "copy"]);
        assert_eq!(how(&["h264", "aac"], Mov), ["copy", "copy"]);
        assert_eq!(how(&["hevc", "aac"], Mp4), ["copy", "copy"]);
        assert_eq!(how(&["vp9", "opus"], Webm), ["copy", "copy"]);
        assert_eq!(how(&["vp9", "opus"], Mkv), ["copy", "copy"]);
    }

    #[test]
    fn what_does_not_play_in_the_new_container_is_encoded() {
        assert_eq!(how(&["vp9", "opus"], Mp4), ["h264", "aac"]);
        assert_eq!(how(&["mpeg4", "mp3"], Mp4), ["h264", "copy"]);
        assert_eq!(how(&["h264", "ac3"], Mp4), ["copy", "aac"]);
        assert_eq!(how(&["h264", "aac"], Webm), ["vp9", "opus"]);
        assert_eq!(how(&["prores", "pcm_s16le"], Mp4), ["h264", "aac"]);
        assert_eq!(how(&["prores", "pcm_s16le"], Mov), ["copy", "copy"]);
    }

    #[test]
    fn a_rare_kind_of_h264_is_encoded_again() {
        let mut deep = media(&["h264", "aac"]);
        deep.streams[0].pixels = "yuv422p10le".into();
        assert_eq!(
            describe(&plans(&deep, Mp4, false).unwrap()[0]),
            ["h264", "copy"]
        );
        assert_eq!(
            describe(&plans(&deep, Mkv, false).unwrap()[0]),
            ["copy", "copy"]
        );
    }

    #[test]
    fn if_a_copy_fails_the_picture_is_encoded() {
        let plans = plans(&media(&["h264", "aac"]), Mkv, false).unwrap();
        assert_eq!(plans.len(), 2);
        assert_eq!(describe(&plans[1]), ["h264", "aac"]);
        // Nothing is left to try when everything was encoded already.
        assert_eq!(
            super::plans(&media(&["vp9", "opus"]), Mp4, false)
                .unwrap()
                .len(),
            1
        );
    }

    #[test]
    fn the_smallest_file_is_always_encoded() {
        let small = plans(&media(&["hevc", "aac"]), Mp4, true).unwrap();
        assert_eq!(describe(&small[0]), ["h264", "copy"]);
        assert_eq!(small.len(), 1);
        assert!(small[0].smallest);
        let sound = plans(&media(&["h264", "aac"]), Mp3, true).unwrap();
        assert!(!sound[0].smallest);
    }

    #[test]
    fn subtitles_come_along_when_they_can() {
        assert_eq!(
            how(&["h264", "aac", "subrip"], Mp4),
            ["copy", "copy", "mov_text"]
        );
        assert_eq!(
            how(&["h264", "aac", "mov_text"], Mkv),
            ["copy", "copy", "subrip"]
        );
        assert_eq!(
            how(&["vp9", "opus", "ass"], Webm),
            ["copy", "copy", "webvtt"]
        );
        assert_eq!(how(&["h264", "hdmv_pgs_subtitle"], Mkv), ["copy", "copy"]);

        let both = media(&["h264", "hdmv_pgs_subtitle", "subrip"]);
        let plan = plans(&both, Mp4, false).unwrap().remove(0);
        assert_eq!(describe(&plan), ["copy", "mov_text"]);
        assert_eq!(
            plan.notes,
            ["Subtitles that are pictures do not fit into MP4, so 1 was left out."]
        );
    }

    #[test]
    fn sound_is_taken_out_of_a_video() {
        assert_eq!(how(&["h264", "aac"], M4a), ["copy"]);
        assert_eq!(how(&["h264", "aac"], Mp3), ["mp3"]);
        assert_eq!(how(&["vp9", "opus"], Ogg), ["copy"]);
        assert_eq!(how(&["h264", "aac", "aac"], Wav), ["pcm_s16le"]);
        let plan = plans(&media(&["h264", "aac", "aac"]), Mp3, false)
            .unwrap()
            .remove(0);
        assert_eq!(plan.notes, ["Only one of 2 sound tracks fits into MP3."]);
    }

    #[test]
    fn the_main_sound_track_is_chosen() {
        let mut film = media(&["h264", "aac", "aac"]);
        film.streams[2].is_default = true;
        assert_eq!(plans(&film, Mp3, false).unwrap()[0].parts[0].stream, 2);
    }

    #[test]
    fn music_keeps_its_cover_where_there_is_a_place_for_it() {
        assert_eq!(how(&["mp3", "png"], M4a), ["aac", "copy"]);
        assert_eq!(how(&["mp3", "png"], Flac), ["flac", "copy"]);
        for to in [Wav, Ogg] {
            let plan = plans(&media(&["mp3", "png"]), to, false).unwrap().remove(0);
            assert_eq!(plan.parts.len(), 1);
            assert!(plan.notes[0].contains("cover"), "{:?}", plan.notes);
        }
        // A cover is no film.
        assert!(matches!(
            plans(&media(&["mp3", "png"]), Gif, false),
            Err(Problem::NoPicture)
        ));
    }

    #[test]
    fn deep_sound_stays_deep() {
        let mut studio = media(&["flac"]);
        studio.streams[0].is_deep = true;
        assert_eq!(
            describe(&plans(&studio, Wav, false).unwrap()[0]),
            ["pcm_s24le"]
        );
    }

    #[test]
    fn what_is_missing_has_a_name() {
        let silent = media(&["h264"]);
        assert!(matches!(plans(&silent, Mp3, false), Err(Problem::NoSound)));
        assert_eq!(describe(&plans(&silent, Mkv, false).unwrap()[0]), ["copy"]);
        assert!(matches!(
            plans(&media(&["bin_data"]), Mkv, false),
            Err(Problem::Damaged(_))
        ));
        let mut locked = media(&["h264", "aac"]);
        locked.locked = true;
        assert!(matches!(plans(&locked, Mkv, false), Err(Problem::Locked)));
    }

    #[test]
    fn a_gif_has_only_the_picture() {
        let plan = plans(&media(&["h264", "aac", "subrip"]), Gif, false)
            .unwrap()
            .remove(0);
        assert_eq!(describe(&plan), ["gif"]);
        assert_eq!(plan.notes, ["A GIF has no sound."]);
        assert!(
            plans(&media(&["h264"]), Gif, false).unwrap()[0]
                .notes
                .is_empty()
        );
    }

    #[test]
    fn hevc_in_an_mp4_comes_with_advice() {
        let plan = plans(&media(&["hevc", "aac"]), Mp4, false)
            .unwrap()
            .remove(0);
        assert!(plan.notes[0].contains("Smallest file"), "{:?}", plan.notes);
    }

    #[test]
    fn every_mix_of_streams_gets_a_plan_or_a_reason() {
        let all = [
            "h264",
            "hevc",
            "vp9",
            "mpeg4",
            "aac",
            "opus",
            "pcm_s24le",
            "wmav2",
            "png",
            "subrip",
            "dvd_subtitle",
            "bin_data",
        ];
        for a in all {
            for b in all {
                for from in [Mp4, Avi, Mkv, Ogg] {
                    for to in from.targets() {
                        if let Ok(plans) = plans(&media(&[a, b]), to, false) {
                            for plan in plans {
                                assert!(!plan.parts.is_empty(), "{a} and {b} to {to:?}");
                            }
                        }
                    }
                }
            }
        }
    }
}
