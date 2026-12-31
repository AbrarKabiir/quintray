//! Everything that a damaged file, a lying engine, an odd name or bad luck can do to the work that
//! gets files ready to be sent. There is one good file under the limit or none, and nothing of the
//! person is touched.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::BTreeSet;
use std::fs::{self, File, OpenOptions};
use std::io::Read as _;
use std::os::windows::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

use common::{Workplace, each, engines, fixture, made};
use quintray_core::convert::{Done, Problem, Stage};
use quintray_core::engines::{Engine, Engines};
use quintray_core::fit::Fit;
use quintray_core::limits::Limit;
use quintray_core::pack::Pack;
use quintray_core::pack_list::{Reason, list};
use quintray_core::process::Cancel;
use quintray_core::queue::Task;
use tempfile::TempDir;
use zip::ZipArchive;

/// A sentence for a person, not for a programmer.
fn reads_well(problem: &Problem) {
    let text = problem.to_string();
    assert!(text.ends_with('.') && text.len() < 400, "{text:?}");
    for word in ["Error", "error", "0x", "{", "panicked", "os "] {
        assert!(!text.contains(word), "{text:?}");
    }
}

fn whole_or_none(work: &Workplace, result: &Result<Done, Problem>, what: &str) {
    match result {
        Ok(done) => assert_eq!(work.files(), std::slice::from_ref(&done.path), "{what}"),
        Err(problem) => {
            reads_well(problem);
            assert!(work.files().is_empty(), "{what}: {:?}", work.files());
        }
    }
}

fn size(path: &Path) -> u64 {
    fs::metadata(path).unwrap().len()
}

/// Makes the file fit under so many bytes, or takes the place out of it.
fn wish(work: &Workplace, input: &Path, most: Option<u64>) -> Fit {
    Fit {
        input: input.to_owned(),
        limit: most.map(|bytes| Limit {
            name: "Test".into(),
            bytes: Some(bytes),
            width: None,
        }),
        clean: most.is_none(),
        or_smallest: false,
        folder: work.folder().to_owned(),
    }
}

/// One file of each kind that can be made to fit, with a limit that it has to work for.
const FILES: [(&str, u64); 7] = [
    ("photo.jpg", 60),
    ("photo.heic", 60),
    ("photo.png", 60),
    ("photo.webp", 80),
    ("clip.mp4", 60),
    ("phone.mov", 60),
    ("scan.pdf", 60),
];

/// The ones with a place, a time or a camera in them.
const WITH_NOTES: [&str; 3] = ["photo.jpg", "photo.heic", "beach.mov"];

/// The fixture with this name. The film with a place in it is made, because none has one.
fn original(name: &str) -> Vec<u8> {
    if name != "beach.mov" {
        return fs::read(fixture(name)).unwrap();
    }
    static FILM: OnceLock<Vec<u8>> = OnceLock::new();
    let make = || {
        let folder = tempfile::tempdir().unwrap();
        let film = folder.path().join(name);
        made::film_with_a_place(&film);
        fs::read(film).unwrap()
    };
    FILM.get_or_init(make).clone()
}

/// Each file with what is wished for it: a limit in percent of its size, or no notes.
fn wishes() -> Vec<(&'static str, Option<u64>)> {
    let fits = FILES.map(|(name, percent)| (name, Some(percent)));
    let cleans = WITH_NOTES.map(|name| (name, None));
    fits.into_iter().chain(cleans).collect()
}

fn share(bytes: &[u8], percent: Option<u64>) -> Option<u64> {
    percent.map(|percent| (bytes.len() as u64 * percent / 100).max(1))
}

fn has_a_place(path: &Path) -> bool {
    let bytes = fs::read(path).unwrap();
    [&b"ISO6709"[..], b"Test Camera", b"+00.0000"]
        .iter()
        .any(|what| bytes.windows(what.len()).any(|part| part == *what))
}

// ---- damaged files ----

struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % sides as u64) as usize
    }
}

