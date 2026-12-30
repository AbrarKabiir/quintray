//! Everything that a stranger's PDF, a lying engine or bad luck can do to the work with documents.
//! Whatever happens, there is one good result or none, the originals stay, and the answer is clear.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use common::{Workplace, each, engines, fixture, lanes};
use flate2::Compression;
use flate2::write::ZlibEncoder;
use quintray_core::convert::{Done, Problem, Stage};
use quintray_core::engines::{Engine, Engines};
use quintray_core::formats::Format;
use quintray_core::pages::{Arrange, Leaf, Parts, Split};
use quintray_core::pdf::{self, Depth};
use quintray_core::pdf_pictures::PagePictures;
use quintray_core::picture_pdf::Album;
use quintray_core::process::Cancel;
use quintray_core::queue::Task;
use quintray_core::scan::{Scan, ScanTo};
use quintray_core::shrink::{Photos, Shrink};
use tempfile::TempDir;

/// A sentence for a person, not for a programmer.
fn reads_well(problem: &Problem) {
    let text = problem.to_string();
    assert!(text.ends_with('.') && text.len() < 200, "{text:?}");
    for word in ["Error", "error", "0x", "{", "panicked", "xref"] {
        assert!(!text.contains(word), "{text:?}");
    }
}

const WORKS: [&str; 6] = ["arrange", "split", "shrink", "pictures", "read", "search"];

/// Every kind of work that takes a PDF and needs no Office.
fn task(what: &str, input: &Path, folder: &Path) -> Box<dyn Task> {
    let (input, folder) = (input.to_owned(), folder.to_owned());
    match what {
        "arrange" => Box::new(Arrange {
            inputs: vec![input],
            leaves: None,
            folder,
        }),
        "split" => Box::new(Split {
            input,
            parts: Parts::Every(1),
            folder,
        }),
        "shrink" => Box::new(Shrink {
            input,
            photos: Photos::Good,
            folder,
        }),
        "pictures" => Box::new(PagePictures {
            input,
            pages: None,
            to: Format::Jpg,
            dpi: 72,
            folder,
        }),
        "read" | "search" => Box::new(Scan {
            inputs: vec![input],
            languages: vec!["eng".into()],
            own_languages: None,
            to: if what == "read" {
                ScanTo::Text
            } else {
                ScanTo::Pdf
            },
            folder,
        }),
        other => panic!("{other}"),
    }
}

