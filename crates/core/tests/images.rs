//! Real pictures through the real engine. Every check here looks at the file itself.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::fs;
use std::path::Path;
use std::thread;

use common::{Workplace, close, each, engines, fixture, magick};
use image::{ImageDecoder, ImageReader, RgbaImage};
use quintray_core::convert::Problem;
use quintray_core::engines::Engine;
use quintray_core::formats::Format::{self, Avif, Bmp, Heic, Jpg, Png, Tiff, Webp};
use quintray_core::process::{Cancel, RunError};

const INPUTS: [&str; 7] = [
    "photo.jpg",
    "photo.png",
    "photo.webp",
    "photo.avif",
    "photo.tiff",
    "photo.bmp",
    "photo.heic",
];

/// The corners as they are drawn: top left, top right, bottom left, bottom right.
const CORNERS: [[u8; 3]; 4] = [[230, 50, 40], [40, 190, 70], [40, 80, 220], [250, 210, 50]];

/// Opens a picture without Quintray's help.
fn open(path: &Path) -> RgbaImage {
    if path.extension().unwrap() == "avif" {
        let png = magick(&["avif:-", "png:-"], path);
        return image::load_from_memory(&png).unwrap().to_rgba8();
    }
    ImageReader::open(path)
        .unwrap()
        .decode()
        .unwrap()
        .to_rgba8()
}

fn corners(picture: &RgbaImage) -> [[u8; 3]; 4] {
    let (w, h) = picture.dimensions();
    [(20, 20), (w - 20, 20), (20, h - 20), (w - 20, h - 20)].map(|(x, y)| {
        let [r, g, b, _] = picture.get_pixel(x, y).0;
        [r, g, b]
    })
}

/// The fixtures use wide colours. This is what they look like without a profile.
fn as_srgb([r, g, b]: [u8; 3]) -> [u8; 3] {
    let [r, g, b] = [r, g, b].map(|v| (f64::from(v) / 255.0).powf(2.2));
    [
        1.2249 * r - 0.2247 * g,
        -0.0420 * r + 1.0419 * g,
        -0.0197 * r - 0.0786 * g + 1.0979 * b,
    ]
    .map(|v| {
        let v = v.clamp(0.0, 1.0);
        let v = if v < 0.003_130_8 {
            v * 12.92
        } else {
            1.055 * v.powf(1.0 / 2.4) - 0.055
        };
        (v * 255.0).round() as u8
    })
}

fn profile(path: &Path) -> Option<Vec<u8>> {
    let reader = ImageReader::open(path).unwrap();
    reader.into_decoder().unwrap().icc_profile().unwrap()
}

fn contains(file: &Path, what: &[u8]) -> bool {
    fs::read(file)
        .unwrap()
        .windows(what.len())
        .any(|w| w == what)
}

#[test]
fn every_picture_becomes_every_other_kind() {
    thread::scope(|all| {
        for name in INPUTS {
            all.spawn(move || {
                let from = Format::from_extension(name.rsplit('.').next().unwrap()).unwrap();
                for to in from.targets() {
                    let work = Workplace::new();
                    let done = work.convert(&fixture(name), to).unwrap();
                    let pair = format!("{name} to {to:?}");
                    assert_eq!(
                        done.path,
                        work.folder().join(format!("photo.{}", to.extension()))
                    );
                    let picture = open(&done.path);
                    assert_eq!(picture.dimensions(), (320, 240), "{pair}");
                    for (seen, drawn) in corners(&picture).into_iter().zip(CORNERS) {
                        let hoped = if to == Bmp || from == Bmp {
                            as_srgb(drawn)
                        } else {
                            drawn
                        };
                        assert!(close(seen, hoped, 9), "{pair}: {seen:?} is not {hoped:?}");
                    }
                    assert_eq!(work.files(), [done.path], "{pair}");
                }
            });
        }
    });
}

