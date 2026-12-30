//! Everything that a person, a drive or a stranger's file can do to a conversion. Whatever happens,
//! there is one good new file or none, the original stays as it was, and there is a clear answer.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use common::{Workplace, each, ffprobe, fixture, magick};
use quintray_core::convert::{Done, Problem, Request, Stage, convert};
use quintray_core::formats::Format::{self, Avif, Bmp, Gif, Jpg, Mkv, Mp3, Mp4, Ogg, Png, Webp};
use quintray_core::process::Cancel;

/// One small job for each way through the engines.
const JOBS: [(&str, Format); 5] = [
    ("photo.jpg", Webp),
    ("photo.heic", Jpg),
    ("clip.mp4", Mkv),
    ("clip.webm", Gif),
    ("tone.mp3", Ogg),
];

/// Every picture, clip and sound. The documents have tests of their own.
fn all_fixtures() -> Vec<String> {
    let folder = fixture("photo.jpg").parent().unwrap().to_owned();
    let names = fs::read_dir(folder).unwrap();
    names
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| Format::from_extension(name.rsplit('.').next().unwrap()).is_some())
        .collect()
}

fn format_of(name: &str) -> Format {
    Format::from_extension(name.rsplit('.').next().unwrap()).unwrap()
}

/// Windows changes some names on their way to the drive, but not with this in front.
fn as_written(path: &Path) -> PathBuf {
    let mut long = OsString::from(r"\\?\");
    long.push(path);
    long.into()
}

/// A sentence for a person, not for a programmer.
fn reads_well(problem: &Problem) {
    let text = problem.to_string();
    assert!(text.ends_with('.') && text.len() < 200, "{text:?}");
    for word in ["Error", "error", "0x", "os error", "{", "panicked"] {
        assert!(!text.contains(word), "{text:?}");
    }
}

/// Numbers that look random and are the same in each run.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % sides as u64) as usize
    }
}

#[test]
fn random_damage_gives_a_whole_file_or_none() {
    let mut jobs = Vec::new();
    for name in all_fixtures() {
        for seed in 1..=6_u64 {
            jobs.push((name.clone(), seed));
        }
    }
    each(&jobs, |(name, seed)| {
        let mut dice = Dice(seed * 7_919 + name.len() as u64);
        let mut bytes = fs::read(fixture(name)).unwrap();
        // The first bytes hold the most dangerous numbers: sizes, counts and offsets.
        let reach = if seed % 2 == 0 { bytes.len() } else { 600 };
        for _ in 0..=dice.roll(8) {
            let at = dice.roll(reach.min(bytes.len()));
            bytes[at] = dice.roll(256) as u8;
        }
        if *seed == 5 {
            bytes.truncate(dice.roll(bytes.len()));
        }
        let work = Workplace::new();
        let input = work.input(name, &bytes);
        let targets = format_of(name).targets();
        let to = targets[dice.roll(targets.len())];
        let start = Instant::now();
        let result = work.convert(&input, to);
        assert!(start.elapsed() < Duration::from_secs(60), "{name} {seed}");
        match result {
            Ok(done) => {
                assert_eq!(work.files(), std::slice::from_ref(&done.path));
                let seen = ffprobe("stream=codec_type", &done.path);
                assert!(!seen.is_empty(), "{name} {seed} to {to:?}");
            }
            Err(problem) => {
                reads_well(&problem);
                assert!(work.files().is_empty(), "{name} {seed}: {problem:?}");
            }
        }
    });
}

