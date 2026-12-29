//! Which files Quintray knows, how it recognises them, and what each can become.

use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Picture,
    Video,
    Sound,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Jpg,
    Png,
    Webp,
    Avif,
    Tiff,
    Bmp,
    Heic,
    Gif,
    Mp4,
    Mkv,
    Webm,
    Mov,
    Avi,
    Mp3,
    M4a,
    Wav,
    Flac,
    Ogg,
}

use Format::{
    Avi, Avif, Bmp, Flac, Gif, Heic, Jpg, M4a, Mkv, Mov, Mp3, Mp4, Ogg, Png, Tiff, Wav, Webm, Webp,
};

/// HEIC and AVI can be read but not written. GIF can be made from a video but not read.
const PICTURES: [Format; 6] = [Jpg, Png, Webp, Avif, Tiff, Bmp];
const VIDEOS: [Format; 4] = [Mp4, Mkv, Webm, Mov];
const SOUNDS: [Format; 5] = [Mp3, M4a, Wav, Flac, Ogg];

impl Format {
    pub const ALL: [Format; 18] = [
        Jpg, Png, Webp, Avif, Tiff, Bmp, Heic, Gif, Mp4, Mkv, Webm, Mov, Avi, Mp3, M4a, Wav, Flac,
        Ogg,
    ];

    pub fn kind(self) -> Kind {
        match self {
            Jpg | Png | Webp | Avif | Tiff | Bmp | Heic | Gif => Kind::Picture,
            Mp4 | Mkv | Webm | Mov | Avi => Kind::Video,
            Mp3 | M4a | Wav | Flac | Ogg => Kind::Sound,
        }
    }

    /// How people write it.
    pub fn name(self) -> &'static str {
        match self {
            Jpg => "JPG",
            Png => "PNG",
            Webp => "WebP",
            Avif => "AVIF",
            Tiff => "TIFF",
            Bmp => "BMP",
            Heic => "HEIC",
            Gif => "GIF",
            Mp4 => "MP4",
            Mkv => "MKV",
            Webm => "WebM",
            Mov => "MOV",
            Avi => "AVI",
            Mp3 => "MP3",
            M4a => "M4A",
            Wav => "WAV",
            Flac => "FLAC",
            Ogg => "OGG",
        }
    }

    /// The ending of a new file.
    pub fn extension(self) -> &'static str {
        match self {
            Jpg => "jpg",
            Png => "png",
            Webp => "webp",
            Avif => "avif",
            Tiff => "tiff",
            Bmp => "bmp",
            Heic => "heic",
            Gif => "gif",
            Mp4 => "mp4",
            Mkv => "mkv",
            Webm => "webm",
            Mov => "mov",
            Avi => "avi",
            Mp3 => "mp3",
            M4a => "m4a",
            Wav => "wav",
            Flac => "flac",
            Ogg => "ogg",
        }
    }

    /// Other endings for the same kind of file.
    fn other_extensions(self) -> &'static [&'static str] {
        match self {
            Jpg => &["jpeg", "jpe", "jfif"],
            Tiff => &["tif"],
            Bmp => &["dib"],
            Heic => &["heif", "hif"],
            Mp4 => &["m4v", "mpg4"],
            Mov => &["qt"],
            Wav => &["wave"],
            Ogg => &["oga", "opus"],
            M4a => &["m4b"],
            _ => &[],
        }
    }

    /// Every ending a file of this format may have, the usual one first.
    pub fn extensions(self) -> impl Iterator<Item = &'static str> {
        let others = self.other_extensions().iter().copied();
        [self.extension()].into_iter().chain(others)
    }

    /// What the ending of a name, or a word such as "jpeg", stands for.
    pub fn from_extension(text: &str) -> Option<Format> {
        let text = text.to_ascii_lowercase();
        let known = |f: &Format| f.extensions().any(|ending| ending == text);
        Format::ALL.into_iter().find(known)
    }

    /// Everything this format can become. This is the only list of pairs in the program.
    pub fn targets(self) -> Vec<Format> {
        let others = |list: &[Format]| list.iter().copied().filter(|&f| f != self).collect();
        match self.kind() {
            _ if self == Gif => Vec::new(),
            Kind::Picture => others(&PICTURES),
            Kind::Sound => others(&SOUNDS),
            Kind::Video => {
                let mut all: Vec<Format> = others(&VIDEOS);
                all.extend(SOUNDS);
                all.push(Gif);
                all
            }
        }
    }

    /// The most likely wish, offered first.
    pub fn usual_target(self) -> Option<Format> {
        let wish = match self {
            Jpg => Png,
            Mp4 => Webm,
            Mp3 => M4a,
            _ => match self.kind() {
                Kind::Picture => Jpg,
                Kind::Video => Mp4,
                Kind::Sound => Mp3,
            },
        };
        self.targets().into_iter().find(|&f| f == wish)
    }

    /// Recognises a file by the bytes it starts with. The name is not asked, because it can be wrong.
    pub fn from_content(start: &[u8]) -> Option<Format> {
        let at = |from: usize, what: &[u8]| start.get(from..from + what.len()) == Some(what);
        let has = |what: &[u8]| start.windows(what.len()).any(|part| part == what);

        if at(0, b"\xff\xd8\xff") {
            Some(Jpg)
        } else if at(0, b"\x89PNG\r\n\x1a\n") {
            Some(Png)
        } else if at(0, b"GIF87a") || at(0, b"GIF89a") {
            Some(Gif)
        } else if at(0, b"BM") && at(6, &[0, 0, 0, 0]) {
            Some(Bmp)
        } else if [&b"II*\0"[..], b"MM\0*", b"II+\0", b"MM\0+"]
            .iter()
            .any(|t| at(0, t))
        {
            Some(Tiff)
        } else if at(0, b"RIFF") || at(0, b"RF64") {
            match start.get(8..12)? {
                b"WEBP" => Some(Webp),
                b"AVI " => Some(Avi),
                b"WAVE" => Some(Wav),
                _ => None,
            }
        } else if at(4, b"ftyp") {
            Some(from_brands(start))
        } else if [&b"moov"[..], b"mdat", b"wide", b"free", b"skip"]
            .iter()
            .any(|t| at(4, t))
        {
            // QuickTime files older than the `ftyp` box
            Some(Mov)
        } else if at(0, b"\x1a\x45\xdf\xa3") {
            Some(if has(b"webm") { Webm } else { Mkv })
        } else if at(0, b"fLaC") {
            Some(Flac)
        } else if at(0, b"OggS") {
            Some(Ogg)
        } else if at(0, b"ID3") || is_mp3_frame(start) {
            Some(Mp3)
        } else {
            None
        }
    }
}