#[test]
fn wide_colours_keep_their_profile() {
    let original = profile(&fixture("photo.png")).unwrap();
    let work = Workplace::new();
    for name in ["photo.heic", "photo.avif", "photo.png"] {
        for to in [Jpg, Png, Webp, Tiff, Avif] {
            if !name.ends_with(to.extension()) {
                let done = work.convert(&fixture(name), to).unwrap();
                let kept = match to {
                    Avif => contains(&done.path, &original),
                    _ => profile(&done.path).as_ref() == Some(&original),
                };
                assert!(kept, "{name} to {to:?}");
            }
        }
    }
}

#[test]
fn see_through_parts_stay_or_turn_white() {
    let work = Workplace::new();
    for (from, to) in [
        ("photo.png", Webp),
        ("photo.png", Avif),
        ("photo.png", Tiff),
        ("photo.avif", Png),
        ("photo.webp", Png),
    ] {
        let done = work.convert(&fixture(from), to).unwrap();
        assert_eq!(
            open(&done.path).get_pixel(160, 120).0[3],
            0,
            "{from} to {to:?}"
        );
        assert!(done.notes.is_empty(), "{from} to {to:?}");
    }
    for to in [Jpg, Bmp] {
        let done = work.convert(&fixture("photo.png"), to).unwrap();
        let middle = open(&done.path).get_pixel(160, 120).0;
        assert!(
            close(middle[..3].try_into().unwrap(), [255; 3], 2),
            "{to:?} {middle:?}"
        );
        assert!(done.notes[0].contains("white"), "{:?}", done.notes);
    }
    let done = work.convert(&fixture("photo.heic"), Jpg).unwrap();
    assert!(done.notes.is_empty());
}

#[test]
fn a_photo_keeps_its_date_camera_and_place() {
    let work = Workplace::new();
    for from in ["photo.jpg", "photo.heic"] {
        for to in [Jpg, Png, Webp, Avif] {
            if !from.ends_with(to.extension()) {
                let done = work.convert(&fixture(from), to).unwrap();
                for known in [&b"Quintray Test Camera"[..], b"2026:07:14 09:30:00"] {
                    assert!(contains(&done.path, known), "{from} to {to:?}");
                }
                let coder = format!("{}:-", to.extension());
                let ask = [&coder, "-format", "%[EXIF:GPSLongitudeRef]", "info:"];
                assert_eq!(magick(&ask, &done.path), b"E", "{from} to {to:?}");
                assert!(done.notes.is_empty(), "{from} to {to:?}");
            }
        }
        for to in [Tiff, Bmp] {
            let done = work.convert(&fixture(from), to).unwrap();
            assert!(
                done.notes[0].contains("date, camera and place"),
                "{:?}",
                done.notes
            );
        }
    }
}

#[test]
fn a_turned_photo_is_not_turned_twice() {
    let work = Workplace::new();
    for from in ["photo.jpg", "photo.heic"] {
        for to in [Png, Webp, Tiff] {
            let done = work.convert(&fixture(from), to).unwrap();
            let mut decoder = ImageReader::open(&done.path)
                .unwrap()
                .into_decoder()
                .unwrap();
            assert_eq!(decoder.dimensions(), (320, 240));
            let turn = decoder.orientation().unwrap();
            assert_eq!(
                turn,
                image::metadata::Orientation::NoTransforms,
                "{from} to {to:?}"
            );
        }
    }
}

#[test]
fn a_broken_picture_is_refused_and_leaves_nothing() {
    for name in INPUTS {
        let work = Workplace::new();
        let bytes = fs::read(fixture(name)).unwrap();
        let cut = work.input(&format!("cut-{name}"), &bytes[..bytes.len() * 6 / 10]);
        let mut rotten = bytes.clone();
        let half = rotten.len() / 2;
        rotten.truncate(half);
        rotten.resize(bytes.len(), 0);
        let rotten = work.input(&format!("rotten-{name}"), &rotten);
        for input in [cut, rotten] {
            let to = if name == "photo.jpg" { Png } else { Jpg };
            let result = work.convert(&input, to);
            // Uncompressed pixels that are all zero are still a picture.
            if name == "photo.bmp" && input.ends_with("rotten-photo.bmp") {
                assert!(result.is_ok());
                continue;
            }
            assert!(
                matches!(result, Err(Problem::Damaged(_))),
                "{input:?}: {result:?}"
            );
            assert!(work.files().is_empty(), "{input:?}");
        }
    }
}

