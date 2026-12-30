//! Makes a PDF smaller without drawing it again. qpdf packs everything better and saves the photos
//! again as JPG. The words, the lines and the links stay as they are.

use std::ffi::OsString;
use std::fs;
use std::path::PathBuf;

use crate::convert::{Done, Problem, Stage};
use crate::engines::Engines;
use crate::output::{Output, check_space, size};
use crate::pages::{notes_about, open, qpdf, stem};
use crate::pdf;
use crate::process::Cancel;
use crate::queue::{Lane, Task};
use crate::sys;

/// A new file that saves less than this is not worth having.
const WORTH: f64 = 0.03;

#[derive(Debug, Clone)]
pub struct Shrink {
    pub input: PathBuf,
    pub photos: Photos,
    pub folder: PathBuf,
}

/// What may happen to the photos inside.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Photos {
    /// Looks the same on a screen and on paper.
    Good,
    /// Soft when you look closely.
    Small,
}

impl Photos {
    /// How well a JPG is saved, from 0 to 100.
    fn quality(self) -> u8 {
        match self {
            Photos::Good => 70,
            Photos::Small => 40,
        }
    }
}

impl Task for Shrink {
    fn inputs(&self) -> &[PathBuf] {
        std::slice::from_ref(&self.input)
    }

    fn lane(&self) -> Lane {
        Lane::Small
    }

    fn run(
        &self,
        engines: &Engines,
        cancel: &Cancel,
        on_stage: &mut dyn FnMut(Stage),
    ) -> Result<Done, Problem> {
        let originals = open(engines, self.inputs(), cancel, on_stage)?;
        let hoped = originals.first().map_or(&[][..], |pdf| &pdf.pages);
        let before = fs::metadata(&self.input).map_err(Problem::Input)?.len();

        let folder = &std::path::absolute(&self.folder)?;
        check_space(folder, before)?;
        let name = format!("{} small", stem(&self.input));
        let output = Output::announced(folder, &name, "pdf", &mut |partial| {
            on_stage(Stage::Naming(partial.to_owned()));
        })?;
        let args: [OsString; 9] = [
            sys::any_length(&self.input)?,
            "--compress-streams=y".into(),
            "--recompress-flate".into(),
            "--compression-level=9".into(),
            "--object-streams=generate".into(),
            // Pages that were left out before can leave their pictures behind.
            "--remove-unreferenced-resources=yes".into(),
            "--optimize-images".into(),
            format!("--jpeg-quality={}", self.photos.quality()).into(),
            sys::any_length(output.partial())?,
        ];
        let log = qpdf(engines, &args, cancel).map_err(|problem| problem.or_full_drive(folder))?;

        on_stage(Stage::Checking);
        pdf::check(engines, output.partial(), hoped, cancel)
            .map_err(|problem| problem.or_full_drive(folder))?;
        let after = fs::metadata(output.partial())?.len();
        if after as f64 > before as f64 * (1.0 - WORTH) {
            return Err(Problem::NotSmaller);
        }
        Ok(Done {
            path: output.finish()?,
            proof: format!(
                "{} instead of {}. Every page compared with the original.",
                size(after),
                size(before)
            ),
            notes: notes_about(self.inputs(), &originals, &log),
            ..Done::default()
        })
    }
}