fn damaged(name: &str, seed: u64) -> Vec<u8> {
    let mut dice = Dice(seed * 7_919 + name.len() as u64);
    let mut bytes = original(name);
    // Every second file has only one wrong letter, which an engine may well forgive.
    if seed.is_multiple_of(2) {
        let at = dice.roll(bytes.len());
        bytes[at] ^= 1 << dice.roll(8);
        return bytes;
    }
    for _ in 0..=dice.roll(12) {
        let at = dice.roll(bytes.len());
        match dice.roll(3) {
            0 => bytes[at] = dice.roll(256) as u8,
            1 => {
                let end = (at + dice.roll(400)).min(bytes.len());
                bytes.drain(at..end);
            }
            _ => bytes.truncate(at.max(16)),
        }
    }
    bytes
}

#[test]
fn random_damage_gives_a_file_under_the_limit_or_none() {
    let mut jobs = Vec::new();
    for (name, percent) in wishes() {
        jobs.extend((1..=10_u64).map(|seed| (name, percent, seed)));
    }
    let made = AtomicUsize::new(0);
    each(&jobs, |&(name, percent, seed)| {
        let work = Workplace::new();
        let bytes = damaged(name, seed);
        let most = share(&bytes, percent);
        let input = work.input(name, &bytes);
        let result = work.run(&wish(&work, &input, most));
        let what = format!("{name} {seed} {most:?}");
        whole_or_none(&work, &result, &what);
        if let Ok(done) = &result {
            made.fetch_add(1, Ordering::Relaxed);
            assert!(most.is_none_or(|most| size(&done.path) <= most), "{what}");
            assert!(most.is_some() || !has_a_place(&done.path), "{what}");
        }
    });
    // If all of them were refused, this test would show nothing.
    let made = made.into_inner();
    assert!(made > 20, "only {made}");
}

// ---- engines that lie ----

/// Replaces one engine by a program that passes its orders on and then spoils what was made.
fn liar(engine: Engine, lie: &str, other: &Path) -> (TempDir, Engines) {
    let folder = tempfile::tempdir().unwrap();
    let honest = engines();
    let real = std::path::absolute(honest.path(engine)).unwrap();
    let fake = folder.path().join("fake.exe");
    fs::copy(env!("CARGO_BIN_EXE_fake-engine"), &fake).unwrap();
    let orders = format!("{lie}\n{}\n{}", real.display(), other.display());
    fs::write(fake.with_extension("lie"), orders).unwrap();
    (folder, honest.with_stand_in(engine, fake))
}

#[test]
fn an_engine_that_lies_about_a_small_file_is_caught() {
    let mut jobs = Vec::new();
    for lie in ["Empty", "Cut", "Corrupt", "Other"] {
        for percent in [Some(60), None] {
            jobs.push((Engine::ImageMagick, lie, "photo.heic", "photo.png", percent));
            jobs.push((Engine::Ffmpeg, lie, "beach.mov", "clip.mp4", percent));
        }
        // Quintray takes the place out of a JPG by itself, and there no engine can spoil it.
        jobs.push((Engine::ImageMagick, lie, "photo.jpg", "photo.png", Some(60)));
        jobs.push((Engine::Ffmpeg, lie, "clip.mp4", "phone.mov", Some(60)));
        jobs.push((Engine::Qpdf, lie, "scan.pdf", "turned.pdf", Some(60)));
    }
    each(&jobs, |&(engine, lie, name, other, percent)| {
        let (_folder, engines) = liar(engine, lie, &fixture(other));
        let work = Workplace::with(engines);
        let bytes = original(name);
        let input = work.input(name, &bytes);
        let result = work.run(&wish(&work, &input, share(&bytes, percent)));
        let what = format!("{lie} {name} {percent:?}: {result:?}");
        assert!(result.is_err(), "{what}");
        let nothing_to_do = matches!(result, Err(Problem::NothingToRemove | Problem::FitsAlready));
        assert!(!nothing_to_do, "{what}");
        whole_or_none(&work, &result, &what);
    });
}

#[test]
fn the_stand_ins_do_good_work_when_they_do_not_lie() {
    for (engine, name) in [
        (Engine::ImageMagick, "photo.jpg"),
        (Engine::Ffmpeg, "clip.mp4"),
        (Engine::Qpdf, "scan.pdf"),
    ] {
        let (_folder, engines) = liar(engine, "None", Path::new(""));
        let work = Workplace::with(engines);
        let most = size(&fixture(name)) * 60 / 100;
        let done = work.run(&wish(&work, &fixture(name), Some(most))).unwrap();
        assert!(size(&done.path) <= most, "{name}");
    }
}