#[test]
fn a_file_that_is_no_picture_says_what_it_is() {
    let work = Workplace::new();
    let empty = work.input("empty.jpg", b"");
    assert!(matches!(work.convert(&empty, Png), Err(Problem::Empty)));
    let text = work.input("notes.jpg", b"Dear diary, this is not a photo.");
    assert!(matches!(work.convert(&text, Png), Err(Problem::Unknown)));
    let gone = work.folder().join("gone.jpg");
    assert!(matches!(work.convert(&gone, Png), Err(Problem::Input(_))));
    let same = work.convert(&fixture("photo.png"), Png);
    assert!(matches!(same, Err(Problem::CannotBecome { .. })));
    assert!(work.files().is_empty());
}

#[test]
fn a_wrong_ending_does_not_matter() {
    let work = Workplace::new();
    let png = work.input("holiday.jpg", &fs::read(fixture("photo.png")).unwrap());
    let done = work.convert(&png, Webp).unwrap();
    assert_eq!(done.from, Some(Png));
    assert_eq!(done.path.file_name().unwrap(), "holiday.webp");
}

#[test]
fn unusual_pictures_work() {
    let work = Workplace::new();
    let made = |name: &str, args: &[&str]| work.input(name, &magick(args, &fixture("photo.jpg")));
    let cmyk = made(
        "print.jpg",
        &[
            "jpg:-",
            "-auto-orient",
            "+profile",
            "icc",
            "-colorspace",
            "CMYK",
            "jpg:-",
        ],
    );
    let grey = made("grey.jpg", &["jpg:-", "-colorspace", "Gray", "jpg:-"]);
    let deep = made("deep.png", &["jpg:-", "-depth", "16", "png48:-"]);
    let pages = made(
        "pages.tiff",
        &["jpg:-", "(", "+clone", "-flip", ")", "tiff:-"],
    );
    let moving = made(
        "moving.webp",
        &["jpg:-", "(", "+clone", "-negate", ")", "webp:-"],
    );

    let done = work.convert(&cmyk, Png).unwrap();
    for (seen, drawn) in corners(&open(&done.path)).into_iter().zip(CORNERS) {
        assert!(close(seen, drawn, 12), "{seen:?} is not {drawn:?}");
    }
    for (input, to) in [
        (&grey, Webp),
        (&grey, Avif),
        (&deep, Jpg),
        (&deep, Avif),
        (&deep, Tiff),
    ] {
        let done = work.convert(input, to).unwrap();
        assert_eq!(
            open(&done.path).dimensions(),
            (320, 240),
            "{input:?} to {to:?}"
        );
    }
    let done = work.convert(&pages, Png).unwrap();
    assert_eq!(
        done.notes,
        ["Only the first of 2 pictures in this file was converted."]
    );
    let done = work.convert(&moving, Png).unwrap();
    assert_eq!(
        done.notes,
        ["Only the first of 2 pictures in this file was converted."]
    );
}

#[test]
fn tiny_long_and_noisy_pictures_pass_the_check() {
    let sizes = [
        (1, 1),
        (3, 5),
        (16, 16),
        (1, 900),
        (900, 2),
        (33, 31),
        (200, 150),
    ];
    each(&sizes, |&(w, h)| {
        let work = Workplace::new();
        let mut state = 7_u32;
        let mut noise = || {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 24) as u8
        };
        let picture =
            image::RgbImage::from_fn(w, h, |_, _| image::Rgb([noise(), noise(), noise()]));
        let mut bytes = std::io::Cursor::new(Vec::new());
        picture
            .write_to(&mut bytes, image::ImageFormat::Png)
            .unwrap();
        let input = work.input("noise.png", bytes.get_ref());
        for to in Png.targets() {
            let result = work.convert(&input, to);
            assert!(result.is_ok(), "{w}x{h} to {to:?}: {result:?}");
        }
    });
}

