//! Large test files. They are made when a test needs them, because git should not carry them, and
//! because a made-up key in a repository looks like a real one to every scanner.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use super::{ffmpeg, magick, qpdf};

/// Many shapes and a fine grain, like a photo of a busy place. Always the same.
const SCENE: &str = "mandelbrot=s=3000x2000:start_scale=0.3";
const GRAIN: &str = "noise=alls=10:allf=p";

/// 3000 x 2000 as a JPG of several megabytes.
pub fn photo() -> &'static [u8] {
    static PHOTO: OnceLock<Vec<u8>> = OnceLock::new();
    PHOTO.get_or_init(|| {
        let picture = [
            "-frames:v",
            "1",
            "-c:v",
            "mjpeg",
            "-q:v",
            "2",
            "-f",
            "image2pipe",
            "-",
        ];
        ffmpeg(&[&["-f", "lavfi", "-i", SCENE, "-vf", GRAIN][..], &picture].concat())
    })
}

/// The photo with other settings, such as `-resize 800x png:-`.
pub fn photo_as(folder: &Path, args: &[&str]) -> Vec<u8> {
    let path = folder.join("photo-to-change.jpg");
    fs::write(&path, photo()).unwrap();
    let made = magick(&[&["jpg:-"][..], args].concat(), &path);
    fs::remove_file(path).unwrap();
    made
}

/// A video with sound, and with grain like that of a good camera. The size is like "1280x720".
pub fn clip(to: &Path, size: &str, seconds: u32) {
    clip_with_grain(to, size, seconds, 5);
}

/// With a grain of 12 it is the worst case: every pixel changes in every picture.
pub fn clip_with_grain(to: &Path, size: &str, seconds: u32, grain: u32) {
    let seen = format!("testsrc2=s={size}:r=30:d={seconds},noise=alls={grain}:allf=t");
    let heard = format!("sine=440:r=48000:d={seconds}");
    ffmpeg(&[
        "-f",
        "lavfi",
        "-i",
        &seen,
        "-f",
        "lavfi",
        "-i",
        &heard,
        "-c:v",
        "libx264",
        "-preset",
        "ultrafast",
        "-crf",
        "20",
        "-pix_fmt",
        "yuv420p",
        "-c:a",
        "aac",
        "-b:a",
        "192k",
        "-ac",
        "2",
        to.to_str().unwrap(),
    ]);
}

/// A drawing with plain colours, stored without any packing.
pub fn loose_png(width: u32, height: u32) -> Vec<u8> {
    let drawing = image::RgbImage::from_fn(width, height, |x, y| {
        let line = x / 40 % 5 == 0 || y / 50 % 6 == 0;
        image::Rgb(if line { [30, 60, 120] } else { [250, 248, 240] })
    });
    let mut png = Vec::new();
    let packing = image::codecs::png::CompressionType::Uncompressed;
    let filter = image::codecs::png::FilterType::NoFilter;
    let encoder = image::codecs::png::PngEncoder::new_with_quality(&mut png, packing, filter);
    drawing.write_with_encoder(encoder).unwrap();
    png
}

// ---- a PDF with every kind of picture ----

/// The names are written on the pages, in this order.
pub const KINDS: [&str; 10] = [
    "colour",
    "colour again",
    "grey",
    "plain bytes",
    "see-through",
    "ink",
    "palette",
    "black and white",
    "profile",
    "grouped",
];

/// The pictures in the PDF have this many pixels.
pub const ACROSS: u32 = 1500;
pub const DOWN: u32 = 1000;

/// The objects of a PDF, in order.
pub struct Pdf(pub Vec<Vec<u8>>);

impl Pdf {
    /// Returns the number of the object.
    pub fn add(&mut self, object: impl Into<Vec<u8>>) -> usize {
        self.0.push(object.into());
        self.0.len()
    }

    pub fn stream(&mut self, head: &str, data: &[u8]) -> usize {
        let start = format!("<< {head} /Length {} >>\nstream\n", data.len());
        self.add([start.as_bytes(), data, b"\nendstream"].concat())
    }