/// One whole result or none, and words that a person understands.
fn whole_or_none(work: &Workplace, result: &Result<Done, Problem>, what: &str) {
    match result {
        Ok(done) => assert_eq!(work.files(), std::slice::from_ref(&done.path), "{what}"),
        Err(problem) => {
            reads_well(problem);
            assert!(work.files().is_empty(), "{what}: {:?}", work.files());
        }
    }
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

#[test]
fn random_damage_gives_a_whole_result_or_none() {
    let mut jobs = Vec::new();
    for name in ["notes.pdf", "turned.pdf", "signed.pdf", "scan.pdf"] {
        for seed in 1..=8_u64 {
            for what in ["arrange", "split", "shrink", "pictures"] {
                jobs.push((name, seed, what));
            }
        }
    }
    each(&jobs, |&(name, seed, what)| {
        let mut dice = Dice(seed * 7_919 + name.len() as u64);
        let mut bytes = fs::read(fixture(name)).unwrap();
        for _ in 0..=dice.roll(12) {
            let at = dice.roll(bytes.len());
            match dice.roll(3) {
                0 => bytes[at] = dice.roll(256) as u8,
                1 => {
                    let end = (at + dice.roll(400)).min(bytes.len());
                    bytes.drain(at..end);
                }
                _ => {
                    let end = (at + dice.roll(60)).min(bytes.len());
                    let piece = bytes[at..end].to_vec();
                    let to = dice.roll(bytes.len());
                    bytes.splice(to..to, piece);
                }
            }
        }
        let work = Workplace::new();
        let input = work.input(name, &bytes);
        let result = work.run(task(what, &input, work.folder()).as_ref());
        whole_or_none(&work, &result, &format!("{name} {seed} {what}"));
    });
}

// ---- files that are made to do harm ----

/// A PDF from handmade objects. The first one is the catalog.
fn pdf(objects: &[Vec<u8>]) -> Vec<u8> {
    let mut file = b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n".to_vec();
    let mut places = Vec::new();
    for (i, object) in objects.iter().enumerate() {
        places.push(file.len());
        writeln!(file, "{} 0 obj", i + 1).unwrap();
        file.extend(object);
        file.extend(b"\nendobj\n");
    }
    let start = file.len();
    let size = objects.len() + 1;
    let mut end = format!("xref\n0 {size}\n0000000000 65535 f \n");
    for place in places {
        let _ = writeln!(end, "{place:010} 00000 n ");
    }
    let _ = write!(
        end,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n"
    );
    file.extend(end.as_bytes());
    file
}

fn stream(about: &str, data: &[u8]) -> Vec<u8> {
    let mut object = format!("<< {about} /Length {} >>\nstream\n", data.len()).into_bytes();
    object.extend(data);
    object.extend(b"\nendstream");
    object
}

const CATALOG: &str = "<< /Type /Catalog /Pages 2 0 R >>";
const PAGES: &str = "<< /Type /Pages /Count 1 /Kids [3 0 R] >>";
const FONT: &str = "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>";
const WORDS: &[u8] = b"BT /F 24 Tf 40 200 Td (Some words to read) Tj ET";

/// One page of this shape with this content. More objects start at number 6.
fn page(shape: &str, content: Vec<u8>, extra: &str, more: &[Vec<u8>]) -> Vec<u8> {
    let page = format!(
        "<< /Type /Page /Parent 2 0 R /MediaBox [{shape}] /Contents 4 0 R \
         /Resources << /Font << /F 5 0 R >> {extra} >> >>"
    );
    let mut objects = vec![
        CATALOG.into(),
        PAGES.into(),
        page.into(),
        content,
        FONT.into(),
    ];
    objects.extend_from_slice(more);
    pdf(&objects)
}

/// The same bytes again and again, packed as PDF does it. Stored a thousand times smaller.
fn bomb(unit: &[u8], times: usize) -> Vec<u8> {
    let mut packer = ZlibEncoder::new(Vec::new(), Compression::best());
    for _ in 0..times {
        packer.write_all(unit).unwrap();
    }
    packer.finish().unwrap()
}

fn harmful() -> Vec<(&'static str, Vec<u8>)> {
    let words = || stream("", WORDS);
    let tree = |pages: &str| {
        pdf(&[
            CATALOG.into(),
            pages.into(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Contents 4 0 R \
             /Resources << /Font << /F 5 0 R >> >> >>"
                .into(),
            words(),
            FONT.into(),
        ])
    };
    let nested = |depth: usize| {
        let mut content = vec![b'['; depth];
        content.extend(vec![b']'; depth]);
        content
    };
    let form = |inside: &str| {
        stream(
            "/Type /XObject /Subtype /Form /BBox [0 0 300 300] /Resources << /XObject << /X 6 0 R /Y 7 0 R >> >>",
            inside.as_bytes(),
        )
    };
    let picture = |about: &str| {
        let about = format!(
            "/Type /XObject /Subtype /Image /ColorSpace /DeviceRGB /BitsPerComponent 8 {about}"
        );
        stream(&about, &[200; 90])
    };
    let show = || stream("", b"300 0 0 300 0 0 cm /X Do");
    let drawn = |more: &[Vec<u8>]| page("0 0 300 300", show(), "/XObject << /X 6 0 R >>", more);
    vec![
        (
            "tree in a circle",
            tree("<< /Type /Pages /Count 2 /Kids [3 0 R 2 0 R] >>"),
        ),
        (
            "a million pages",
            tree("<< /Type /Pages /Count 1000000 /Kids [3 0 R] >>"),
        ),
        (
            "fewer than no pages",
            tree("<< /Type /Pages /Count -5 /Kids [3 0 R] >>"),
        ),
        (
            "the same page 50 times",
            tree(&format!(
                "<< /Type /Pages /Count 50 /Kids [{}] >>",
                "3 0 R ".repeat(50)
            )),
        ),
        ("no page", tree("<< /Type /Pages /Count 0 /Kids [] >>")),
        (
            "as large as a country",
            page("0 0 99999999 99999999", words(), "", &[]),
        ),
        (
            "as thin as a hair",
            page("0 0 0.01 14400", words(), "", &[]),
        ),
        ("a long ribbon", page("0 0 3 14400", words(), "", &[])),
        ("a flat ribbon", page("0 0 14400 3", words(), "", &[])),
        ("inside out", page("300 300 0 0", words(), "", &[])),
        ("without a size", page("0 0 0 0", words(), "", &[])),
        ("no numbers", page("/a /b (c) null", words(), "", &[])),
        (
            "a million brackets",
            page("0 0 300 300", stream("", &nested(1_000_000)), "", &[]),
        ),
        ("draws itself", drawn(&[form("/X Do"), form("/X Do")])),
        // Each one draws the next one ten times.
        ("ten to the power of nine", {
            let mut more: Vec<_> = (7..=14)
                .map(|next| {
                    stream(
                        &format!("/Type /XObject /Subtype /Form /BBox [0 0 300 300] /Resources << /XObject << /X {next} 0 R >> >>"),
                        "/X Do ".repeat(10).as_bytes(),
                    )
                })
                .collect();
            more.push(form("0 0 300 300 re f"));
            drawn(&more)
        }),
        (
            "a gigabyte of nothing",
            page(
                "0 0 300 300",
                stream("/Filter /FlateDecode", &bomb(&[b' '; 1_000_000], 1000)),
                "",
                &[],
            ),
        ),
        (
            "a picture larger than it is",
            drawn(&[picture("/Width 100000 /Height 100000")]),
        ),
        (
            "a picture without a size",
            drawn(&[picture("/Width -3 /Height 0")]),
        ),
        (
            "asks other files",
            drawn(&[
                b"<< /Type /XObject /Subtype /Image /Width 10 /Height 10 /ColorSpace /DeviceRGB \
              /BitsPerComponent 8 /Length 0 /F (C:/Windows/win.ini) /FFilter /DCTDecode >>\n\
              stream\n\nendstream"
                    .to_vec(),
            ]),
        ),
    ]
}

#[test]
fn a_pdf_that_is_made_to_do_harm_does_none() {
    let files = harmful();
    let mut jobs = Vec::new();
    for (name, bytes) in &files {
        for what in WORKS {
            jobs.push((*name, bytes, what));
        }
    }
    let slow = Mutex::new(Vec::new());
    // Two at a time: each may take as much memory as it is allowed to.
    lanes(2, &jobs, |&(name, bytes, what)| {
        let work = Workplace::new();
        let input = work.input(&format!("{name}.pdf"), bytes);
        let start = Instant::now();
        let result = work.run(task(what, &input, work.folder()).as_ref());
        let took = start.elapsed();
        println!(
            "{name:28} {what:9} {:6.1} s  {}",
            took.as_secs_f32(),
            match &result {
                Ok(done) => done.proof.clone(),
                Err(problem) => problem.to_string(),
            }
        );
        whole_or_none(&work, &result, &format!("{name} {what}"));
        if took > Duration::from_secs(90) {
            slow.lock()
                .unwrap()
                .push(format!("{name} {what}: {took:?}"));
        }
    });
    let slow = slow.into_inner().unwrap();
    assert!(slow.is_empty(), "{slow:#?}");
}

/// Strange, but nothing is broken. It must not be called damaged.
#[test]
fn a_page_like_a_ribbon_is_a_page() {
    for shape in ["0 0 3 14400", "0 0 14400 3"] {
        for what in ["arrange", "pictures"] {
            let work = Workplace::new();
            let bytes = page(shape, stream("", WORDS), "", &[]);
            let input = work.input("ribbon.pdf", &bytes);
            let result = work.run(task(what, &input, work.folder()).as_ref());
            assert!(result.is_ok(), "{shape} {what}: {result:?}");
        }
    }
}

#[test]
fn a_long_look_at_a_harmful_file_can_be_stopped() {
    let work = Workplace::new();
    let (_, bytes) = harmful()
        .into_iter()
        .find(|(name, _)| name.starts_with("ten to"))
        .unwrap();
    let input = work.input("slow.pdf", &bytes);
    let cancel = Cancel::default();
    let stop = cancel.clone();
    let later = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(700));
        stop.cancel();
        Instant::now()
    });
    let result = work.run_until(
        task("arrange", &input, work.folder()).as_ref(),
        &cancel,
        &mut |_| {},
    );
    if matches!(result, Err(Problem::Cancelled)) {
        assert!(later.join().unwrap().elapsed() < Duration::from_secs(2));
    }
    assert!(work.files().is_empty() || result.is_ok());
}