#[test]
fn a_phone_picture_with_a_colour_number_gets_a_profile() {
    // Some phones write "Display P3" as a number in the container instead of a profile.
    let bytes = fs::read(fixture("photo.avif")).unwrap();
    let at = bytes.windows(8).position(|w| w == b"colrprof").unwrap() - 4;
    let size = u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
    let mut number = bytes[at..at + 4].to_vec();
    number.extend(b"colrnclx\0\x0c\0\x0d\0\x06\x80");
    // The box keeps its size, so nothing after it moves.
    number.resize(size, 0);
    let mut p3 = bytes.clone();
    p3[at..at + size].copy_from_slice(&number);

    let work = Workplace::new();
    let done = work.convert(&work.input("p3.avif", &p3), Png).unwrap();
    assert!(profile(&done.path).is_some());
    for (seen, drawn) in corners(&open(&done.path)).into_iter().zip(CORNERS) {
        assert!(close(seen, drawn, 9), "{seen:?} is not {drawn:?}");
    }

    let mut hdr = p3;
    hdr[at + 15] = 16;
    let result = work.convert(&work.input("hdr.avif", &hdr), Png);
    assert!(matches!(result, Err(Problem::Unsupported(_))), "{result:?}");
}

#[test]
fn the_engine_may_only_do_what_quintray_needs() {
    for name in ["policy.xml", "srgb.icc", "display-p3.icc"] {
        let ours = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("assets")
            .join(name);
        let used = engines().folder().join("imagemagick").join(name);
        let same = fs::read(ours).unwrap() == fs::read(used).unwrap();
        assert!(same, "Run scripts/get-engines.ps1 to copy the new {name}");
    }

    let work = Workplace::new();
    let secret = work.input("secret.txt", b"secret");
    let svg = work.input(
        "a.svg",
        b"<svg xmlns='http://www.w3.org/2000/svg' width='9' height='9'/>",
    );
    let at = format!("text:@{}", secret.display());
    let label = format!("label:@{}", secret.display());
    for (args, input) in [
        (["svg:-", "png:-"], &svg),
        (["msl:-", "png:-"], &svg),
        (["mvg:-", "png:-"], &svg),
        (["pdf:-", "png:-"], &svg),
        (["https://example.invalid/a.png", "png:-"], &svg),
        ([&at, "png:-"], &svg),
        ([&label, "png:-"], &svg),
        (["jpg:-", "ps:-"], &fixture("photo.jpg")),
    ] {
        let run = engines().run(Engine::ImageMagick).args(args).input(input);
        match run.finish(&Cancel::default()) {
            Err(RunError::Failed { log, .. }) => {
                assert!(log.contains("security policy"), "{args:?}: {log}");
            }
            other => panic!("{args:?}: {other:?}"),
        }
    }
}

#[test]
fn cancel_leaves_nothing() {
    let work = Workplace::new();
    let picture = RgbaImage::from_fn(3000, 2000, |x, y| image::Rgba([x as u8, y as u8, 9, 255]));
    let mut bytes = std::io::Cursor::new(Vec::new());
    picture
        .write_to(&mut bytes, image::ImageFormat::Bmp)
        .unwrap();
    let input = work.input("big.bmp", bytes.get_ref());
    for wait in [0, 30, 120, 400] {
        let cancel = Cancel::default();
        let result = thread::scope(|both| {
            let job = both.spawn(|| work.convert_until(&input, Png, &cancel));
            thread::sleep(std::time::Duration::from_millis(wait));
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
fn heic_is_only_an_input() {
    let work = Workplace::new();
    let result = work.convert(&fixture("photo.png"), Heic);
    assert!(matches!(result, Err(Problem::CannotBecome { .. })));
}

#[test]
fn the_proof_names_the_size_that_was_seen() {
    let work = Workplace::new();
    for name in ["photo.png", "photo.jpg", "photo.heic"] {
        let done = work.convert(&fixture(name), Webp).unwrap();
        let (width, height) = open(&done.path).dimensions();
        let hoped = format!("Checked. Opens at {width} × {height}, same as the original.");
        assert_eq!(done.proof, hoped);
    }
}
