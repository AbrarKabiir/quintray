//! Real videos and sounds through the real engine. ffprobe is asked directly, not through Quintray.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::fs;
use std::path::Path;
use std::thread;
use std::time::Duration;

use common::{Workplace, each, ffmpeg, ffprobe, fixture};
use quintray_core::convert::{Problem, Request, Stage, convert};
use quintray_core::formats::Format::{self, Flac, Gif, M4a, Mkv, Mov, Mp3, Mp4, Ogg, Wav, Webm};
use quintray_core::formats::Kind;
use quintray_core::process::Cancel;

const CLIPS: [&str; 7] = [
    "clip.mp4",
    "clip.mkv",
    "clip.mov",
    "clip.webm",
    "clip.avi",
    "phone.mov",
    "live.webm",
];
const TONES: [&str; 5] = ["tone.mp3", "tone.m4a", "tone.wav", "tone.flac", "tone.ogg"];

fn format_of(name: &str) -> Format {
    Format::from_extension(name.rsplit('.').next().unwrap()).unwrap()
}

fn seconds(path: &Path) -> f64 {
    ffprobe("format=duration", path)[0].parse().unwrap()
}

fn codecs(path: &Path) -> Vec<String> {
    ffprobe("stream=codec_name", path)
}

#[test]
fn every_video_becomes_every_other_kind() {
    let pairs: Vec<_> = CLIPS
        .iter()
        .flat_map(|name| {
            format_of(name)
                .targets()
                .into_iter()
                .map(move |to| (*name, to))
        })
        .collect();
    each(&pairs, |&(name, to)| {
        let work = Workplace::new();
        let done = work.convert(&fixture(name), to);
        let done = done.unwrap_or_else(|e| panic!("{name} to {to:?}: {e:?}"));
        let pair = format!("{name} to {to:?}: {:?}", codecs(&done.path));
        assert!((seconds(&done.path) - 2.0).abs() < 0.1, "{pair}");
        let kinds = ffprobe("stream=codec_type", &done.path);
        let hoped: &[&str] = match to {
            Gif => &["video"],
            _ if to.kind() == Kind::Sound => &["audio"],
            _ if name == "clip.mkv" => &["video", "audio", "subtitle"],
            _ => &["video", "audio"],
        };
        assert_eq!(kinds, hoped, "{pair}");
        assert_eq!(work.files(), [done.path]);
    });
}

#[test]
fn every_sound_becomes_every_other_kind() {
    let pairs: Vec<_> = TONES
        .iter()
        .flat_map(|name| {
            format_of(name)
                .targets()
                .into_iter()
                .map(move |to| (*name, to))
        })
        .collect();
    each(&pairs, |&(name, to)| {
        let work = Workplace::new();
        let done = work.convert(&fixture(name), to);
        let done = done.unwrap_or_else(|e| panic!("{name} to {to:?}: {e:?}"));
        assert!((seconds(&done.path) - 2.0).abs() < 0.1, "{name} to {to:?}");
        let tags = [
            ffprobe("format_tags=title,artist", &done.path),
            ffprobe("stream_tags=title,artist", &done.path),
        ]
        .concat()
        .join(",");
        assert!(tags.contains("Test tone"), "{name} to {to:?}: {tags}");
        assert!(tags.contains("Quintray"), "{name} to {to:?}: {tags}");
    });
}

#[test]
fn nothing_is_encoded_when_only_the_container_changes() {
    let packets = |path: &Path| {
        let input = path.to_str().unwrap();
        let args = ["-i", input, "-map", "0:v", "-map", "0:a", "-c", "copy"];
        let args = [
            &args[..],
            &["-bsf:v", "h264_mp4toannexb", "-f", "streamhash", "-"],
        ]
        .concat();
        let text = String::from_utf8(ffmpeg(&args)).unwrap();
        // The lines that start with # describe the container.
        let hashes = text.lines().filter(|l| !l.starts_with('#'));
        hashes.map(str::to_owned).collect::<Vec<_>>()
    };
    let work = Workplace::new();
    for to in [Mkv, Mov] {
        let done = work.convert(&fixture("clip.mp4"), to).unwrap();
        assert_eq!(packets(&done.path), packets(&fixture("clip.mp4")), "{to:?}");
        assert!(done.notes.is_empty(), "{:?}", done.notes);
    }
}