// ---- engines that lie ----

/// Replaces one engine by a program that passes its orders on and then spoils what was made.
fn liar(engine: Engine, lie: &str, other: &Path) -> (TempDir, Engines) {
    let folder = tempfile::tempdir().unwrap();
    let honest = engines();
    let real = match engine {
        Engine::Pdfium => env!("CARGO_BIN_EXE_quintray-pages").into(),
        _ => std::path::absolute(honest.path(engine)).unwrap(),
    };
    let fake = folder.path().join("fake.exe");
    fs::copy(env!("CARGO_BIN_EXE_fake-engine"), &fake).unwrap();
    let orders = format!("{lie}\n{}\n{}", real.display(), other.display());
    fs::write(fake.with_extension("lie"), orders).unwrap();
    let engines = match engine {
        Engine::Pdfium => honest.with_pages(fake),
        _ => honest.with_stand_in(engine, fake),
    };
    (folder, engines)
}

#[test]
fn a_writer_that_lies_is_always_caught() {
    let mut believed = Vec::new();
    for lie in ["Empty", "Cut", "Corrupt", "Other"] {
        for what in ["arrange", "split", "shrink", "search"] {
            let (_folder, engines) = liar(Engine::Qpdf, lie, &fixture("turned.pdf"));
            let work = Workplace::with(engines);
            let input = if what == "search" {
                "scan.pdf"
            } else {
                "notes.pdf"
            };
            let result = work.run(task(what, &fixture(input), work.folder()).as_ref());
            let caught = matches!(result, Err(Problem::CheckFailed(_)));
            if !caught || !work.files().is_empty() {
                believed.push(format!("{lie} {what}: {result:?}"));
            }
        }
    }
    assert!(believed.is_empty(), "{believed:#?}");
}