#[test]
fn no_name_is_too_odd() {
    let long = "ক".repeat(240);
    let names = [
        "-version",
        "-i",
        "%03d %d %s",
        "[0] {a,b} (1)",
        "@list",
        "a & calc.exe & b",
        "$(calc) `calc` %PATH% !x!",
        "it's 100% ' done; rm",
        "photo.jpg",
        "...",
        " leading and trailing ",
        "trailing dot.",
        "CON",
        "nul",
        "COM1.old",
        "ছবি 🏖️ 写真",
        // It turns the letters after it around, so that a name can hide what it is.
        "photo\u{202e}gpj",
        "e\u{301}",
        "=1+1",
        long.as_str(),
    ];
    let jobs: Vec<_> = names
        .iter()
        .flat_map(|name| JOBS.map(|(file, to)| (*name, file, to)))
        .collect();
    each(&jobs, |&(name, file, to)| {
        let ending = file.rsplit('.').next().unwrap();
        let folder = tempfile::tempdir().unwrap();
        let input = as_written(&folder.path().join(format!("{name}.{ending}")));
        fs::copy(fixture(file), &input).unwrap();
        let work = Workplace::new();
        let done = work.convert(&input, to);
        let done = done.unwrap_or_else(|e| panic!("{name:?} {file} to {to:?}: {e:?}"));
        // It is there under the same name, for Windows and for every program that asks normally.
        let made: Vec<_> = work.files();
        assert_eq!(made.len(), 1, "{name:?}: {made:?}");
        assert!(done.path.is_file(), "{:?}", done.path);
        let stem = made[0].file_stem().unwrap().to_string_lossy().into_owned();
        assert!(!stem.is_empty(), "{name:?}");
        if name != long {
            assert_eq!(stem, name, "{file} to {to:?}");
        }
    });
}

#[test]
fn a_name_without_an_ending_and_an_ending_without_a_name() {
    let work = Workplace::new();
    for (name, hoped) in [("photo", "photo.png"), (".jpg", ".jpg.png")] {
        let input = work.input(name, &fs::read(fixture("photo.jpg")).unwrap());
        let done = work.convert(&input, Png).unwrap();
        assert_eq!(done.path.file_name().unwrap(), hoped);
    }
}

#[test]
fn cancel_works_at_every_stage() {
    // The number says at which piece of news the person cancels.
    let jobs: Vec<_> = JOBS
        .iter()
        .flat_map(|&(name, to)| (0..6).map(move |news| (name, to, news)))
        .collect();
    let stages = Mutex::new(Vec::new());
    each(&jobs, |&(name, to, news)| {
        let folder = tempfile::tempdir().unwrap();
        let cancel = Cancel::default();
        let mut heard = 0;
        let request = Request {
            input: fixture(name),
            to,
            folder: folder.path().to_owned(),
            smallest: false,
        };
        let result = convert(&common::engines(), &request, &cancel, &mut |stage| {
            if heard == news {
                stages.lock().unwrap().push(match stage {
                    Stage::Naming(_) => "naming",
                    Stage::Converting(_) => "converting",
                    Stage::Checking => "checking",
                });
                cancel.cancel();
            }
            heard += 1;
        });
        if heard > news {
            assert!(
                matches!(result, Err(Problem::Cancelled)),
                "{name} {news}: {result:?}"
            );
            assert_eq!(
                fs::read_dir(folder.path()).unwrap().count(),
                0,
                "{name} {news}"
            );
        } else {
            assert!(result.is_ok(), "{name} {news}: {result:?}");
        }
    });
    let stages = stages.into_inner().unwrap();
    for stage in ["naming", "converting", "checking"] {
        assert!(stages.contains(&stage), "never cancelled while {stage}");
    }
}

#[test]
fn many_files_want_the_same_name() {
    let work = Workplace::new();
    // Three things are in the way already, and one of them is a folder.
    let folder = work.folder().to_owned();
    fs::create_dir(folder.join("photo.png")).unwrap();
    fs::write(folder.join("PHOTO (2).PNG"), "mine").unwrap();
    fs::write(folder.join("photo (3).png.partial"), "mine too").unwrap();
    let inputs = tempfile::tempdir().unwrap();
    let jobs: Vec<PathBuf> = ["jpg", "heic", "webp", "avif", "bmp", "tiff", "jpg", "jpg"]
        .iter()
        .enumerate()
        .map(|(i, ending)| {
            let own = inputs.path().join(i.to_string());
            fs::create_dir(&own).unwrap();
            let path = own.join(format!("photo.{ending}"));
            fs::copy(fixture(&format!("photo.{ending}")), &path).unwrap();
            path
        })
        .collect();
    let made = Mutex::new(Vec::new());
    // Not through `Workplace::convert`, because eight jobs share its scratch folder here.
    each(&jobs, |input| {
        let request = Request {
            input: input.clone(),
            to: Png,
            folder: folder.clone(),
            smallest: false,
        };
        let done = convert(
            &common::engines(),
            &request,
            &Cancel::default(),
            &mut |_| {},
        );
        made.lock().unwrap().push(done.unwrap().path);
    });
    let mut made = made.into_inner().unwrap();
    made.sort();
    made.dedup();
    assert_eq!(made.len(), jobs.len(), "{made:?}");
    assert!(folder.join("photo.png").is_dir());
    assert_eq!(fs::read(folder.join("PHOTO (2).PNG")).unwrap(), b"mine");
    let half = fs::read(folder.join("photo (3).png.partial")).unwrap();
    assert_eq!(half, b"mine too");
    assert_eq!(work.files().len(), jobs.len() + 3);
}

