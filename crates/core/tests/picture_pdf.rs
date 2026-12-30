//! One PDF from pictures.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::{Workplace, close, engines, fixture, magick};
use quintray_core::convert::{Done, Problem};
use quintray_core::engines::Engine;
use quintray_core::picture_pdf::Album;

fn bind(work: &Workplace, inputs: &[PathBuf]) -> Result<Done, Problem> {
    work.run(&Album {
        inputs: inputs.to_vec(),
        folder: work.folder().to_owned(),
    })
}

/// The pages as pictures of 100 pixels for each inch.
fn drawn(pdf: &Path) -> Vec<image::RgbImage> {
    let folder = tempfile::tempdir().unwrap();
    let said = Command::new(env!("CARGO_BIN_EXE_quintray-pages"))
        .env("QUINTRAY_PDFIUM", engines().path(Engine::Pdfium))
        .args(["draw", "png", "0", "0", "100", ""])
        .args([folder.path(), pdf])
        .output()
        .unwrap();
    assert!(
        said.status.success(),
        "{}",
        String::from_utf8_lossy(&said.stderr)
    );
    let mut files: Vec<_> = fs::read_dir(folder.path())
        .unwrap()
        .map(|f| f.unwrap().path())
        .collect();
    files.sort();
    files
        .iter()
        .map(|file| image::open(file).unwrap().into_rgb8())
        .collect()
}

/// The colours just inside the four corners of the picture on a page. It lies in the middle.
fn corners(page: &image::RgbImage, (width, height): (f32, f32)) -> [[u8; 3]; 4] {
    let (w, h) = (page.width() as f32, page.height() as f32);
    let (width, height) = (width * 100.0 / 72.0, height * 100.0 / 72.0);
    let at = |x: f32, y: f32| {
        let left = (w - width) / 2.0 + width * x;
        let top = (h - height) / 2.0 + height * y;
        page.get_pixel(left as u32, top as u32).0
    };
    [
        at(0.06, 0.08),
        at(0.94, 0.08),
        at(0.06, 0.92),
        at(0.94, 0.92),
    ]
}

/// What the corners of every photo are when its colours are followed. The BMP has no profile and
/// holds these colours already.
const CORNERS: [[u8; 3]; 4] = [[252, 0, 22], [0, 194, 51], [0, 81, 230], [255, 210, 0]];

#[test]
fn every_kind_of_picture_becomes_a_page_in_its_order() {
    let work = Workplace::new();
    let names = [
        "photo.jpg",
        "photo.heic",
        "photo.png",
        "photo.webp",
        "photo.avif",
        "photo.tiff",
        "photo.bmp",
    ];
    let done = bind(&work, &names.map(fixture)).unwrap();
    assert_eq!(done.path, work.folder().join("photo and 6 more.pdf"));
    assert_eq!(done.proof, "7 pages compared with the pictures.");
    assert_eq!(
        done.notes,
        ["The date, camera and place of the photos are not in the PDF."]
    );
    let pages = drawn(&done.path);
    assert_eq!(pages.len(), 7);
    for (name, page) in names.iter().zip(&pages) {
        assert!(page.width() > page.height(), "{name} lies on a wide page");
        for (seen, hoped) in corners(page, (320.0, 240.0)).into_iter().zip(CORNERS) {
            assert!(close(seen, hoped, 26), "{name}: {seen:?} and not {hoped:?}");
        }
        assert_eq!(
            page.get_pixel(5, 5).0,
            [255; 3],
            "{name}: white paper around it"
        );
    }
    // The see-through hole is white paper now.
    let hole = pages[2]
        .get_pixel(pages[2].width() / 2, pages[2].height() / 2)
        .0;
    assert!(close(hole, [255; 3], 2), "{hole:?}");
}

#[test]
fn a_jpg_goes_in_untouched_but_says_nothing_about_the_place() {
    let work = Workplace::new();
    let photo = fixture("photo.jpg");
    let done = bind(&work, std::slice::from_ref(&photo)).unwrap();
    assert_eq!(done.path, work.folder().join("photo.pdf"));
    let (pdf, jpg) = (fs::read(&done.path).unwrap(), fs::read(&photo).unwrap());
    let holds = |needle: &[u8]| pdf.windows(needle.len()).any(|part| part == needle);
    // From the first table to the end it is the same.
    let start = jpg
        .windows(2)
        .position(|part| part == [0xff, 0xdb])
        .unwrap();
    assert!(holds(&jpg[start..]), "the photo was changed");
    for secret in [&b"Exif"[..], b"Quintray Test Camera", b"2026:07:14"] {
        assert!(!holds(secret), "{}", String::from_utf8_lossy(secret));
    }
    let checked = Command::new(engines().path(Engine::Qpdf))
        .arg("--check")
        .arg(&done.path)
        .output();
    let checked = checked.unwrap();
    assert!(
        checked.status.success(),
        "{}",
        String::from_utf8_lossy(&checked.stdout)
    );
}