// ---- people and programs that disturb ----

#[test]
fn cancel_leaves_nothing_at_every_stage_of_fit_and_clean() {
    each(&wishes(), |&(name, percent)| {
        let bytes = original(name);
        for stop_at in 0..30 {
            let work = Workplace::new();
            let cancel = Cancel::default();
            let mut stages = 0;
            let input = work.input(name, &bytes);
            let task = wish(&work, &input, share(&bytes, percent));
            let result = work.run_until(&task, &cancel, &mut |_| {
                if stages == stop_at {
                    cancel.cancel();
                }
                stages += 1;
            });
            let what = format!("{name} {percent:?} at {stop_at}: {result:?}");
            if stages <= stop_at {
                assert!(result.is_ok(), "{what}");
                break;
            }
            // The very last moment can be too late. Then the file is whole.
            if result.is_err() {
                assert!(matches!(result, Err(Problem::Cancelled)), "{what}");
            }
            whole_or_none(&work, &result, &what);
        }
    });
}

#[test]
fn an_original_that_changes_or_goes_during_the_work_gives_no_mixture() {
    let mut jobs = Vec::new();
    for replace in [false, true] {
        for (name, other, percent) in [
            ("photo.jpg", "photo.png", Some(60)),
            ("photo.jpg", "photo.png", None),
            ("clip.mp4", "phone.mov", Some(60)),
            ("beach.mov", "clip.mp4", None),
            ("scan.pdf", "turned.pdf", Some(60)),
        ] {
            jobs.push((name, other, replace, percent));
        }
    }
    each(&jobs, |&(name, other, replace, percent)| {
        let work = Workplace::new();
        let bytes = original(name);
        let input = work.input(name, &bytes);
        let most = share(&bytes, percent);
        let mut done = false;
        let task = wish(&work, &input, most);
        // Not `work.run`, because here the original does change.
        let result = task.run(&work.engines, &Cancel::default(), &mut |stage| {
            if !done && matches!(stage, Stage::Naming(_)) {
                done = true;
                let _ = fs::remove_file(&input);
                if replace {
                    let _ = fs::copy(fixture(other), &input);
                }
            }
        });
        let what = format!("{name} {replace} {most:?}: {result:?}");
        whole_or_none(&work, &result, &what);
        if let (Ok(done), Some(most)) = (&result, most) {
            assert!(size(&done.path) <= most, "{what}");
        }
    });
}

#[test]
fn a_locked_file_is_named() {
    let work = Workplace::new();
    let input = work.input("photo.jpg", &fs::read(fixture("photo.jpg")).unwrap());
    let locked = OpenOptions::new().read(true).share_mode(0).open(&input);
    for most in [Some(10_000), None] {
        let task = wish(&work, &input, most);
        let problem = task
            .run(&work.engines, &Cancel::default(), &mut |_| {})
            .unwrap_err();
        assert!(matches!(problem, Problem::Input(_)), "{problem:?}");
    }
    drop(locked);

    let place = tempfile::tempdir().unwrap();
    let root = made::project(place.path());
    let report = root.join("src").join("Main.java");
    let _locked = OpenOptions::new().read(true).share_mode(0).open(&report);
    let problem = pack(&work, &root).unwrap_err();
    // In a folder with many files, "the file" says nothing.
    assert!(problem.to_string().contains("Main.java"), "{problem}");
    reads_well(&problem);
    assert!(work.files().is_empty());
}

// ---- odd folders ----

fn order(work: &Workplace, root: &Path) -> Pack {
    Pack {
        root: root.to_owned(),
        name: "work".to_owned(),
        put_back: BTreeSet::new(),
        most: None,
        folder: work.folder().to_owned(),
    }
}

fn pack(work: &Workplace, root: &Path) -> Result<Done, Problem> {
    work.run(&order(work, root))
}