#[test]
fn a_painter_that_lies_is_caught_by_another_engine() {
    let mut believed = Vec::new();
    for lie in ["Empty", "Cut", "Corrupt", "Other"] {
        let (_folder, engines) = liar(Engine::Pdfium, lie, &fixture("photo.jpg"));
        let work = Workplace::with(engines);
        let result = work.run(task("pictures", &fixture("notes.pdf"), work.folder()).as_ref());
        if result.is_ok() || !work.files().is_empty() {
            believed.push(format!("{lie}: {result:?}"));
        }
    }
    assert!(believed.is_empty(), "{believed:#?}");
}

#[test]
fn the_stand_ins_do_good_work_when_they_do_not_lie() {
    for engine in [Engine::Qpdf, Engine::Pdfium] {
        let (_folder, engines) = liar(engine, "None", Path::new(""));
        let work = Workplace::with(engines);
        work.run(task("arrange", &fixture("notes.pdf"), work.folder()).as_ref())
            .unwrap();
        work.run(task("pictures", &fixture("notes.pdf"), work.folder()).as_ref())
            .unwrap();
    }
}

// ---- people and programs that disturb ----

#[test]
fn an_original_that_changes_during_the_work_gives_no_mixture() {
    for what in ["arrange", "split", "shrink", "pictures"] {
        for replace in [false, true] {
            let work = Workplace::new();
            let input = work.input("notes.pdf", &fs::read(fixture("notes.pdf")).unwrap());
            let mut done = false;
            let mut nasty = |stage: Stage| {
                if !done && matches!(stage, Stage::Naming(_)) {
                    done = true;
                    let _ = fs::remove_file(&input);
                    if replace {
                        let _ = fs::copy(fixture("turned.pdf"), &input);
                    }
                }
            };
            let task = task(what, &input, work.folder());
            // Not `work.run`, because here the original does change.
            let result = task.run(&work.engines, &Cancel::default(), &mut nasty);
            assert!(result.is_err(), "{what}: {result:?}");
            whole_or_none(&work, &result, what);
        }
    }
}