#[test]
fn a_video_that_was_held_upright_stays_upright() {
    let work = Workplace::new();
    let picture = |path: &Path| {
        let input = path.to_str().unwrap();
        let ppm = ffmpeg(&[
            "-i",
            input,
            "-frames:v",
            "1",
            "-f",
            "image2pipe",
            "-c:v",
            "ppm",
            "-",
        ]);
        image::load_from_memory(&ppm).unwrap().to_rgb8()
    };
    let original = picture(&fixture("phone.mov"));
    assert_eq!(original.dimensions(), (240, 320));
    for to in [Mp4, Mkv, Webm, Gif] {
        let done = work.convert(&fixture("phone.mov"), to).unwrap();
        let made = picture(&done.path);
        assert_eq!(made.dimensions(), (240, 320), "{to:?}");
        for (x, y) in [(20, 20), (220, 20), (20, 300), (220, 300)] {
            let (a, b) = (made.get_pixel(x, y).0, original.get_pixel(x, y).0);
            assert!(
                common::close(a, b, 24),
                "{to:?} at {x},{y}: {a:?} is not {b:?}"
            );
        }
    }
}

#[test]
fn subtitles_keep_their_words() {
    let work = Workplace::new();
    let words = |path: &Path| {
        let input = path.to_str().unwrap();
        String::from_utf8(ffmpeg(&["-i", input, "-map", "0:s", "-f", "srt", "-"])).unwrap()
    };
    let original = words(&fixture("clip.mkv"));
    assert!(original.contains("নমস্কার"), "{original}");
    for to in [Mp4, Webm, Mov] {
        let done = work.convert(&fixture("clip.mkv"), to).unwrap();
        for line in original.lines().filter(|l| l.contains(char::is_alphabetic)) {
            assert!(words(&done.path).contains(line), "{to:?} lost {line}");
        }
    }
}

#[test]
fn a_cover_picture_moves_along() {
    let work = Workplace::new();
    for to in [M4a, Flac] {
        let done = work.convert(&fixture("tone.mp3"), to).unwrap();
        let covers = ffprobe("stream_disposition=attached_pic", &done.path);
        assert_eq!(covers, ["0", "1"], "{to:?}");
        assert!(done.notes.is_empty(), "{:?}", done.notes);
    }
    let done = work.convert(&fixture("tone.mp3"), Wav).unwrap();
    assert_eq!(done.notes, ["The cover picture does not fit into WAV."]);
}

#[test]
fn a_broken_file_is_refused_and_leaves_nothing() {
    let names: Vec<_> = CLIPS.iter().chain(&TONES).collect();
    each(&names, |name| {
        let work = Workplace::new();
        let bytes = fs::read(fixture(name)).unwrap();
        let cut = work.input(&format!("cut-{name}"), &bytes[..bytes.len() * 6 / 10]);
        let mut rotten = bytes.clone();
        for byte in &mut rotten[bytes.len() * 4 / 10..bytes.len() * 7 / 10] {
            *byte ^= 0x5a;
        }
        let rotten = work.input(&format!("rotten-{name}"), &rotten);
        for input in [cut, rotten] {
            for to in [Mkv, Mp3, Wav] {
                if !format_of(name).targets().contains(&to) {
                    continue;
                }
                // Raw samples with other values are still sound. Nobody can tell.
                let raw = ["rotten-tone.wav", "rotten-clip.mov"]
                    .iter()
                    .any(|n| input.ends_with(n));
                if raw && to.kind() == Kind::Sound {
                    continue;
                }
                let result = work.convert(&input, to);
                let refused = matches!(result, Err(Problem::Damaged(_)));
                assert!(refused, "{input:?} to {to:?}: {result:?}");
                assert!(work.files().is_empty(), "{input:?}");
            }
        }
    });
}

#[test]
fn a_locked_film_and_a_silent_clip_say_so() {
    let work = Workplace::new();
    for to in [Mkv, Webm, Mp3] {
        let result = work.convert(&fixture("locked.mp4"), to);
        assert!(matches!(result, Err(Problem::Locked)), "{to:?}: {result:?}");
    }
    let result = work.convert(&fixture("silent.mp4"), Mp3);
    assert!(matches!(result, Err(Problem::NoSound)), "{result:?}");
    work.convert(&fixture("silent.mp4"), Webm).unwrap();
    assert_eq!(work.files().len(), 1);
}

#[test]
fn a_gif_is_small_and_moves() {
    let work = Workplace::new();
    let wide = work.folder().join("wide.mp4");
    let source = "testsrc2=s=1280x720:r=30:d=1";
    ffmpeg(&[
        "-f",
        "lavfi",
        "-i",
        source,
        "-pix_fmt",
        "yuv420p",
        wide.to_str().unwrap(),
    ]);
    let done = work.convert(&wide, Gif).unwrap();
    let facts = ffprobe("stream=width,height,avg_frame_rate", &done.path);
    assert_eq!(facts, ["480,270,25/2"]);
}

