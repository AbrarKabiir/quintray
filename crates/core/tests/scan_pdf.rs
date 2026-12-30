//! Scans that can be searched.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use common::{Workplace, each, engines, fixture, magick, qpdf};
use pdfium_render::prelude::*;
use quintray_core::convert::{Done, Problem};
use quintray_core::engines::Engine;
use quintray_core::pdf::{self, Depth, Pdf};
use quintray_core::process::Cancel;
use quintray_core::scan::{Scan, ScanTo};

fn searchable(work: &Workplace, inputs: &[PathBuf]) -> Result<Done, Problem> {
    work.run(&Scan {
        inputs: inputs.to_vec(),
        languages: vec!["eng".into(), "ben".into()],
        own_languages: None,
        to: ScanTo::Pdf,
        folder: work.folder().to_owned(),
    })
}

fn look(path: &Path) -> Pdf {
    let cancel = Cancel::default();
    pdf::look(&engines(), path, Depth::Whole, &cancel, &mut |_| {}).unwrap()
}

/// How much ink lies under each longer word, and how much just above it, from 0 to 1. PDFium says
/// where the words are, and the drawn page has the ink.
fn ink(pdf: &Path) -> Vec<(String, f32, f32)> {
    const SCALE: f32 = 2.0;
    // It can be loaded only once.
    static PDFIUM: OnceLock<Pdfium> = OnceLock::new();
    let pdfium = PDFIUM.get_or_init(|| {
        let library = engines().path(Engine::Pdfium);
        Pdfium::new(Pdfium::bind_to_library(library).unwrap())
    });
    let document = pdfium.load_pdf_from_file(pdf, None).unwrap();
    let page = document.pages().get(0).unwrap();
    let config = PdfRenderConfig::new().scale_page_by_factor(SCALE);
    let drawn = page
        .render_with_config(&config)
        .unwrap()
        .as_image()
        .unwrap()
        .into_luma8();
    let height = page.height().value;
    let turned = page.rotation().unwrap() == PdfPageRenderRotation::Degrees90;
    // Left, top, right and bottom of the letters since the last space.
    let mut words = vec![(String::new(), [f32::MAX, f32::MAX, 0.0, 0.0_f32])];
    for letter in page.text().unwrap().chars().iter() {
        let Some(c) = letter.unicode_char().filter(|c| c.is_alphanumeric()) else {
            words.push((String::new(), [f32::MAX, f32::MAX, 0.0, 0.0]));
            continue;
        };
        let place = letter.loose_bounds().unwrap();
        let (word, all) = words.last_mut().unwrap();
        word.push(c);
        // From the left and from the top. PDFium gives the places of the page as it is stored.
        let (left, top, right, bottom) = if turned {
            (place.bottom(), place.left(), place.top(), place.right())
        } else {
            let from_top = |y: PdfPoints| PdfPoints::new(height - y.value);
            let (top, bottom) = (from_top(place.top()), from_top(place.bottom()));
            (place.left(), top, place.right(), bottom)
        };
        all[0] = all[0].min(left.value);
        all[1] = all[1].min(top.value);
        all[2] = all[2].max(right.value);
        all[3] = all[3].max(bottom.value);
    }
    words.retain(|(word, _)| word.chars().count() > 4);
    let dark = |[left, top, right, bottom]: [f32; 4]| {
        let across = (left * SCALE) as u32..(right * SCALE) as u32;
        let down = (top * SCALE) as u32..(bottom * SCALE) as u32;
        let all = across.flat_map(|x| down.clone().map(move |y| (x, y)));
        let all: Vec<u8> = all
            .filter_map(|(x, y)| drawn.get_pixel_checked(x, y))
            .map(|p| p.0[0])
            .collect();
        // The paper may lie in a shadow. Ink is far darker than the paper around it.
        let paper = all.iter().copied().max().unwrap_or(255);
        all.iter().filter(|p| **p < paper / 2).count() as f32 / all.len().max(1) as f32
    };
    let both = |(word, place): (String, [f32; 4])| {
        let [left, top, right, bottom] = place;
        // A line of text and the gap above it are about as high as each other here. Upright and on
        // its side: the gap lies across the shorter side of the word.
        let (wide, high) = (right - left, bottom - top);
        let above = if wide > high {
            [left, top - high * 0.8, right, top - high * 0.2]
        } else {
            [left - wide * 0.8, top, left - wide * 0.2, bottom]
        };
        (word, dark(place), dark(above))
    };
    words.into_iter().map(both).collect()
}