#[test]
fn cancel_leaves_nothing_at_every_stage_of_every_work() {
    let photos = || Album {
        inputs: vec![
            fixture("photo.jpg"),
            fixture("photo.heic"),
            fixture("photo.png"),
        ],
        folder: PathBuf::new(),
    };
    for what in WORKS.into_iter().chain(["album"]) {
        for stop_at in 0..40 {
            let work = Workplace::new();
            let task: Box<dyn Task> = if what == "album" {
                Box::new(Album {
                    folder: work.folder().to_owned(),
                    ..photos()
                })
            } else {
                task(what, &fixture("scan.pdf"), work.folder())
            };
            let cancel = Cancel::default();
            let mut stages = 0;
            let result = work.run_until(task.as_ref(), &cancel, &mut |_| {
                if stages == stop_at {
                    cancel.cancel();
                }
                stages += 1;
            });
            if stages <= stop_at {
                assert!(result.is_ok() || what == "shrink", "{what}: {result:?}");
                break;
            }
            // The very last moment can be too late. Then the file is whole.
            if result.is_err() {
                assert!(
                    matches!(result, Err(Problem::Cancelled)),
                    "{what} {stop_at}: {result:?}"
                );
            }
            whole_or_none(&work, &result, &format!("{what} {stop_at}"));
        }
    }
}

#[test]
fn many_works_want_the_same_name() {
    let work = Workplace::new();
    let jobs: Vec<_> = (0..12).collect();
    let made = Mutex::new(Vec::new());
    each(&jobs, |i| {
        let what = if i % 2 == 0 { "arrange" } else { "split" };
        let task = task(what, &fixture("notes.pdf"), work.folder());
        let done = task
            .run(&engines(), &Cancel::default(), &mut |_| {})
            .unwrap();
        made.lock().unwrap().push(done.path);
    });
    let mut made = made.into_inner().unwrap();
    made.sort();
    made.dedup();
    assert_eq!(made.len(), jobs.len());
    assert_eq!(work.files(), made);
}

#[test]
fn nobody_can_ask_for_pages_that_are_not_there() {
    let work = Workplace::new();
    let leaf = |file, page, turn| Leaf { file, page, turn };
    for leaves in [
        vec![],
        vec![leaf(0, 3, 0)],
        vec![leaf(1, 0, 0)],
        vec![leaf(0, usize::MAX, 0)],
        vec![leaf(0, 0, 45)],
        vec![leaf(0, 0, u16::MAX)],
    ] {
        let task = Arrange {
            inputs: vec![fixture("notes.pdf")],
            leaves: Some(leaves.clone()),
            folder: work.folder().to_owned(),
        };
        let result = work.run(&task);
        assert!(result.is_err(), "{leaves:?}: {result:?}");
        whole_or_none(&work, &result, &format!("{leaves:?}"));
    }
}

#[test]
fn what_was_made_opens_again() {
    for what in ["arrange", "shrink", "search"] {
        let work = Workplace::new();
        let done = work.run(task(what, &fixture("scan.pdf"), work.folder()).as_ref());
        let Ok(done) = done else { continue };
        let seen = pdf::look(
            &work.engines,
            &done.path,
            Depth::Whole,
            &Cancel::default(),
            &mut |_| {},
        );
        assert_eq!(seen.unwrap().pages.len(), 2, "{what}");
    }
}
