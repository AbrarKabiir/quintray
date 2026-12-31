//! Taking place, time and camera out of photos and videos.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::{Workplace, engines, ffmpeg, ffprobe, fixture, magick};
use quintray_core::convert::{Done, Problem};
use quintray_core::engines::Engine;
use quintray_core::fit::Fit;
use quintray_core::limits::Limit;

fn clean(work: &Workplace, input: &Path, limit: Option<Limit>) -> Result<Done, Problem> {
    work.run(&Fit {
        input: input.to_owned(),
        limit,
        clean: true,
        or_smallest: false,
        folder: work.folder().to_owned(),
    })
}

/// Everything that ImageMagick finds in the notes of a picture. It did not write them.
fn notes(path: &Path) -> String {
    let said = Command::new(engines().path(Engine::ImageMagick))
        .args([
            "identify",
            "-format",
            "%[EXIF:*]%[profile:xmp]%[profile:iptc]%c",
        ])
        .arg(path)
        .output()
        .unwrap();
    String::from_utf8_lossy(&said.stdout).trim().to_owned()
}

fn holds(path: &Path, what: &[u8]) -> bool {
    let bytes = fs::read(path).unwrap();
    bytes.windows(what.len()).any(|part| part == what)
}

/// ImageMagick does not write the camera into a TIFF, so a new list of notes is put behind its end.
fn tiff_with_a_camera() -> Vec<u8> {
    let mut tiff = magick(&["png:-", "tiff:-"], &fixture("photo.png"));
    assert!(tiff.starts_with(b"II"));
    let start = u32::from_le_bytes(tiff[4..8].try_into().unwrap()) as usize;
    let count = usize::from(u16::from_le_bytes(
        tiff[start..start + 2].try_into().unwrap(),
    ));
    let list = tiff[start + 2..][..count * 12].to_vec();
    let mut entries: Vec<Vec<u8>> = list.chunks(12).map(<[u8]>::to_vec).collect();
    let camera = b"Quintray Test Camera\0";
    let at = tiff.len() as u32;
    tiff.extend(camera);
    tiff.push(0);
    let mut entry = vec![0x10, 0x01, 2, 0];
    entry.extend((camera.len() as u32).to_le_bytes());
    entry.extend(at.to_le_bytes());
    entries.push(entry);
    entries.sort_by_key(|entry| u16::from_le_bytes([entry[0], entry[1]]));
    let start = tiff.len() as u32;
    tiff[4..8].copy_from_slice(&start.to_le_bytes());
    tiff.extend((entries.len() as u16).to_le_bytes());
    tiff.extend(entries.concat());
    tiff.extend([0; 4]);
    tiff
}

/// The film of a phone that wrote down where it was: 0 degrees north and east, in the sea.
fn film_with_a_place(work: &Workplace) -> PathBuf {
    let film = work.input("beach.mov", b"");
    let clip = fixture("phone.mov");
    ffmpeg(&[
        "-i",
        clip.to_str().unwrap(),
        "-map",
        "0",
        "-c",
        "copy",
        "-movflags",
        "use_metadata_tags",
        "-metadata",
        "com.apple.quicktime.location.ISO6709=+00.0000+000.0000/",
        "-metadata",
        "com.apple.quicktime.model=Quintray Test Camera",
        "-metadata",
        "location=+00.0000+000.0000/",
        "-metadata",
        "creation_time=2026-07-14T09:30:00Z",
        film.to_str().unwrap(),
    ]);
    film
}

#[test]
fn a_photo_keeps_every_pixel_and_loses_its_notes() {
    let work = Workplace::new();
    let photo = fixture("photo.jpg");
    assert!(notes(&photo).contains("GPS"), "{}", notes(&photo));
    let done = clean(&work, &photo, None).unwrap();
    assert_eq!(done.path, work.folder().join("photo without place.jpg"));
    let left = notes(&done.path);
    assert!(
        !left.contains("GPS") && !left.contains("Camera") && !left.contains("2026"),
        "{left}"
    );
    // Which way is up is no secret.
    assert!(left.contains("Orientation=6"), "{left}");
    // The same decoder gives the same pixels, because the picture was copied and not saved again.
    assert_eq!(
        image::open(&photo).unwrap().into_rgb8(),
        image::open(&done.path).unwrap().into_rgb8()
    );
    assert!(done.proof.contains("place"), "{}", done.proof);
}

