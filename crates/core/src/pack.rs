//! Packs an assignment: the right files under the right name, and proof that they come out again.

use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::os::windows::fs::MetadataExt as _;
use std::path::{Component, Path, PathBuf};

use zip::result::ZipError;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, DateTime, ZipArchive, ZipWriter};

use crate::convert::{Done, Problem, Stage};
use crate::engines::Engines;
use crate::output::{Output, check_space, size};
use crate::pack_list::{Entry, MOST_FILES, PackList, list, one_of_them};
use crate::process::Cancel;
use crate::queue::{Lane, Task};
use crate::sys;

#[derive(Debug, Clone)]
pub struct Pack {
    pub root: PathBuf,
    /// Without ".zip".
    pub name: String,
    /// These come along although Quintray would leave them out.
    pub put_back: BTreeSet<PathBuf>,
    /// The ZIP may have so many bytes.
    pub most: Option<u64>,
    pub folder: PathBuf,
}

impl Task for Pack {
    fn inputs(&self) -> &[PathBuf] {
        std::slice::from_ref(&self.root)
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
        on_stage(Stage::Converting(0.0));
        let list = list(&self.root, &self.put_back, cancel)?;
        let count = list.packed().count();
        if count == 0 {
            return Err(Problem::NothingToPack);
        }
        if count > MOST_FILES {
            return Err(Problem::TooManyFiles);
        }
        let folder = &std::path::absolute(&self.folder)?;
        check_space(folder, list.bytes())?;
        let output = Output::announced(folder, &self.name, "zip", &mut |partial| {
            on_stage(Stage::Naming(partial.to_owned()));
        })?;
        self.write(&list, output.partial(), cancel, on_stage)
            .map_err(|problem| problem.or_full_drive(folder))?;
        let bytes = fs::metadata(output.partial())?.len();
        if self.most.is_some_and(|most| bytes > most) {
            let largest = largest(&list);
            return Err(Problem::PackTooLarge { bytes, largest });
        }
        on_stage(Stage::Checking);
        self.prove(&list, output.partial(), engines.scratch(), cancel)?;

        let left_out = list.entries.len() - count;
        let notes = match left_out {
            0 => Vec::new(),
            1 => vec!["1 thing was left out.".to_owned()],
            n => vec![format!("{n} things were left out.")],
        };
        let files = if count == 1 {
            "1 file".to_owned()
        } else {
            format!("{count} files")
        };
        Ok(Done {
            path: output.finish()?,
            proof: format!(
                "Checked. {files}, {}. Unpacked once, and every file is the same as yours.",
                size(bytes)
            ),
            notes,
            bytes: Some(bytes),
            ..Done::default()
        })
    }
}

impl Pack {
    fn write(
        &self,
        list: &PackList,
        to: &Path,
        cancel: &Cancel,
        on_stage: &mut dyn FnMut(Stage),
    ) -> Result<(), Problem> {
        let file = File::options().write(true).truncate(true).open(to)?;
        let mut zip = ZipWriter::new(BufWriter::new(file));
        let all = list.bytes().max(1);
        let mut done = 0;
        for entry in list.packed() {
            let mut from = self.open(entry)?;
            // A ZIP counts from 1980 in the time of this PC. An older file gets the first day.
            let named = |error| one_of_them(&entry.path, error);
            let written = from.metadata().map_err(named)?.last_write_time();
            let time = sys::dos_time(written)
                .and_then(|(day, time)| DateTime::try_from_msdos(day, time).ok());
            let options = SimpleFileOptions::default()
                .compression_method(CompressionMethod::Deflated)
                .large_file(entry.bytes >= u64::from(u32::MAX))
                .last_modified_time(time.unwrap_or_default());
            zip.start_file(name_in_zip(&entry.path)?, options)
                .map_err(zip_failed)?;
            let mut piece = vec![0; 256 * 1024];
            loop {
                if cancel.is_cancelled() {
                    return Err(Problem::Cancelled);
                }
                let long = from.read(&mut piece).map_err(named)?;
                if long == 0 {
                    break;
                }
                zip.write_all(&piece[..long])?;
                done += long as u64;
                on_stage(Stage::Converting((done as f32 / all as f32).min(1.0)));
            }
        }
        zip.finish().map_err(zip_failed)?.flush()?;
        Ok(())
    }

    fn open(&self, entry: &Entry) -> Result<File, Problem> {
        File::open(self.root.join(&entry.path)).map_err(|error| one_of_them(&entry.path, error))
    }

    /// Unpacks the ZIP into an empty folder, and compares that folder with the original: the same
    /// names, no more and no fewer, and the same bytes. That says more than equal sums would.
    fn prove(
        &self,
        list: &PackList,
        packed: &Path,
        scratch: &Path,
        cancel: &Cancel,
    ) -> Result<(), Problem> {
        check_space(scratch, list.bytes())?;
        let failed = |error: ZipError| Problem::CheckFailed(error.to_string());
        let place = tempfile::Builder::new()
            .prefix("quintray-unpacked-")
            .tempdir_in(scratch)?;
        let mut zip = ZipArchive::new(BufReader::new(File::open(packed)?)).map_err(failed)?;
        for i in 0..zip.len() {
            if cancel.is_cancelled() {
                return Err(Problem::Cancelled);
            }
            let mut file = zip.by_index(i).map_err(failed)?;
            let to = place
                .path()
                .join(path_in_zip(file.name().map_err(failed)?.as_ref())?);
            if let Some(folder) = to.parent() {
                fs::create_dir_all(folder)?;
            }
            io::copy(&mut file, &mut File::create_new(to)?)
                .map_err(|error| Problem::CheckFailed(error.to_string()))?;
        }
        let mut unpacked = BTreeSet::new();
        files_in(place.path(), Path::new(""), &mut unpacked)?;
        let hoped: BTreeSet<PathBuf> = list.packed().map(|entry| entry.path.clone()).collect();
        if let Some(name) = unpacked.symmetric_difference(&hoped).next() {
            return Err(Problem::CheckFailed(format!(
                "{} is not in both",
                name.display()
            )));
        }
        for entry in list.packed() {
            if cancel.is_cancelled() {
                return Err(Problem::Cancelled);
            }
            let new = File::open(place.path().join(&entry.path))?;
            if !same(self.open(entry)?, new).map_err(|error| one_of_them(&entry.path, error))? {
                return Err(Problem::ChangedMeanwhile(entry.path.display().to_string()));
            }
        }
        Ok(())
    }
}