#[test]
fn unusual_videos_work() {
    let work = Workplace::new();
    let make = |name: &str, args: &[&str]| {
        let path = work.folder().join(name);
        ffmpeg(&[args, &[path.to_str().unwrap()]].concat());
        let bytes = fs::read(&path).unwrap();
        fs::remove_file(&path).unwrap();
        work.input(name, &bytes)
    };
    let picture = ["-f", "lavfi", "-i", "testsrc2=s=322x242:r=25:d=1"];
    let hdr_tags =
        "hdr10=1:colorprim=bt2020:transfer=smpte2084:colormatrix=bt2020nc:log-level=error";
    let hdr = make(
        "hdr.mp4",
        &[
            &picture[..],
            &[
                "-pix_fmt",
                "yuv420p10le",
                "-c:v",
                "libx265",
                "-x265-params",
                hdr_tags,
            ],
        ]
        .concat(),
    );
    let odd = ["-f", "lavfi", "-i", "testsrc2=s=321x241:r=25:d=1"];
    let odd = make(
        "odd.mkv",
        &[&odd[..], &["-pix_fmt", "yuv444p", "-c:v", "libx264"]].concat(),
    );
    let surround = "sine=d=1,aformat=channel_layouts=5.1(side)";
    let surround = make(
        "surround.mkv",
        &["-f", "lavfi", "-i", surround, "-c:a", "ac3"],
    );
    let fields = [
        "-vf",
        "interlace",
        "-flags",
        "+ilme+ildct",
        "-c:v",
        "mpeg2video",
    ];
    let fields = make("fields.mkv", &[&picture[..], &fields[..]].concat());
    // A screen recording: for three seconds nothing changes, so there are no pictures.
    let still = ["-f", "lavfi", "-i", "testsrc2=s=322x242:r=25:d=4"];
    let still = [
        &still[..],
        &[
            "-vf",
            "select='lt(n,10)+between(n,90,92)'",
            "-fps_mode",
            "vfr",
        ],
    ];
    let still = make(
        "still.mkv",
        &[&still.concat()[..], &["-pix_fmt", "yuv420p"]].concat(),
    );

    let done = work.convert(&hdr, Webm).unwrap();
    let facts = ffprobe("stream=pix_fmt,color_transfer", &done.path);
    assert_eq!(facts, ["yuv420p,bt709"]);
    for to in [Mp4, Webm, Gif] {
        let done = work.convert(&odd, to).unwrap();
        assert_eq!(
            ffprobe("stream=width,height", &done.path),
            ["320,240"],
            "{to:?}"
        );
    }
    let done = work.convert(&surround, Webm).unwrap();
    assert_eq!(
        ffprobe("stream=codec_name,channels", &done.path),
        ["opus,6"]
    );
    let done = work.convert(&surround, Mp3).unwrap();
    assert_eq!(ffprobe("stream=codec_name,channels", &done.path), ["mp3,2"]);
    let done = work.convert(&fields, Mp4).unwrap();
    assert_eq!(ffprobe("stream=field_order", &done.path), ["progressive"]);
    for to in [Mp4, Webm, Mov] {
        let done = work.convert(&still, to).unwrap();
        assert!((seconds(&done.path) - 3.72).abs() < 0.05, "{to:?}");
    }
}

/// The check compares pictures, and must not refuse a good video because its pictures are hard to
/// tell apart, or because each one is new.
#[test]
fn flicker_and_darkness_are_no_mistakes() {
    let work = Workplace::new();
    // Drawn small, because this filter works on one pixel after the other.
    let flicker = "nullsrc=s=64x36:r=30:d=2,geq=r='128+127*sin(N*2.1+X/5)'\
        :g='128+127*sin(N*3.7+Y/4)':b='128+127*sin(N*1.3+X/3+Y/9)',scale=640:360";
    let sources = [
        ("flicker.avi", flicker),
        ("black.avi", "color=black:s=320x180:r=30:d=2"),
        ("one.avi", "testsrc2=s=320x180:r=30:d=0.03"),
        ("slow.avi", "testsrc2=s=320x180:r=1:d=4"),
    ];
    let mut pairs = Vec::new();
    for (name, source) in sources {
        let clip = work.input(name, b"");
        let coded = ["-c:v", "mpeg4", "-q:v", "2", clip.to_str().unwrap()];
        ffmpeg(&[&["-f", "lavfi", "-i", source][..], &coded].concat());
        pairs.extend([Mp4, Webm, Gif].map(|to| (clip.clone(), to)));
    }
    each(&pairs, |(clip, to)| {
        let result = Workplace::new().convert(clip, *to);
        assert!(result.is_ok(), "{clip:?} to {to:?}: {result:?}");
    });
}

