//! Where the engines are. They are separate programs, so any of them can be missing.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, io};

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

/// The folder that holds the engines.
#[derive(Debug, Clone)]
pub struct Engines {
    folder: PathBuf,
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
        }
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    pub fn path(&self, engine: Engine) -> PathBuf {
        self.folder.join(engine.file())
    }

    /// Starts the engine and asks for its version. An error means it is missing or does not run.
    pub fn version(&self, engine: Engine) -> io::Result<String> {
        let out = Command::new(self.path(engine)).arg("-version").output()?;
        let said = String::from_utf8_lossy(&out.stdout);
        // "ffmpeg version 9.1-essentials_build-www..." and "Version: ImageMagick 7.1.2-39 Q16 ..."
        said.split_whitespace()
            .find(|word| word.starts_with(|c: char| c.is_ascii_digit()))
            .map(|word| {
                word.trim_end_matches("-essentials_build-www.gyan.dev")
                    .to_owned()
            })
            .ok_or_else(|| io::Error::other(format!("{} did not say its version", engine.name())))
    }
}
