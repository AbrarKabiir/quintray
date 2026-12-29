//! Where the engines are. They are separate programs, so any of them can be missing.

use std::path::{Path, PathBuf};
use std::{env, io};

use crate::process::{Cancel, Run, RunError};

/// A program that does the real work.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Engine {
    Ffmpeg,
    Ffprobe,
    ImageMagick,
}

impl Engine {
    pub const ALL: [Engine; 3] = [Engine::Ffmpeg, Engine::Ffprobe, Engine::ImageMagick];

    /// The name people know it by.
    pub fn name(self) -> &'static str {
        match self {
            Engine::Ffmpeg => "FFmpeg",
            Engine::Ffprobe => "ffprobe",
            Engine::ImageMagick => "ImageMagick",
        }
    }

    fn file(self) -> &'static str {
        match self {
            Engine::Ffmpeg => "ffmpeg/ffmpeg.exe",
            Engine::Ffprobe => "ffmpeg/ffprobe.exe",
            Engine::ImageMagick => "imagemagick/magick.exe",
        }
    }
}

/// The folder that holds the engines, and the one where they may leave things while they work.
#[derive(Debug, Clone)]
pub struct Engines {
    folder: PathBuf,
    scratch: PathBuf,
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
        Engines {
            folder: folder.into(),
            scratch: env::temp_dir(),
        }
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
        self.folder.join(engine.file())
    }

    /// Every start of an engine begins here.
    pub fn run(&self, engine: Engine) -> Run {
        let run = Run::new(self.path(engine));
        match engine {
            Engine::Ffmpeg | Engine::Ffprobe => run,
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
            .args(["-version"])
            .read(&Cancel::default())?;
        String::from_utf8_lossy(&said.stdout)
            // "ffmpeg version 9.1-essentials_build-www..." and "Version: ImageMagick 7.1.2-39 Q16 ..."
            .split_whitespace()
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