/// Converts, and does something nasty as soon as the engine is at work.
fn disturbed(input: &Path, to: Format, folder: &Path, nasty: impl Fn()) -> Result<Done, Problem> {
    let request = Request {
        input: input.to_owned(),
        to,
        folder: folder.to_owned(),
        smallest: false,
    };
    let mut done = false;
    convert(
        &common::engines(),
        &request,
        &Cancel::default(),
        &mut |stage| {
            if !done && !matches!(stage, Stage::Naming(_)) {
                done = true;
                nasty();
            }
        },
    )
}

#[test]
fn the_folder_disappears_during_the_work() {
    for (name, to) in JOBS {
        let place = tempfile::tempdir().unwrap();
        let folder = place.path().join("out");
        fs::create_dir(&folder).unwrap();
        let result = disturbed(&fixture(name), to, &folder, || {
            // Windows keeps it as long as an engine writes into it.
            let _ = fs::remove_dir_all(&folder);
        });
        match result {
            Ok(done) => assert!(done.path.is_file(), "{name}"),
            Err(problem) => {
                reads_well(&problem);
                assert!(matches!(problem, Problem::Save(_)), "{name}: {problem:?}");
            }
        }
    }
}

#[test]
fn the_original_is_deleted_or_replaced_during_the_work() {
    for (name, to) in JOBS {
        for replace in [false, true] {
            let work = Workplace::new();
            let input = work.input(name, &fs::read(fixture(name)).unwrap());
            let result = disturbed(&input, to, work.folder(), || {
                let _ = fs::remove_file(&input);
                if replace {
                    let _ = fs::write(&input, "something else");
                }
            });
            match result {
                Ok(done) => assert_eq!(work.files(), [done.path], "{name}"),
                Err(problem) => {
                    reads_well(&problem);
                    assert!(work.files().is_empty(), "{name}: {problem:?}");
                }
            }
        }
    }
}

#[test]
fn an_original_that_is_locked_or_read_only() {
    for (name, to) in JOBS {
        let work = Workplace::new();
        let input = work.input(name, &fs::read(fixture(name)).unwrap());
        let locked = OpenOptions::new().read(true).share_mode(0).open(&input);
        let problem = disturbed(&input, to, work.folder(), || {}).unwrap_err();
        assert!(matches!(problem, Problem::Input(_)), "{name}: {problem:?}");
        reads_well(&problem);
        assert!(work.files().is_empty(), "{name}");
        drop(locked);

        let mut rights = fs::metadata(&input).unwrap().permissions();
        rights.set_readonly(true);
        fs::set_permissions(&input, rights.clone()).unwrap();
        let done = work.convert(&input, to).unwrap();
        // The new file belongs to the person, who may change it.
        assert!(!fs::metadata(&done.path).unwrap().permissions().readonly());
        #[allow(clippy::permissions_set_readonly_false)]
        rights.set_readonly(false);
        fs::set_permissions(&input, rights).unwrap();
    }
}

#[test]
fn a_folder_that_is_a_file_or_was_never_there() {
    let work = Workplace::new();
    let file = work.input("not-a-folder", b"text");
    for folder in [file.clone(), file.join("inside"), PathBuf::from(r"Q:\gone")] {
        for (name, to) in JOBS {
            let problem = disturbed(&fixture(name), to, &folder, || {}).unwrap_err();
            assert!(
                matches!(problem, Problem::Save(_)),
                "{folder:?}: {problem:?}"
            );
            reads_well(&problem);
        }
    }
    assert_eq!(fs::read(file).unwrap(), b"text");
}