/// MP4, MOV, M4A, HEIC and AVIF share one container. A list of brands at the start tells them apart.
fn from_brands(start: &[u8]) -> Format {
    let size = start
        .first_chunk::<4>()
        .map_or(0, |n| u32::from_be_bytes(*n) as usize);
    let list = start
        .get(8..size.clamp(8, start.len().max(8)))
        .unwrap_or(&[]);
    // The four bytes after the first brand are a version number, not a brand.
    let brands: Vec<&[u8; 4]> = list
        .as_chunks::<4>()
        .0
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != 1)
        .map(|(_, brand)| brand)
        .collect();
    let any = |names: &[&[u8; 4]]| brands.iter().any(|b| names.contains(b));
    let first = |names: &[&[u8; 4]]| brands.first().is_some_and(|b| names.contains(b));

    if any(&[b"avif", b"avis"]) {
        Avif
    } else if any(&[b"heic", b"heix", b"heim", b"heis", b"hevc", b"hevx"])
        || first(&[b"mif1", b"msf1"])
    {
        Heic
    } else if first(&[b"qt  "]) {
        Mov
    } else if first(&[b"M4A ", b"M4B "]) {
        M4a
    } else {
        Mp4
    }
}

/// The header of an MPEG layer 3 frame: eleven set bits, then values that must make sense.
fn is_mp3_frame(start: &[u8]) -> bool {
    let &[a, b, c, ..] = start else { return false };
    let layer_3 = a == 0xff && b & 0xe0 == 0xe0 && b & 0x06 == 0x02 && b & 0x18 != 0x08;
    layer_3 && c >> 4 != 0 && c >> 4 != 15 && c & 0x0c != 0x0c
}

/// What a file turned out to be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recognised {
    Known {
        format: Format,
        /// The ending of the name promised something else, such as a PNG called `.jpg`.
        misnamed: bool,
    },
    Empty,
    Unknown,
}

/// Enough for the brands of an MP4 and the type of a Matroska file.
const START: u64 = 4096;