#[test]
fn a_photo_is_upright_whichever_way_the_phone_was_held() {
    let work = Workplace::new();
    let inputs: Vec<_> = (1..=8)
        .map(|way| {
            // The note says one of eight ways. The stored picture stays the same.
            let mut jpg = fs::read(fixture("photo.jpg")).unwrap();
            let at = jpg
                .windows(8)
                .position(|p| p == [1, 0x12, 0, 3, 0, 0, 0, 1])
                .unwrap()
                + 8;
            assert_eq!(jpg[at..at + 2], [0, 6]);
            jpg[at + 1] = way;
            work.input(&format!("way {way}.jpg"), &jpg)
        })
        .collect();
    let done = bind(&work, &inputs).unwrap();
    let pages = drawn(&done.path);
    let profile = engines().path(Engine::ImageMagick);
    let profile = format!("icc:{}", profile.with_file_name("srgb.icc").display());
    for (input, page) in inputs.iter().zip(&pages) {
        let small = magick(
            &["jpg:-", "-auto-orient", "-profile", &profile, "png:-"],
            input,
        );
        let hoped = image::load_from_memory(&small).unwrap().into_rgb8();
        let (w, h) = hoped.dimensions();
        let hoped = [(0.06, 0.08), (0.94, 0.08), (0.06, 0.92), (0.94, 0.92)].map(|(x, y)| {
            hoped
                .get_pixel((w as f32 * x) as u32, (h as f32 * y) as u32)
                .0
        });
        for (seen, hoped) in corners(page, (w as f32, h as f32)).into_iter().zip(hoped) {
            assert!(
                close(seen, hoped, 26),
                "{input:?}: {seen:?} and not {hoped:?}"
            );
        }
    }
}

#[test]
fn a_large_photo_fills_the_page_and_ink_colours_work() {
    let work = Workplace::new();
    let make = |name: &str, args: &[&str]| {
        let bytes = magick(&[&["bmp3:-"], args].concat(), &fixture("photo.bmp"));
        work.input(name, &bytes)
    };
    let tall = make("tall.jpg", &["-resize", "1500x3000!", "jpg:-"]);
    let ink = make("ink.jpg", &["-colorspace", "CMYK", "jpg:-"]);
    let grey = make("grey.jpg", &["-colorspace", "Gray", "jpg:-"]);
    let done = bind(&work, &[tall, ink, grey]).unwrap();
    let pages = drawn(&done.path);
    assert!(pages[0].height() > pages[0].width());
    // 421 of 595 points wide, from the upper to the lower edge.
    let red = pages[0].get_pixel(pages[0].width() * 16 / 100 + 8, 10).0;
    assert!(close(red, CORNERS[0], 26), "{red:?}");
    for (seen, hoped) in corners(&pages[1], (320.0, 240.0)).into_iter().zip(CORNERS) {
        assert!(close(seen, hoped, 60), "{seen:?} and not {hoped:?}");
    }
    let [red, ..] = corners(&pages[2], (320.0, 240.0));
    assert!(red[0].abs_diff(red[1]) < 3 && red[1].abs_diff(red[2]) < 3);
}

#[test]
fn a_bad_picture_is_named_and_nothing_is_saved() {
    let work = Workplace::new();
    let good = fixture("photo.jpg");
    let whole = fs::read(&good).unwrap();
    let cut = work.input("cut.jpg", &whole[..whole.len() / 2]);
    for (bad, hoped) in [
        (cut, "cut.jpg: This file is damaged or cut off."),
        (
            work.input("empty.png", b""),
            "empty.png: This file is empty.",
        ),
        (
            fixture("notes.pdf"),
            "notes.pdf: Quintray does not know this kind of file.",
        ),
        (
            fixture("clip.mp4"),
            "clip.mp4: Quintray does not know this kind of file.",
        ),
    ] {
        let problem = bind(&work, &[good.clone(), bad]).unwrap_err();
        assert_eq!(problem.to_string(), hoped);
    }
    assert!(bind(&work, &[]).is_err());
    assert_eq!(work.files(), Vec::<PathBuf>::new());
}
