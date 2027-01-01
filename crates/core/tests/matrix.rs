//! Every pair of formats with a damaged original, and engines that say "done" when they are not.
//! The same pairs with a good original are in `images.rs` and `media.rs`.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::fs;
use std::path::Path;

use common::{Workplace, each, engines, fixture};
use quintray_core::convert::Problem;
use quintray_core::engines::{Chip, Engines};
use quintray_core::formats::Format::{self, Avi, Gif, Mkv, Mp4, Webm};
use quintray_core::formats::Kind;
use tempfile::TempDir;

/// The fixture for a format. A format without one makes the tests fail, so none can be forgotten.
fn original(from: Format) -> String {
    let name = match from.kind() {
        Kind::Picture => "photo",
        Kind::Video => "clip",
        Kind::Sound => "tone",
    };
    format!("{name}.{}", from.extension())
}

fn every_pair() -> Vec<(Format, Format)> {
    let targets = |from: Format| from.targets().into_iter().map(move |to| (from, to));
    Format::ALL.into_iter().flat_map(targets).collect()
}

#[test]
fn no_pair_makes_a_file_from_a_damaged_original() {
    let pairs = every_pair();
    assert_eq!(pairs.len(), 6 * 5 + 6 + 4 * 9 + 10 + 5 * 4);
    each(&pairs, |&(from, to)| {
        let work = Workplace::new();
        let bytes = fs::read(fixture(&original(from))).unwrap();
        let cut = work.input(&original(from), &bytes[..bytes.len() / 2]);
        let result = work.convert(&cut, to);
        let refused = matches!(result, Err(Problem::Damaged(_)));
        assert!(refused, "{from:?} to {to:?}: {result:?}");
        assert!(work.files().is_empty(), "{from:?} to {to:?}");
    });
}

/// How an engine can fail and still report success.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Lie {
    /// It writes nothing.
    Empty,
    /// It stops in the middle.
    Cut,
    /// It writes rubbish into the middle.
    Corrupt,
    /// It makes a good file of the same format from another original.
    Other,
    /// It makes a good file of another format.
    Format,
    /// It makes a good video that shows nothing but green.
    Green,
}

const LIES: [Lie; 5] = [Lie::Empty, Lie::Cut, Lie::Corrupt, Lie::Other, Lie::Format];

/// A folder with programs that are named like the engines. Each passes its orders on to the real
/// one, and spoils the new file afterwards. The orders for the check are passed on as they are.
fn liars(lie: Lie, other: &Path) -> (TempDir, Engines) {
    let folder = tempfile::tempdir().unwrap();
    let real = engines();
    for engine in quintray_core::engines::Engine::ALL {
        let real = std::path::absolute(real.path(engine)).unwrap();
        let fake = Engines::at(folder.path()).path(engine);
        fs::create_dir_all(fake.parent().unwrap()).unwrap();
        fs::copy(env!("CARGO_BIN_EXE_fake-engine"), &fake).unwrap();
        let orders = format!("{lie:?}\n{}\n{}", real.display(), other.display());
        fs::write(fake.with_extension("lie"), orders).unwrap();
    }
    let engines = Engines::at(folder.path());
    (folder, engines)
}

/// Another original for the same work. Its shape or its length is not the same.
fn other_original(from: Format, folder: &Path) -> std::path::PathBuf {
    let real = fixture(&original(from));
    let path = folder.join(format!("other.{}", from.extension()));
    if from.kind() == Kind::Picture {
        // The same size, but upside down.
        let args = ["-", "-rotate", "180", &format!("{}:-", from.extension())];
        fs::write(&path, common::magick(&args, &real)).unwrap();
    } else {
        let half = ["-i", real.to_str().unwrap(), "-t", "1", "-c", "copy"];
        common::ffmpeg(&[&half[..], &[path.to_str().unwrap()]].concat());
    }
    path
}