#[test]
fn every_kind_of_picture_comes_out_without_notes() {
    let files = [
        ("heic", "jpg"),
        ("png", "png"),
        ("webp", "webp"),
        ("avif", "avif"),
        ("tiff", "png"),
    ];
    common::each(&files, |(name, extension)| {
        let work = Workplace::new();
        let photo = match *name {
            "heic" => fixture("photo.heic"),
            "tiff" => work.input("photo.tiff", &tiff_with_a_camera()),
            // The notes of the JPG move along into the other formats.
            _ => {
                let bytes = magick(&["jpg:-", &format!("{name}:-")], &fixture("photo.jpg"));
                work.input(&format!("photo.{name}"), &bytes)
            }
        };
        assert!(holds(&photo, b"Quintray Test Camera"), "{name}");
        let done = clean(&work, &photo, None);
        let done = done.unwrap_or_else(|problem| panic!("{name}: {problem:?}"));
        assert_eq!(done.path.extension().unwrap(), *extension, "{name}");
        assert!(!holds(&done.path, b"Quintray Test Camera"), "{name}");
        let left = notes(&done.path);
        assert!(
            !left.contains("GPS") && !left.contains("DateTime"),
            "{name}: {left}"
        );
    });
}

#[test]
fn a_film_keeps_its_pictures_and_loses_its_place() {
    let work = Workplace::new();
    let film = film_with_a_place(&work);
    assert!(holds(&film, b"+00.0000+000.0000"));
    let done = clean(&work, &film, None).unwrap();
    for secret in [
        &b"+00.0000"[..],
        b"Quintray Test Camera",
        b"location",
        b"2026-07-14",
    ] {
        assert!(
            !holds(&done.path, secret),
            "{}",
            String::from_utf8_lossy(secret)
        );
    }
    // Copied and not written again, and still the right way up.
    let of = |path: &Path| {
        ffprobe(
            "stream=codec_name,nb_frames:stream_side_data=rotation",
            path,
        )
    };
    assert_eq!(of(&film), of(&done.path));
}

#[test]
fn a_file_can_fit_and_be_clean_at_once() {
    let work = Workplace::new();
    let limit = |bytes, width| {
        Some(Limit {
            name: "Test".into(),
            bytes,
            width,
        })
    };
    let photo = clean(&work, &fixture("photo.jpg"), limit(None, Some(160))).unwrap();
    assert!(!holds(&photo.path, b"Quintray Test Camera"));
    let film = clean(&work, &film_with_a_place(&work), limit(Some(25_000), None)).unwrap();
    assert!(fs::metadata(&film.path).unwrap().len() <= 25_000);
    assert!(!holds(&film.path, b"+00.0000"));
    // It fits already, and only the notes have to go.
    let small = clean(&work, &fixture("photo.jpg"), limit(Some(1_000_000), None)).unwrap();
    assert!(!holds(&small.path, b"Quintray Test Camera"));
}

#[test]
fn a_photo_with_a_film_behind_its_end_is_clean_too() {
    let work = Workplace::new();
    let mut photo = fs::read(fixture("photo.jpg")).unwrap();
    photo.extend(fs::read(film_with_a_place(&work)).unwrap());
    let photo = work.input("live photo.jpg", &photo);
    let done = clean(&work, &photo, None).unwrap();
    assert!(!holds(&done.path, b"+00.0000"));
}

#[test]
fn a_file_without_notes_has_nothing_to_remove() {
    let work = Workplace::new();
    let once = clean(&work, &fixture("photo.jpg"), None).unwrap();
    let again = clean(&work, &once.path, None).unwrap_err();
    assert_eq!(
        again.to_string(),
        "There is no place, time or camera in this file."
    );
}

#[test]
fn a_pdf_is_not_a_photo() {
    let work = Workplace::new();
    let problem = clean(&work, &fixture("notes.pdf"), None).unwrap_err();
    assert!(matches!(problem, Problem::Unsupported(_)), "{problem:?}");
}