/// Reads both to the end, side by side.
fn same(a: File, b: File) -> io::Result<bool> {
    if a.metadata()?.len() != b.metadata()?.len() {
        return Ok(false);
    }
    let (mut a, mut b) = (BufReader::new(a), BufReader::new(b));
    let (mut left, mut right) = (vec![0; 64 * 1024], vec![0; 64 * 1024]);
    loop {
        let long = a.read(&mut left)?;
        if long == 0 {
            return Ok(true);
        }
        b.read_exact(&mut right[..long])?;
        if left[..long] != right[..long] {
            return Ok(false);
        }
    }
}

fn files_in(root: &Path, inside: &Path, all: &mut BTreeSet<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(root.join(inside))? {
        let entry = entry?;
        let path = inside.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            files_in(root, &path, all)?;
        } else {
            all.insert(path);
        }
    }
    Ok(())
}

/// A ZIP has forward slashes on every system.
fn name_in_zip(path: &Path) -> Result<String, Problem> {
    let mut parts = Vec::new();
    for part in path.components() {
        let Component::Normal(name) = part else {
            return Err(Problem::CheckFailed(format!(
                "{} is no plain path",
                path.display()
            )));
        };
        parts.push(name.to_str().ok_or(Problem::Unsupported(
            "The name of a file in this folder has broken letters. Rename it first.",
        ))?);
    }
    Ok(parts.join("/"))
}

/// The way back. The library has the same, but that also refuses `aux.c`, a name from Linux which
/// Windows takes today.
fn path_in_zip(name: &str) -> Result<PathBuf, Problem> {
    let path = PathBuf::from(name);
    let is_inside = path
        .components()
        .all(|part| matches!(part, Component::Normal(_)));
    if !is_inside || name.contains(['\\', ':']) {
        return Err(Problem::CheckFailed(format!("{name} leads outside")));
    }
    Ok(path)
}

fn zip_failed(error: ZipError) -> Problem {
    match error {
        ZipError::Io(error) => Problem::Windows(error),
        other => Problem::CheckFailed(other.to_string()),
    }
}

/// The three largest files, for somebody who has to make room.
fn largest(list: &PackList) -> String {
    let mut all: Vec<&Entry> = list.packed().collect();
    all.sort_by_key(|entry| std::cmp::Reverse(entry.bytes));
    let names = all.iter().take(3).map(|entry| {
        let name = entry.path.file_name().unwrap_or_default().to_string_lossy();
        format!("{name} ({})", size(entry.bytes))
    });
    names.collect::<Vec<_>>().join(", ")
}

// ---- the name ----

/// Fills a pattern such as `{id}_{course}_{task}`. Says what is missing in words for the person.
pub fn fill(pattern: &str, value: &dyn Fn(&str) -> Option<String>) -> Result<String, NameError> {
    let mut name = String::new();
    let mut rest = pattern;
    while let Some(start) = rest.find('{') {
        let (before, after) = rest.split_at(start);
        name += before;
        let end = after.find('}').ok_or(NameError::Open)?;
        let word = &after[1..end];
        if !WORDS.contains(&word) {
            return Err(NameError::Unknown(word.to_owned()));
        }
        let value = value(word)
            .map(|text| tidy(&text))
            .filter(|text| !text.is_empty());
        name += &value.ok_or_else(|| NameError::Missing(word.to_owned()))?;
        rest = &after[end + 1..];
    }
    let name = tidy(&(name + rest));
    if name.is_empty() {
        return Err(NameError::Empty);
    }
    // Windows keeps these names for devices, with every ending.
    let device = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_uppercase();
    let numbered = |start: &str| {
        device
            .strip_prefix(start)
            .is_some_and(|n| n.len() == 1 && n.chars().all(|c| c.is_ascii_digit()))
    };
    if ["CON", "PRN", "AUX", "NUL"].contains(&device.as_str()) || numbered("COM") || numbered("LPT")
    {
        return Err(NameError::Device(name));
    }
    Ok(name)
}

/// What a pattern may ask for.
pub const WORDS: [&str; 5] = ["id", "course", "task", "name", "date"];

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NameError {
    #[error("The name still needs your {0}.")]
    Missing(String),
    #[error("The pattern has {{{0}}} in it, and Quintray does not know what that is.")]
    Unknown(String),
    #[error("In the pattern, a {{ is never closed.")]
    Open,
    #[error("The name is empty.")]
    Empty,
    #[error("Windows does not allow the name {0}.")]
    Device(String),
}

/// Windows does not allow these letters in a name, nor a dot or a space at its end.
fn tidy(text: &str) -> String {
    let allowed = |c: char| !c.is_control() && !r#"<>:"/\|?*"#.contains(c);
    let text: String = text
        .chars()
        .map(|c| if allowed(c) { c } else { '-' })
        .collect();
    text.trim().trim_end_matches(['.', ' ']).to_owned()
}
