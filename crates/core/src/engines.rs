//! Where the engines are. They are separate programs, so any of them can be missing.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use std::{env, io};

use crate::office::{App, Office};
use crate::process::{Cancel, Run, RunError};

/// More than the largest page needs, and less than a PC has.
const GIB: usize = 1 << 30;

/// A program that does the real work.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Engine {
    Ffmpeg,
    Ffprobe,
    ImageMagick,
    Qpdf,
    /// Our own small program with the library PDFium inside.
    Pdfium,
    Tesseract,
    /// Microsoft Office, through our own small program `quintray-office`. Only if it is there.
    Office(App),
    /// Only if it is there.
    LibreOffice,
}

impl Engine {
    /// The ones that come with Quintray.
    pub const ALL: [Engine; 6] = [
        Engine::Ffmpeg,
        Engine::Ffprobe,
        Engine::ImageMagick,
        Engine::Qpdf,
        Engine::Pdfium,
        Engine::Tesseract,
    ];

    /// The name people know it by.
    pub fn name(self) -> &'static str {
        match self {
            Engine::Ffmpeg => "FFmpeg",
            Engine::Ffprobe => "ffprobe",
            Engine::ImageMagick => "ImageMagick",
            Engine::Qpdf => "qpdf",
            Engine::Pdfium => "PDFium",
            Engine::Tesseract => "Tesseract",
            Engine::Office(app) => app.name(),
            Engine::LibreOffice => "LibreOffice",
        }
    }

    fn file(self) -> &'static str {
        match self {
            Engine::Ffmpeg => r"ffmpeg\ffmpeg.exe",
            Engine::Ffprobe => r"ffmpeg\ffprobe.exe",
            Engine::ImageMagick => r"imagemagick\magick.exe",
            Engine::Qpdf => r"qpdf\qpdf.exe",
            Engine::Pdfium => r"pdfium\pdfium.dll",
            Engine::Tesseract => r"tesseract\tesseract.exe",
            // Not in our folder, see `Engines::path`.
            Engine::Office(_) | Engine::LibreOffice => "",
        }
    }

    fn asks_version(self) -> &'static str {
        match self {
            Engine::Ffmpeg | Engine::Ffprobe | Engine::ImageMagick => "-version",
            _ => "--version",
        }
    }
}

/// A graphics chip with a part that writes H.264.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chip {
    Intel,
    Nvidia,
    Amd,
}

impl Chip {
    /// Intel comes first, because in a laptop with two chips it is the one that saves power.
    pub const ALL: [Chip; 3] = [Chip::Intel, Chip::Nvidia, Chip::Amd];

    pub fn name(self) -> &'static str {
        match self {
            Chip::Intel => "Intel Quick Sync",
            Chip::Nvidia => "NVIDIA NVENC",
            Chip::Amd => "AMD AMF",
        }
    }

    pub(crate) fn encoder(self) -> &'static str {
        match self {
            Chip::Intel => "h264_qsv",
            Chip::Nvidia => "h264_nvenc",
            Chip::Amd => "h264_amf",
        }
    }
}

/// The folder that holds the engines, and the one where they may leave things while they work.
/// Every copy shares what was found out about the graphics chip.
#[derive(Debug, Clone)]
pub struct Engines {
    folder: PathBuf,
    /// Where `quintray-pages` is.
    pages: PathBuf,
    /// Where `quintray-office` is.
    office_program: PathBuf,
    /// For tests. Without it, the real one is looked for.
    office: Option<Office>,
    /// For tests. This program answers for this engine.
    stand_in: Option<(Engine, PathBuf)>,
    scratch: PathBuf,
    chip: Arc<OnceLock<Option<Chip>>>,
    chip_hangs: Arc<AtomicBool>,
}

impl Engines {
    /// Looks in `QUINTRAY_ENGINES`, and without that in the `engines` folder next to this program.
    pub fn find() -> Self {
        let beside_program = || Some(env::current_exe().ok()?.parent()?.join("engines"));
        let folder = env::var_os("QUINTRAY_ENGINES")
            .map(PathBuf::from)
            .or_else(beside_program)
            .unwrap_or_else(|| PathBuf::from("engines"));
        Engines::at(folder)
    }

    pub fn at(folder: impl Into<PathBuf>) -> Self {
        let beside_program = env::current_exe().unwrap_or_default();
        Engines {
            folder: folder.into(),
            pages: beside_program.with_file_name("quintray-pages.exe"),
            office_program: beside_program.with_file_name("quintray-office.exe"),
            office: None,
            stand_in: None,
            scratch: env::temp_dir(),
            chip: Arc::default(),
            chip_hangs: Arc::default(),
        }
    }