    fn picture(&mut self, head: &str, data: &[u8]) -> usize {
        let size = format!("/Width {ACROSS} /Height {DOWN}");
        self.stream(
            &format!("/Type /XObject /Subtype /Image {size} {head}"),
            data,
        )
    }

    pub fn write(&self) -> Vec<u8> {
        let mut pdf = b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n".to_vec();
        let mut table = format!("xref\n0 {}\n0000000000 65535 f \n", self.0.len() + 1);
        for (i, object) in self.0.iter().enumerate() {
            table += &format!("{:010} 00000 n \n", pdf.len());
            pdf.extend(format!("{} 0 obj\n", i + 1).bytes());
            pdf.extend(object);
            pdf.extend(b"\nendobj\n");
        }
        let (start, count) = (pdf.len(), self.0.len() + 1);
        pdf.extend(table.bytes());
        let end = format!("trailer << /Root 1 0 R /Size {count} >>\nstartxref\n{start}\n%%EOF\n");
        pdf.extend(end.bytes());
        pdf
    }
}

/// Ten pages, one for each of `KINDS`.
pub fn pdf_of_all_kinds(folder: &Path) -> PathBuf {
    static BYTES: OnceLock<Vec<u8>> = OnceLock::new();
    let path = folder.join("all kinds.pdf");
    // Drawing it takes seconds, so each test program does that only once.
    let bytes = BYTES
        .get_or_init(|| fs::read(draw_all_kinds(tempfile::tempdir().unwrap().path())).unwrap());
    fs::write(&path, bytes).unwrap();
    path
}

fn draw_all_kinds(folder: &Path) -> PathBuf {
    let resize = format!("{ACROSS}x{DOWN}!");
    let jpg = |more: &[&str]| {
        photo_as(
            folder,
            &[
                &["-resize", &resize][..],
                more,
                &["-quality", "92", "jpg:-"],
            ]
            .concat(),
        )
    };
    let raw = |more: &[&str]| {
        let png = photo_as(
            folder,
            &[&["-resize", &resize][..], more, &["png:-"]].concat(),
        );
        image::load_from_memory(&png).unwrap()
    };
    let colours = raw(&[]).into_rgb8().into_raw();
    let greys = raw(&["-colorspace", "Gray"]).into_luma8().into_raw();
    let mut pdf = Pdf(vec![Vec::new(), Vec::new()]);
    let font = pdf.add("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>");
    let device = |colours: &str| format!("/ColorSpace /{colours} /BitsPerComponent 8");

    let colour = pdf.picture(&(device("DeviceRGB") + " /Filter /DCTDecode"), &jpg(&[]));
    let grey = pdf.picture(
        &(device("DeviceGray") + " /Filter /DCTDecode"),
        &jpg(&["-colorspace", "Gray"]),
    );
    let plain = pdf.picture(&device("DeviceRGB"), &colours);
    let mask = pdf.picture(&device("DeviceGray"), &greys);
    let clear = pdf.picture(
        &format!("{} /SMask {mask} 0 R", device("DeviceRGB")),
        &colours,
    );
    // Programs of Adobe store ink the other way round, and say so with /Decode.
    let ink = pdf.picture(
        &(device("DeviceCMYK") + " /Filter /DCTDecode /Decode [1 0 1 0 1 0 1 0]"),
        &jpg(&["-colorspace", "CMYK"]),
    );
    let sixteen: Vec<u8> = (0..16_u8)
        .flat_map(|i| [i * 17, i * 11, 255 - i * 17])
        .collect();
    let sixteen: String = sixteen.iter().map(|byte| format!("{byte:02x}")).collect();
    let palette = pdf.picture(
        &format!("/ColorSpace [/Indexed /DeviceRGB 15 <{sixteen}>] /BitsPerComponent 8"),
        &greys.iter().map(|grey| grey / 16).collect::<Vec<_>>(),
    );
    let bits: Vec<u8> = greys
        .chunks(ACROSS as usize)
        .flat_map(|row| row.chunks(8))
        .map(|eight| (0..8).fold(0, |byte, i| byte << 1 | u8::from(eight.get(i) > Some(&110))))
        .collect();
    let black = pdf.picture("/ColorSpace /DeviceGray /BitsPerComponent 1", &bits);
    let icc = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/display-p3.icc");
    let icc = pdf.stream("/N 3", &fs::read(icc).unwrap());
    let profile = pdf.picture(
        &format!("/ColorSpace [/ICCBased {icc} 0 R] /BitsPerComponent 8 /Filter /DCTDecode"),
        &jpg(&["-flip"]),
    );
    let inside = pdf.picture(
        &(device("DeviceRGB") + " /Filter /DCTDecode"),
        &jpg(&["-flop"]),
    );
    let group = pdf.stream(
        &format!(
            "/Type /XObject /Subtype /Form /BBox [0 0 1 1] /Resources << /XObject << /In {inside} 0 R >> >>"
        ),
        b"/In Do",
    );

    let drawn = [
        colour, colour, grey, plain, clear, ink, palette, black, profile, group,
    ];
    let mut pages = Vec::new();
    for (name, picture) in KINDS.iter().zip(drawn) {
        let words = format!(
            "BT /F 20 Tf 50 760 Td (A page with a picture in {name}) Tj ET\n\
             q 480 0 0 320 50 400 cm /P Do Q"
        );
        let content = pdf.stream("", words.as_bytes());
        pages.push(pdf.add(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents {content} 0 R \
             /Resources << /Font << /F {font} 0 R >> /XObject << /P {picture} 0 R >> >> >>"
        )));
    }
    let kids: String = pages.iter().map(|page| format!("{page} 0 R ")).collect();
    pdf.0[0] = b"<< /Type /Catalog /Pages 2 0 R >>".to_vec();
    pdf.0[1] = format!("<< /Type /Pages /Count {} /Kids [{kids}] >>", pages.len()).into();

    let rough = folder.join("rough.pdf");
    let neat = folder.join("neat.pdf");
    fs::write(&rough, pdf.write()).unwrap();
    // qpdf writes the list of places that is missing, and packs the plain bytes.
    qpdf(&[
        "--warning-exit-0",
        rough.to_str().unwrap(),
        neat.to_str().unwrap(),
    ]);
    fs::remove_file(rough).unwrap();
    neat
}

