//! Makes a file fit under a limit: a size, a width, or both. It guesses, makes the file, looks at its
//! real size and tries again. A size that was not measured is never promised.

use std::path::{Path, PathBuf};

use crate::convert::{Done, Problem, Stage};
use crate::documents::{self, Document};
use crate::engines::Engines;
use crate::formats::{Kind, Recognised, recognise};
use crate::limits::Limit;
use crate::output::{Output, SaveError, size};
use crate::process::Cancel;
use crate::queue::{Lane, Task};
use crate::{fit_pdf, fit_picture, fit_video};

#[derive(Debug, Clone)]
pub struct Fit {
    pub input: PathBuf,
    pub limit: Limit,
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
                Document::Pdf => fit_pdf::make(&mut job),
                _ => Err(Problem::Unsupported(
                    "Make a PDF of it first. Then Quintray can make that fit.",
                )),
            },
            Recognised::Known { format, .. } => match format.kind() {
                Kind::Picture => fit_picture::make(&mut job, format),
                Kind::Video => fit_video::make(&mut job, format),
                Kind::Sound => Err(Problem::Unsupported(
                    "Quintray cannot make this kind of file fit.",
                )),
            },
        };
        done.map_err(|problem| problem.or_full_drive(&job.folder))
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
    pub fn limit(&self) -> &Limit {
        &self.wish.limit
    }

    pub fn input(&self) -> &Path {
        &self.wish.input
    }

    /// Is a file with so many bytes small enough?
    pub fn has_room_for(&self, bytes: u64) -> bool {
        self.limit().bytes.is_none_or(|most| bytes <= most)
    }

    /// Nobody knows how many tries it takes. The bar moves on with each, and slower each time.
    pub fn tried(&mut self, tries: u32) {
        (self.on_stage)(Stage::Converting(1.0 - 0.75_f32.powi(tries as i32)));
    }

    /// The new file, half-made in the folder of the person.
    pub fn output(&mut self, extension: &'static str) -> Result<Output, SaveError> {
        let name = format!("{} small", crate::pages::stem(self.input()));
        Output::announced(&self.folder, &name, extension, &mut |partial| {
            (self.on_stage)(Stage::Naming(partial.to_owned()));
        })
    }

    /// The person asked for the smallest file, and it is still too large.
    pub fn note_if_above(&self, bytes: u64) -> Option<String> {
        let most = self.limit().bytes.filter(|most| bytes > *most)?;
        Some(format!("This is larger than the limit of {}.", size(most)))
    }

    pub fn stop_if_cancelled(&self) -> Result<(), Problem> {
        if self.cancel.is_cancelled() {
            return Err(Problem::Cancelled);
        }
        Ok(())
    }
}