#[test]
fn music_without_a_written_length_works() {
    let work = Workplace::new();
    let path = work.folder().join("radio.mp3");
    // Loud, then silent. A guess from the first seconds is far too short.
    let source = "aevalsrc='if(lt(t,2),random(0)-0.5,0)':d=30:s=44100";
    let plain = ["-c:a", "libmp3lame", "-q:a", "2", "-write_xing", "0"];
    ffmpeg(
        &[
            &["-f", "lavfi", "-i", source][..],
            &plain,
            &[path.to_str().unwrap()],
        ]
        .concat(),
    );
    assert!((seconds(&path) - 30.0).abs() > 1.0, "{}", seconds(&path));
    let done = work.convert(&path, Wav).unwrap();
    assert!((seconds(&done.path) - 30.0).abs() < 0.1);
}

#[test]
fn a_file_with_a_scratch_is_converted_and_says_so() {
    let work = Workplace::new();
    let mut with_note = 0;
    for tenth in 3..9 {
        let mut bytes = fs::read(fixture("clip.avi")).unwrap();
        // A few bytes inside one picture. Players show a flicker there.
        let at = bytes.len() * tenth / 10;
        for byte in &mut bytes[at..at + 3] {
            *byte ^= 0xff;
        }
        match work.convert(&work.input("scratch.avi", &bytes), Mp4) {
            Ok(done) if done.notes.is_empty() => {}
            Ok(done) => {
                assert!(done.notes[0].contains("damaged"), "{:?}", done.notes);
                with_note += 1;
            }
            Err(problem) => assert!(matches!(problem, Problem::Damaged(_)), "{problem:?}"),
        }
    }
    assert!(with_note > 0);
}

#[test]
fn progress_goes_up_and_the_check_comes_last() {
    let work = Workplace::new();
    let mut stages = Vec::new();
    let request = Request {
        input: fixture("clip.mp4"),
        to: Webm,
        folder: work.folder().to_owned(),
        smallest: false,
    };
    let mut note = |stage| {
        if !matches!(stage, Stage::Naming(_)) {
            stages.push(stage);
        }
    };
    convert(&work.engines, &request, &Cancel::default(), &mut note).unwrap();
    let share = |s: &Stage| match s {
        Stage::Converting(share) => *share,
        _ => 1.0,
    };
    assert_eq!(stages.first(), Some(&Stage::Converting(0.0)));
    assert_eq!(stages.last(), Some(&Stage::Checking));
    assert!(stages.iter().map(share).is_sorted(), "{stages:?}");
}

#[test]
fn cancel_leaves_nothing() {
    let work = Workplace::new();
    let long = work.folder().join("long.mp4");
    let source = "testsrc2=s=1920x1080:r=30:d=10";
    let fast = ["-preset", "ultrafast", "-pix_fmt", "yuv420p"];
    ffmpeg(
        &[
            &["-f", "lavfi", "-i", source][..],
            &fast,
            &[long.to_str().unwrap()],
        ]
        .concat(),
    );
    let input = work.input("long.mp4", &fs::read(&long).unwrap());
    fs::remove_file(long).unwrap();
    for (to, wait) in [
        (Webm, 0),
        (Webm, 60),
        (Webm, 300),
        (Webm, 900),
        (Mkv, 250),
        (Mkv, 400),
    ] {
        let cancel = Cancel::default();
        let result = thread::scope(|both| {
            let job = both.spawn(|| work.convert_until(&input, to, &cancel));
            thread::sleep(Duration::from_millis(wait));
            cancel.cancel();
            job.join().unwrap()
        });
        assert!(
            matches!(result, Err(Problem::Cancelled)),
            "{wait} ms: {result:?}"
        );
        assert!(work.files().is_empty(), "{wait} ms");
    }
}

#[test]
fn an_ogg_can_hold_the_sound_of_a_webm_as_it_is() {
    let work = Workplace::new();
    let done = work.convert(&fixture("clip.webm"), Ogg).unwrap();
    assert_eq!(codecs(&done.path), ["opus"]);
}

#[test]
fn the_proof_says_how_long_the_new_file_plays() {
    let both = "Checked. 2 s, sound and picture match.";
    let picture = "Checked. 2 s, the picture matches.";
    let sound = "Checked. 2 s, as long as the original.";
    for (name, to, hoped) in [
        ("clip.mkv", Mp4, both),
        ("clip.mp4", Webm, both),
        ("silent.mp4", Mkv, picture),
        ("clip.mp4", Gif, picture),
        ("clip.mp4", Mp3, sound),
        ("tone.wav", Flac, sound),
    ] {
        let done = Workplace::new().convert(&fixture(name), to).unwrap();
        assert_eq!(done.proof, hoped, "{name} to {to:?}");
    }
}