#[test]
fn a_scan_looks_the_same_and_has_its_words() {
    let work = Workplace::new();
    let scan = fixture("scan.pdf");
    let done = searchable(&work, std::slice::from_ref(&scan)).unwrap();
    assert_eq!(done.path, work.folder().join("scan with text.pdf"));
    assert!(
        done.proof.ends_with("Every page looks like the scan."),
        "{}",
        done.proof
    );
    let (new, old) = (look(&done.path), look(&scan));
    assert_eq!(new.count, 2);
    assert!(old.is_scan() && !new.is_scan());
    let flat = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
    let first = flat(&new.pages[0].text);
    assert!(
        first.contains("Every tree with ten points has exactly nine lines."),
        "{first}"
    );
    assert!(
        new.pages[1].letters().contains("বাংলাদেশ"),
        "{}",
        new.pages[1].text
    );
    // The words lie on the picture, and the picture is the same one.
    let (new, old) = (
        fs::metadata(&done.path).unwrap(),
        fs::metadata(&scan).unwrap(),
    );
    assert!(
        new.len() < old.len() + 12_000,
        "{} and {}",
        new.len(),
        old.len()
    );
}

/// The photo is crooked and in a shadow, and it may lie any way round. The words must lie on the
/// ink all the same.
#[test]
fn the_words_lie_exactly_on_the_printed_ones() {
    each(&["0", "90", "180", "270"], |turn| {
        let work = Workplace::new();
        let photo = fixture("page-photo.jpg");
        let photo = magick(&["jpg:-", "-rotate", turn, "jpg:-"], &photo);
        let photo = work.input("photo.jpg", &photo);
        let done = searchable(&work, &[photo]).unwrap();
        let found = ink(&done.path);
        assert!(found.len() > 15, "{turn}: {found:?}");
        let on = found
            .iter()
            .filter(|(_, on, above)| *on > 0.08 && on > above);
        let share = on.count() as f32 / found.len() as f32;
        assert!(share > 0.95, "{turn}: {share} {found:?}");
    });
}

#[test]
fn scans_and_photos_become_one_file_in_order() {
    let work = Workplace::new();
    let inputs = ["page-photo.jpg", "scan.pdf", "page-photo.jpg"].map(fixture);
    let done = searchable(&work, &inputs).unwrap();
    let hoped = work.folder().join("page-photo and 2 more with text.pdf");
    assert_eq!(done.path, hoped);
    let new = look(&done.path);
    assert_eq!(new.count, 4);
    let has = |i: usize, word: &str| new.pages[i].letters().contains(word);
    assert!(has(0, "Graphs") && has(1, "Graphs") && has(2, "বাংলাদেশ") && has(3, "Graphs"));
}

#[test]
fn pages_that_are_stored_turned_and_protected_files_work_or_say_why() {
    let work = Workplace::new();
    let turned = work.input("turned scan.pdf", b"");
    let (from, to) = (fixture("scan.pdf"), turned.to_str().unwrap().to_owned());
    qpdf(&[from.to_str().unwrap(), "--rotate=+90:1", &to]);
    let done = searchable(&work, &[turned]).unwrap();
    let found = ink(&done.path);
    let on = found
        .iter()
        .filter(|(_, on, above)| *on > 0.08 && on > above);
    assert!(on.count() * 20 > found.len() * 19, "{found:?}");

    let files = work.files();
    for bad in ["guarded.pdf", "locked.pdf"] {
        assert!(searchable(&work, &[fixture(bad)]).is_err(), "{bad}");
    }
    assert_eq!(work.files(), files);
}