/// Windows takes a path like this as it is written, and does not tidy it up.
fn as_written(path: &Path) -> PathBuf {
    let mut whole = std::ffi::OsString::from(r"\\?\");
    whole.push(path);
    whole.into()
}

fn names_in(zip: &Path) -> Vec<String> {
    let zip = ZipArchive::new(File::open(zip).unwrap()).unwrap();
    let mut names: Vec<_> = zip.file_names().map(|n| n.unwrap().into_owned()).collect();
    names.sort();
    names
}

#[test]
fn odd_names_are_packed_as_they_are() {
    let long = "ক".repeat(240);
    let work = Workplace::new();
    let place = tempfile::tempdir().unwrap();
    let mut names = vec![
        "-r".to_owned(),
        "@list".to_owned(),
        "%03d %PATH% !x!".to_owned(),
        "$(calc) `calc` & calc;".to_owned(),
        " leading space.txt".to_owned(),
        "ছবি 🏖️ 写真.txt".to_owned(),
        "photo\u{202e}gpj.exe".to_owned(),
        "e\u{301}.txt".to_owned(),
        "\u{e9}.txt".to_owned(),
        "...hidden".to_owned(),
        "a..b".to_owned(),
        long,
    ];
    for name in &names {
        fs::write(place.path().join(name), name).unwrap();
    }
    let done = pack(&work, place.path()).unwrap();
    names.sort();
    assert_eq!(names_in(&done.path), names);
}

#[test]
fn a_very_deep_folder_is_packed() {
    let work = Workplace::new();
    let place = tempfile::tempdir().unwrap();
    let mut deep = PathBuf::new();
    for _ in 0..20 {
        deep.push("a folder with a long name inside another");
    }
    fs::create_dir_all(as_written(&place.path().join(&deep))).unwrap();
    let file = as_written(&place.path().join(&deep).join("work.txt"));
    fs::write(&file, "deep").unwrap();
    let done = pack(&work, place.path()).unwrap();
    let names = names_in(&done.path);
    assert_eq!(names.len(), 1);
    assert!(names[0].ends_with("/work.txt") && names[0].len() > 800);
}

#[test]
fn a_name_that_windows_would_change_stays_at_home_and_nothing_is_mixed_up() {
    for (name, neighbour) in [("notes.", "notes"), ("notes ", "notes")] {
        for is_folder in [false, true] {
            let work = Workplace::new();
            let place = tempfile::tempdir().unwrap();
            let odd = as_written(&place.path().join(name));
            let near = place.path().join(neighbour);
            if is_folder {
                fs::create_dir(&near).unwrap();
                fs::create_dir(&odd).unwrap();
                fs::write(near.join("a.txt"), "the neighbour").unwrap();
                fs::write(odd.join("b.txt"), "the odd one").unwrap();
            } else {
                fs::write(near, "the neighbour").unwrap();
                fs::write(&odd, "the odd one").unwrap();
            }
            // Not even when somebody asks for it.
            let put_back = BTreeSet::from([PathBuf::from(name)]);
            let list = list(place.path(), &put_back, &Cancel::default()).unwrap();
            let stays = list.entries.iter().find(|e| e.path == Path::new(name));
            assert_eq!(
                stays.unwrap().left_out,
                Some(Reason::OddName),
                "{name:?} {is_folder}"
            );
            let done = pack(&work, place.path()).unwrap();
            let hoped = if is_folder {
                format!("{neighbour}/a.txt")
            } else {
                neighbour.to_owned()
            };
            assert_eq!(names_in(&done.path), [hoped], "{name:?}");
            assert_eq!(done.notes, ["1 thing was left out."]);
        }
    }
}

/// Older versions of Windows mean a device by these names. This one may take them as they are.
#[test]
fn the_name_of_a_device_is_packed_right_or_stays_at_home() {
    for name in ["CON", "nul", "aux.c", "COM1"] {
        let work = Workplace::new();
        let place = tempfile::tempdir().unwrap();
        fs::write(place.path().join("main.c"), "int main;").unwrap();
        fs::write(as_written(&place.path().join(name)), "the odd one").unwrap();
        let done = pack(&work, place.path()).unwrap();
        let mut zip = ZipArchive::new(File::open(&done.path).unwrap()).unwrap();
        if zip.len() == 1 {
            assert_eq!(done.notes, ["1 thing was left out."], "{name}");
        } else {
            let mut text = String::new();
            let mut odd = zip.by_name(name).unwrap();
            odd.read_to_string(&mut text).unwrap();
            assert_eq!(text, "the odd one", "{name}");
        }
    }
}

#[test]
fn an_odd_name_in_what_stays_at_home_disturbs_nobody() {
    let work = Workplace::new();
    let place = tempfile::tempdir().unwrap();
    fs::write(place.path().join("main.c"), "int main;").unwrap();
    fs::create_dir(place.path().join("node_modules")).unwrap();
    let odd = place.path().join("node_modules").join("aux ");
    fs::write(as_written(&odd), "odd").unwrap();
    let done = pack(&work, place.path()).unwrap();
    assert_eq!(names_in(&done.path), ["main.c"]);
}

#[test]
fn the_name_of_a_zip_cannot_lead_out_of_its_folder() {
    let place = tempfile::tempdir().unwrap();
    let root = made::project(place.path());
    for name in [
        r"..\evil",
        "../evil",
        r"C:\evil",
        "a:b",
        r"\\pc\share\x",
        "",
    ] {
        let outer = tempfile::tempdir().unwrap();
        let folder = outer.path().join("inner");
        fs::create_dir(&folder).unwrap();
        let work = Workplace::new();
        let wish = Pack {
            name: name.to_owned(),
            folder: folder.clone(),
            ..order(&work, &root)
        };
        let result = work.run(&wish);
        if let Ok(done) = &result {
            assert_eq!(done.path.parent(), Some(folder.as_path()), "{name:?}");
            assert!(done.path.is_file(), "{name:?}");
        }
        let outside = fs::read_dir(outer.path()).unwrap().count();
        assert_eq!(outside, 1, "{name:?} wrote outside: {result:?}");
    }
}

#[test]
fn only_what_is_inside_can_be_put_back() {
    let work = Workplace::new();
    let place = tempfile::tempdir().unwrap();
    let root = made::project(place.path());
    fs::write(place.path().join("diary.txt"), "private").unwrap();
    let plain = pack(&work, &root).unwrap();
    let wish = Pack {
        put_back: [r"..\diary.txt", r"C:\Windows\win.ini", "nowhere.txt", ""]
            .iter()
            .map(PathBuf::from)
            .chain([place.path().join("diary.txt")])
            .collect(),
        ..order(&work, &root)
    };
    let done = work.run(&wish).unwrap();
    assert_eq!(names_in(&done.path), names_in(&plain.path));
}

#[test]
fn a_file_that_goes_away_while_it_is_packed_is_named() {
    let work = Workplace::new();
    let place = tempfile::tempdir().unwrap();
    let root = made::project(place.path());
    let report = root.join("report.pdf");
    let result = order(&work, &root).run(&work.engines, &Cancel::default(), &mut |stage| {
        if matches!(stage, Stage::Naming(_)) {
            let _ = fs::remove_file(&report);
        }
    });
    let problem = result.unwrap_err();
    assert!(problem.to_string().contains("report.pdf"), "{problem}");
    reads_well(&problem);
    assert!(work.files().is_empty());
}

#[test]
fn a_zip_that_is_changed_before_the_check_is_not_believed() {
    for spoil in ["cut", "other"] {
        let work = Workplace::new();
        let place = tempfile::tempdir().unwrap();
        let root = made::project(place.path());
        let mut partial = PathBuf::new();
        let result =
            work.run_until(
                &order(&work, &root),
                &Cancel::default(),
                &mut |stage| match stage {
                    Stage::Naming(path) => partial = path,
                    Stage::Checking => {
                        let bytes = fs::read(&partial).unwrap();
                        let new = match spoil {
                            "cut" => bytes[..bytes.len() / 2].to_vec(),
                            _ => fs::read(fixture("letter.docx")).unwrap(),
                        };
                        fs::write(&partial, new).unwrap();
                    }
                    Stage::Converting(_) => {}
                },
            );
        assert!(
            matches!(result, Err(Problem::CheckFailed(_))),
            "{spoil}: {result:?}"
        );
        assert!(work.files().is_empty(), "{spoil}");
    }
}