#[test]
fn a_tiny_file_that_claims_to_be_gigantic() {
    let png = |width: u32, height: u32| {
        let mut bytes = magick(&["jpg:-", "png:-"], &fixture("photo.jpg"));
        bytes[16..20].copy_from_slice(&width.to_be_bytes());
        bytes[20..24].copy_from_slice(&height.to_be_bytes());
        // The checksum has to be right, or nobody believes the size.
        let sum = crc(&bytes[12..29]);
        bytes[29..33].copy_from_slice(&sum.to_be_bytes());
        bytes
    };
    let bmp = |width: i32, height: i32| {
        let mut bytes = fs::read(fixture("photo.bmp")).unwrap();
        bytes[18..22].copy_from_slice(&width.to_le_bytes());
        bytes[22..26].copy_from_slice(&height.to_le_bytes());
        bytes
    };
    let most = i32::MAX as u32;
    let files = [
        ("wide.png", png(60_000, 60_000)),
        ("most.png", png(most, most)),
        ("flat.png", png(most, 1)),
        ("none.png", png(0, 0)),
        ("wide.bmp", bmp(60_000, 60_000)),
        ("most.bmp", bmp(i32::MAX, i32::MAX)),
        ("back.bmp", bmp(-320, i32::MIN)),
    ];
    each(&files, |(name, bytes)| {
        let work = Workplace::new();
        let input = work.input(name, bytes);
        for to in [Jpg, Avif, if name.ends_with("png") { Bmp } else { Png }] {
            let start = Instant::now();
            let problem = work.convert(&input, to).unwrap_err();
            reads_well(&problem);
            assert!(
                start.elapsed() < Duration::from_secs(20),
                "{name} to {to:?}"
            );
            assert!(work.files().is_empty(), "{name}");
        }
    });
}

fn crc(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(u32::MAX, |mut sum, byte| {
        sum ^= u32::from(*byte);
        for _ in 0..8 {
            sum = (sum >> 1) ^ (0xedb8_8320 & (sum & 1).wrapping_neg());
        }
        sum
    })
}

#[test]
fn a_file_that_points_to_other_files_reaches_none() {
    let work = Workplace::new();
    let secret = work.input("secret.mp4", &fs::read(fixture("clip.mp4")).unwrap());
    let secret = secret.to_str().unwrap().replace('\\', "/");
    let lists = [
        format!("ffconcat version 1.0\nfile '{secret}'\n"),
        format!("#EXTM3U\n#EXT-X-TARGETDURATION:2\n#EXTINF:2,\nfile:{secret}\n#EXT-X-ENDLIST\n"),
        format!(
            "<svg xmlns:xlink=\"http://www.w3.org/1999/xlink\"><image xlink:href=\"file:///{secret}\"/></svg>"
        ),
        format!("push graphic-context\nimage over 0,0 0,0 '{secret}'\npop graphic-context\n"),
    ];
    for (i, list) in lists.iter().enumerate() {
        for (ending, to) in [("mp4", Mp3), ("mkv", Mp4), ("jpg", Png), ("wav", Mp3)] {
            let input = work.input(&format!("list{i}.{ending}"), list.as_bytes());
            let problem = work.convert(&input, to).unwrap_err();
            assert!(matches!(problem, Problem::Unknown), "{problem:?}");
        }
    }
    assert!(work.files().is_empty());
}

#[test]
fn a_file_that_still_grows_is_not_cut() {
    // A download, or a camera that still copies: half of the file is there.
    let work = Workplace::new();
    let bytes = fs::read(fixture("clip.mp4")).unwrap();
    let input = work.input("download.mp4", &bytes[..bytes.len() / 2]);
    let writer = File::options().append(true).open(&input).unwrap();
    let problem = work.convert(&input, Mkv).unwrap_err();
    reads_well(&problem);
    drop(writer);
    fs::write(&input, bytes).unwrap();
    work.convert(&input, Mkv).unwrap();
}