#[test]
fn an_engine_that_lies_is_always_caught() {
    // One way to each target, by copying and by encoding.
    let mut ways = Vec::new();
    for to in Format::ALL {
        let mut from = |wanted: Format| {
            if wanted.targets().contains(&to) {
                ways.push((wanted, to));
            }
        };
        from(if to == Format::Png {
            Format::Tiff
        } else {
            Format::Png
        });
        from(if to == Mp4 { Mkv } else { Mp4 });
        from(Avi);
        from(if to == Format::Flac {
            Format::Wav
        } else {
            Format::Flac
        });
    }
    let jobs: Vec<_> = LIES
        .iter()
        .flat_map(|&lie| ways.iter().map(move |&way| (lie, way)))
        // Only a video that is encoded can turn green. The AVI always is.
        .chain([(Lie::Green, (Avi, Mp4)), (Lie::Green, (Avi, Webm))])
        .chain([(Lie::Green, (Avi, Gif))])
        .collect();
    let believed = std::sync::Mutex::new(Vec::new());
    each(&jobs, |&(lie, (from, to))| {
        let spare = tempfile::tempdir().unwrap();
        let other = match lie {
            Lie::Other => other_original(from, spare.path()),
            _ => Default::default(),
        };
        let (_folder, engines) = liars(lie, &other);
        let work = Workplace::with(engines);
        let result = work.convert(&fixture(&original(from)), to);
        let caught = matches!(result, Err(Problem::CheckFailed(_) | Problem::Damaged(_)));
        if !caught || !work.files().is_empty() {
            let what = format!("{lie:?}, {from:?} to {to:?}: {result:?}");
            believed.lock().unwrap().push(what);
        }
    });
    let believed = believed.into_inner().unwrap();
    assert!(believed.is_empty(), "{believed:#?}");
}

#[test]
fn the_stand_in_makes_good_files_when_it_does_not_lie() {
    let (_folder, engines) = liars(Lie::Empty, Path::new(""));
    for entry in [
        "ffmpeg/ffmpeg.lie",
        "ffmpeg/ffprobe.lie",
        "imagemagick/magick.lie",
    ] {
        let path = engines.folder().join(entry);
        let orders = fs::read_to_string(&path).unwrap();
        fs::write(path, orders.replace("Empty", "None")).unwrap();
    }
    let work = Workplace::with(engines);
    for (from, to) in [(Format::Png, Format::Jpg), (Avi, Mp4), (Mp4, Gif)] {
        work.convert(&fixture(&original(from)), to).unwrap();
    }
}

#[test]
fn a_chip_that_hangs_is_replaced_and_not_asked_again() {
    let (_folder, engines) = liars(Lie::Empty, Path::new(""));
    let path = engines.folder().join("ffmpeg/ffmpeg.lie");
    let orders = fs::read_to_string(&path).unwrap();
    fs::write(path, orders.replace("Empty", "HangWithChip")).unwrap();
    let asked = engines.folder().join("ffmpeg/ffmpeg.asked");
    let engines = engines.with_chip(Chip::Intel);
    let work = Workplace::with(engines);
    let clip = fixture("clip.avi");
    let start = std::time::Instant::now();
    work.convert(&clip, Mp4).unwrap();
    let first = start.elapsed();
    assert!(first.as_secs() >= 15, "{first:?}");
    work.convert(&clip, Mp4).unwrap();
    assert_eq!(fs::read_to_string(asked).unwrap(), "once\n");
    assert_eq!(work.engines.chip(), None);
}

/// An engine works in its own folder. Nothing may be left there.
#[test]
fn nothing_is_left_beside_the_engines() {
    let list = |folder: &str| {
        let entries = fs::read_dir(engines().folder().join(folder)).unwrap();
        let mut names: Vec<_> = entries.map(|e| e.unwrap().file_name()).collect();
        names.sort();
        names
    };
    let strange = |name: &std::ffi::OsString| {
        let name = name.to_string_lossy();
        name.ends_with(".partial") || name.ends_with(".log") || name.starts_with("magick-")
    };
    for folder in ["ffmpeg", "imagemagick"] {
        let names = list(folder);
        assert!(!names.iter().any(strange), "{names:?}");
    }
}