// ---- the folder of an assignment ----

/// Put together here, so that no file in the repository holds something that looks like a key.
pub fn made_up_key(start: &str, letters: usize) -> String {
    let rest = "Q7x2Lm9TzR4vK8pW1sN6yB3dF5hJ0gCa"
        .chars()
        .cycle()
        .take(letters);
    start.chars().chain(rest).collect()
}

/// A student's project with everything that does not belong into an assignment.
pub fn project(folder: &Path) -> PathBuf {
    let root = folder.join("lab 3 🌱");
    let write = |name: &str, text: &str| {
        let path = root.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    };
    write(
        "src/Main.java",
        "class Main { public static void main(String[] a) {} }\n",
    );
    write("src/deep/er/Käse.java", "class Käse {}\n");
    write("report.pdf", "%PDF-1.7\n");
    write("আমার নোট.md", "# নোট\n");
    write("empty.txt", "");
    write("bin/Main.class", "\u{1}");
    write("obj/x.o", "\u{1}");
    write("target/debug/app.exe", "\u{1}");
    write("web/node_modules/left-pad/index.js", "module.exports = 1\n");
    write(".git/config", "[core]\n");
    write(".env", "PASSWORD=made-up\n");
    write(".env.example", "PASSWORD=\n");
    let pem = ["-----BEGIN", "PRIVATE KEY-----"].join(" ");
    write(
        "keys/server.pem",
        &format!("{pem}\n{}\n", made_up_key("MII", 64)),
    );
    write(
        "src/config.js",
        &format!("const key = '{}'\n", made_up_key("AKIA", 16)),
    );
    root
}

/// The film of a phone that wrote down where it was: 0 degrees north and east, in the sea.
pub fn film_with_a_place(film: &Path) {
    let clip = super::fixture("phone.mov");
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
}