/// Opens the file for reading and looks at its first bytes.
pub fn recognise(path: &Path) -> io::Result<Recognised> {
    let mut start = Vec::new();
    File::open(path)?.take(START).read_to_end(&mut start)?;
    if start.is_empty() {
        return Ok(Recognised::Empty);
    }
    let named = path
        .extension()
        .and_then(|e| Format::from_extension(&e.to_string_lossy()));
    Ok(match Format::from_content(&start) {
        Some(format) => Recognised::Known {
            format,
            misnamed: named != Some(format),
        },
        None => Recognised::Unknown,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn fixture(name: &str) -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures")
            .join(name)
    }

    #[test]
    fn every_fixture_is_recognised_by_its_content() {
        for (name, format) in [
            ("photo.jpg", Jpg),
            ("photo.png", Png),
            ("photo.webp", Webp),
            ("photo.avif", Avif),
            ("photo.tiff", Tiff),
            ("photo.bmp", Bmp),
            ("photo.heic", Heic),
            ("clip.mp4", Mp4),
            ("clip.mkv", Mkv),
            ("clip.webm", Webm),
            ("live.webm", Webm),
            ("clip.mov", Mov),
            ("phone.mov", Mov),
            ("clip.avi", Avi),
            ("locked.mp4", Mp4),
            ("tone.mp3", Mp3),
            ("tone.m4a", M4a),
            ("tone.wav", Wav),
            ("tone.flac", Flac),
            ("tone.ogg", Ogg),
        ] {
            let known = Recognised::Known {
                format,
                misnamed: false,
            };
            assert_eq!(recognise(&fixture(name)).unwrap(), known, "{name}");
        }
    }

    #[test]
    fn the_content_wins_over_the_name() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("holiday.jpg");
        std::fs::copy(fixture("photo.png"), &path).unwrap();
        let known = Recognised::Known {
            format: Png,
            misnamed: true,
        };
        assert_eq!(recognise(&path).unwrap(), known);

        std::fs::write(&path, "This is a letter, not a photo.").unwrap();
        assert_eq!(recognise(&path).unwrap(), Recognised::Unknown);

        std::fs::write(&path, "").unwrap();
        assert_eq!(recognise(&path).unwrap(), Recognised::Empty);
    }

    #[test]
    fn a_missing_file_is_an_error() {
        assert!(recognise(Path::new("no such file.jpg")).is_err());
    }

    #[test]
    fn pictures_go_in_both_directions_and_heic_only_in() {
        for from in PICTURES {
            let targets = from.targets();
            assert_eq!(targets.len(), 5, "{from:?}");
            assert!(targets.iter().all(|t| PICTURES.contains(t) && *t != from));
        }
        assert_eq!(Heic.targets(), PICTURES);
        assert!(Format::ALL.iter().all(|f| !f.targets().contains(&Heic)));
    }

    #[test]
    fn videos_become_videos_sounds_and_gifs() {
        for from in [Mp4, Mkv, Webm, Mov, Avi] {
            let targets = from.targets();
            assert!(targets.contains(&Gif));
            assert!(SOUNDS.iter().all(|s| targets.contains(s)));
            assert!(VIDEOS.iter().all(|v| *v == from || targets.contains(v)));
            assert!(!targets.contains(&from) && !targets.contains(&Avi));
        }
        assert!(Gif.targets().is_empty());
    }

    #[test]
    fn sounds_only_become_sounds() {
        for from in SOUNDS {
            assert_eq!(from.targets().len(), 4);
            assert!(from.targets().iter().all(|t| SOUNDS.contains(t)));
        }
    }

    #[test]
    fn the_usual_target_is_one_of_the_targets() {
        for from in Format::ALL {
            match from.usual_target() {
                Some(target) => assert!(from.targets().contains(&target), "{from:?}"),
                None => assert_eq!(from, Gif),
            }
        }
        assert_eq!(Heic.usual_target(), Some(Jpg));
        assert_eq!(Mkv.usual_target(), Some(Mp4));
    }

    #[test]
    fn endings_are_understood_in_any_case() {
        assert_eq!(Format::from_extension("JPEG"), Some(Jpg));
        assert_eq!(Format::from_extension("Tif"), Some(Tiff));
        assert_eq!(Format::from_extension("docx"), None);
        for format in Format::ALL {
            assert_eq!(Format::from_extension(format.extension()), Some(format));
            assert_eq!(Format::from_extension(format.name()), Some(format));
        }
    }

    #[test]
    fn a_photo_that_calls_itself_mif1_first_is_still_the_right_kind() {
        let avif = b"\0\0\0\x1cftypmif1\0\0\0\0mif1avifmiaf";
        let heic = b"\0\0\0\x18ftypmif1\0\0\0\0mif1heic";
        assert_eq!(Format::from_content(avif), Some(Avif));
        assert_eq!(Format::from_content(heic), Some(Heic));
    }

    proptest! {
        #[test]
        fn no_bytes_can_make_it_crash(bytes in proptest::collection::vec(any::<u8>(), 0..200)) {
            let _ = Format::from_content(&bytes);
        }

        #[test]
        fn no_bytes_after_a_known_start_can_make_it_crash(
            head in prop::sample::select(vec![&b"\0\0\0\x20ftyp"[..], b"RIFF", b"\xff\xfb", b"\x1a\x45\xdf\xa3", b"BM", b"\xff\xff\xff\xffftyp"]),
            tail in proptest::collection::vec(any::<u8>(), 0..64),
        ) {
            let _ = Format::from_content(&[head, &tail].concat());
        }
    }
}
