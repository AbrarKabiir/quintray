//! Making a PDF smaller.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::{Workplace, fixture, magick, qpdf};
use quintray_core::convert::{Done, NextStep, Problem};
use quintray_core::shrink::{Photos, Shrink};

fn shrink(work: &Workplace, input: &Path, photos: Photos) -> Result<Done, Problem> {
    work.run(&Shrink {
        input: input.to_owned(),
        photos,
        folder: work.folder().to_owned(),
    })
}

fn size(path: &Path) -> u64 {
    fs::metadata(path).unwrap().len()
}

/// One page that is a photo of paper, saved as carefully as most scanners do.
fn fresh_scan(work: &Workplace) -> PathBuf {
    let args = ["jpg:-", "-resize", "1240x1754!", "-colorspace", "Gray"];
    let jpg = magick(
        &[&args[..], &["-quality", "95", "jpg:-"]].concat(),
        &fixture("page-photo.jpg"),
    );
    let mut pdf = format!(
        "%PDF-1.7\n1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n\
         2 0 obj << /Type /Pages /Count 1 /Kids [3 0 R] >> endobj\n\
         3 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 4 0 R \
         /Resources << /XObject << /P 5 0 R >> >> >> endobj\n\
         4 0 obj << /Length 27 >> stream\nq 595 0 0 842 0 0 cm /P Do Q\nendstream endobj\n\
         5 0 obj << /Type /XObject /Subtype /Image /Width 1240 /Height 1754 \
         /ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /DCTDecode /Length {} >> stream\n",
        jpg.len()
    )
    .into_bytes();
    pdf.extend(jpg);
    pdf.extend(b"\nendstream endobj\ntrailer << /Root 1 0 R >>\n%%EOF\n");
    let rough = work.input("rough.pdf", &pdf);
    let scan = work.input("fresh.pdf", b"");
    // qpdf writes the list of places that is missing.
    let (from, to) = (rough.to_str().unwrap(), scan.to_str().unwrap());
    qpdf(&["--warning-exit-0", from, to]);
    scan
}

#[test]
fn a_scan_gets_much_smaller_and_stays_the_same_scan() {
    let work = Workplace::new();
    let scan = fresh_scan(&work);
    let good = shrink(&work, &scan, Photos::Good).unwrap();
    assert_eq!(good.path, work.folder().join("fresh small.pdf"));
    assert!(size(&good.path) * 2 < size(&scan), "{}", good.proof);
    let small = shrink(&work, &scan, Photos::Small).unwrap();
    assert!(
        size(&small.path) * 4 < size(&good.path) * 3,
        "{}",
        small.proof
    );
    let ending = "Every page compared with the original.";
    assert!(small.proof.contains(" instead of ") && small.proof.ends_with(ending));
}

#[test]
fn a_scan_that_is_packed_tightly_already_is_left_alone() {
    let work = Workplace::new();
    let problem = shrink(&work, &fixture("scan.pdf"), Photos::Small).unwrap_err();
    assert!(matches!(problem, Problem::NotSmaller), "{problem:?}");
    assert_eq!(work.files(), Vec::<PathBuf>::new());
}

#[test]
fn a_loosely_packed_file_is_packed_well() {
    let work = Workplace::new();
    let loose = work.input("loose.pdf", b"");
    let notes = fixture("notes.pdf");
    let (from, to) = (notes.to_str().unwrap(), loose.to_str().unwrap());
    qpdf(&[
        from,
        "--stream-data=uncompress",
        "--object-streams=disable",
        to,
    ]);
    let done = shrink(&work, &loose, Photos::Good).unwrap();
    assert!(size(&done.path) * 3 < size(&loose), "{}", done.proof);
}

#[test]
fn a_file_that_cannot_get_smaller_is_not_saved_again() {
    let work = Workplace::new();
    let once = shrink(&work, &fixture("turned.pdf"), Photos::Small);
    let input = match once {
        Ok(done) => done.path,
        Err(_) => fixture("turned.pdf"),
    };
    let before = work.files();
    let problem = shrink(&work, &input, Photos::Small).unwrap_err();
    assert_eq!(
        problem.to_string(),
        "This PDF is already as small as Quintray can make it."
    );
    assert_eq!(problem.next(), NextStep::None);
    assert_eq!(work.files(), before);
}

#[test]
fn what_may_not_be_changed_is_left_alone() {
    let work = Workplace::new();
    for file in ["guarded.pdf", "locked.pdf", "photo.jpg"] {
        assert!(
            shrink(&work, &fixture(file), Photos::Good).is_err(),
            "{file}"
        );
    }
    assert_eq!(work.files(), Vec::<PathBuf>::new());
}
