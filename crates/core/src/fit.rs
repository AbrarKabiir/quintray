//! Makes a file ready to be sent. It can take out place, time and camera, and it can make the file
//! fit under a limit: a size, a width, or both. For the limit it guesses, makes the file, looks at its
//! real size and tries again. A size that was not measured is never promised.

use std::path::{Path, PathBuf};

use crate::convert::{Done, Problem, Stage};
use crate::documents::{self, Document};
use crate::engines::Engines;
use crate::formats::{Format, Kind, Recognised, recognise};
use crate::limits::Limit;
use crate::output::{Output, SaveError, size};
use crate::process::Cancel;
use crate::queue::{Lane, Task};
use crate::{clean, fit_pdf, fit_picture, fit_video};

#[derive(Debug, Clone)]
pub struct Fit {
    pub input: PathBuf,
    /// `None` when only the notes have to go.
    pub limit: Option<Limit>,
    /// Take out where, when and with which camera it was made.
    pub clean: bool,
    /// When nothing fits, save the smallest file that can be made. The person has said so.
    pub or_smallest: bool,
    pub folder: PathBuf,
}

impl Task for Fit {
    fn inputs(&self) -> &[PathBuf] {
        std::slice::from_ref(&self.input)
    }

    fn lane(&self) -> Lane {
        match recognise(&self.input) {
            Ok(Recognised::Known { format, .. }) if format.kind() == Kind::Video => Lane::Videos,
            _ => Lane::Small,
        }
    }

    fn run(
        &self,
        engines: &Engines,
        cancel: &Cancel,
        on_stage: &mut dyn FnMut(Stage),
    ) -> Result<Done, Problem> {
        if self.input.is_dir() {
            return Err(Problem::Folder);
        }
        let mut job = Job {
            engines,
            wish: self,
            folder: std::path::absolute(&self.folder)?,
            cancel,
            on_stage,
        };
        let done = match recognise(&self.input).map_err(Problem::Input)? {
            Recognised::Empty => Err(Problem::Empty),
            Recognised::Unknown => match documents::recognise(&self.input)? {
                Document::Pdf if self.clean => Err(Problem::Unsupported(clean::ONLY_THESE)),
                Document::Pdf => fit_pdf::make(&mut job),
                _ => Err(Problem::Unsupported(
                    "Make a PDF of it first. Then Quintray can make that fit.",
                )),
            },
            Recognised::Known { format, .. } => known(&mut job, format),
        };
        done.map_err(|problem| problem.or_full_drive(&job.folder))
    }
}

fn known(job: &mut Job, format: Format) -> Result<Done, Problem> {
    let fits = if job.wish.limit.is_none() {
        Err(Problem::FitsAlready)
    } else {
        match format.kind() {
            Kind::Picture if format == Format::Gif => Err(Problem::Unsupported(
                "Quintray cannot make a GIF smaller. A video of the same thing is.",
            )),
            Kind::Picture => fit_picture::make(job, format),
            Kind::Video => fit_video::make(job, format),
            Kind::Sound => Err(Problem::Unsupported(
                "Quintray cannot make a sound fit. Convert it to MP3 instead.",
            )),
        }
    };
    match fits {
        // Nothing has to get smaller, so the notes can go without saving the picture again.
        Err(Problem::FitsAlready) if job.wish.clean => clean::make(job, format),
        other => other,
    }
}

/// What each kind of file needs to be made to fit.
pub(crate) struct Job<'a> {
    pub engines: &'a Engines,
    pub wish: &'a Fit,
    pub folder: PathBuf,
    pub cancel: &'a Cancel,
    pub on_stage: &'a mut dyn FnMut(Stage),
}

impl Job<'_> {
    /// So many bytes are allowed.
    pub fn most(&self) -> Option<u64> {
        self.wish.limit.as_ref()?.bytes
    }

    /// So many pixels are allowed from left to right.
    pub fn widest(&self) -> Option<u32> {
        self.wish.limit.as_ref()?.width
    }

    pub fn input(&self) -> &Path {
        &self.wish.input
    }

    /// Is a file with so many bytes small enough?
    pub fn has_room_for(&self, bytes: u64) -> bool {
        self.most().is_none_or(|most| bytes <= most)
    }

    /// Nobody knows how many tries it takes. The bar moves on with each, and slower each time.
    pub fn tried(&mut self, tries: u32) {
        (self.on_stage)(Stage::Converting(1.0 - 0.75_f32.powi(tries as i32)));
    }

    /// The new file, half-made in the folder of the person.
    pub fn output(&mut self, extension: &'static str) -> Result<Output, SaveError> {
        let what = if self.wish.limit.is_some() {
            "small"
        } else {
            "without place"
        };
        let name = format!("{} {what}", crate::pages::stem(self.input()));
        Output::announced(&self.folder, &name, extension, &mut |partial| {
            (self.on_stage)(Stage::Naming(partial.to_owned()));
        })
    }

    /// The person asked for the smallest file, and it is still too large.
    pub fn note_if_above(&self, bytes: u64) -> Option<String> {
        let most = self.most().filter(|most| bytes > *most)?;
        Some(format!("This is larger than the limit of {}.", size(most)))
    }

    pub fn stop_if_cancelled(&self) -> Result<(), Problem> {
        if self.cancel.is_cancelled() {
            return Err(Problem::Cancelled);
        }
        Ok(())
    }
}