    /// Takes this chip without a test.
    #[must_use]
    pub fn with_chip(mut self, chip: Chip) -> Self {
        self.chip = Arc::new(OnceLock::from(Some(chip)));
        self
    }

    /// The chip that encodes on this PC. The first call lets each one encode a second of video.
    pub fn chip(&self) -> Option<Chip> {
        let passes = |chip: &Chip| {
            self.run(Engine::Ffmpeg)
                .args(["-v", "error", "-nostdin", "-f", "lavfi"])
                .args(["-i", "testsrc2=s=1280x720:r=30:d=1,format=nv12"])
                .args(["-c:v", chip.encoder(), "-f", "null", "-"])
                .patience(Duration::from_secs(5))
                .finish(&Cancel::default())
                .is_ok()
        };
        if self.chip_hangs.load(Ordering::Relaxed) {
            return None;
        }
        *self.chip.get_or_init(|| Chip::ALL.into_iter().find(passes))
    }

    /// The chip stopped in the middle of a job. It is not asked again until the next start.
    pub(crate) fn chip_hangs(&self) {
        self.chip_hangs.store(true, Ordering::Relaxed);
    }

    /// Another program that answers for PDFium. For tests, whose own program is somewhere else.
    #[must_use]
    pub fn with_pages(mut self, program: impl Into<PathBuf>) -> Self {
        self.pages = program.into();
        self
    }

    /// Another program that answers for one of the engines in the folder. For tests.
    #[must_use]
    pub fn with_stand_in(mut self, engine: Engine, program: impl Into<PathBuf>) -> Self {
        self.stand_in = Some((engine, program.into()));
        self
    }

    /// Another program that answers for Office. For tests.
    #[must_use]
    pub fn with_office_program(mut self, program: impl Into<PathBuf>) -> Self {
        self.office_program = program.into();
        self
    }

    /// Takes this for what is installed, and does not look.
    #[must_use]
    pub fn with_office(mut self, office: Office) -> Self {
        self.office = Some(office);
        self
    }

    /// The Office on this PC. It is looked for each time, because the person may install it while
    /// Quintray is open. That takes less than a millisecond.
    pub fn office(&self) -> Office {
        self.office.clone().unwrap_or_else(Office::find)
    }

    #[must_use]
    pub fn with_scratch(mut self, folder: impl Into<PathBuf>) -> Self {
        self.scratch = folder.into();
        self
    }

    pub fn scratch(&self) -> &Path {
        &self.scratch
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    pub fn path(&self, engine: Engine) -> PathBuf {
        if let Some((_, program)) = self.stand_in.as_ref().filter(|(of, _)| *of == engine) {
            return program.clone();
        }
        match engine {
            Engine::Office(app) => self.office().microsoft(app).map(Path::to_owned),
            Engine::LibreOffice => self.office().libre.clone(),
            ours => Some(self.folder.join(ours.file())),
        }
        .unwrap_or_default()
    }

    /// Every start of an engine begins here.
    pub fn run(&self, engine: Engine) -> Run {
        let run = Run::new(match engine {
            Engine::Pdfium => self.pages.clone(),
            Engine::Office(_) => self.office_program.clone(),
            _ => self.path(engine),
        });
        match engine {
            Engine::Pdfium => run
                .env("QUINTRAY_PDFIUM", self.path(engine))
                .most_memory(2 * GIB),
            Engine::Qpdf => run.most_memory(3 * GIB),
            Engine::Ffmpeg
            | Engine::Ffprobe
            | Engine::Tesseract
            | Engine::Office(_)
            | Engine::LibreOffice => run,
            // Our own rules, and no search for a graphics chip, which takes longer than most photos.
            Engine::ImageMagick => run
                .env("MAGICK_CONFIGURE_PATH", self.folder.join("imagemagick"))
                .env("MAGICK_OCL_DEVICE", "OFF"),
        }
    }

    /// Starts the engine and asks for its version. An error means it is missing or does not run.
    pub fn version(&self, engine: Engine) -> Result<String, RunError> {
        let said = self
            .run(engine)
            .args([engine.asks_version()])
            .read(&Cancel::default())?;
        String::from_utf8_lossy(&said.stdout)
            // "ffmpeg version 9.1-essentials_build-www...", "Version: ImageMagick 7.1.2-39 Q16 ..."
            // and "tesseract v5.5.6..."
            .split_whitespace()
            .map(|word| word.strip_prefix('v').unwrap_or(word))
            .find(|word| word.starts_with(|c: char| c.is_ascii_digit()))
            .map(|word| {
                word.trim_end_matches("-essentials_build-www.gyan.dev")
                    .to_owned()
            })
            .ok_or_else(|| {
                RunError::Io(io::Error::other(format!(
                    "{} did not say its version",
                    engine.name()
                )))
            })
    }
}
