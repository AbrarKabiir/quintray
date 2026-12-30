//! Saving without ever touching a file that is already there.
//!
//! A job writes to `<name>.partial`. Only when its check has passed is that renamed to its real name.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

use crate::sys;

/// Why a file could not be saved, in words for the person.
#[derive(Debug, thiserror::Error)]
pub enum SaveError {
    #[error("Quintray may not save in {}.", .0.display())]
    NotAllowed(PathBuf),
    #[error("The folder {} is not there any more.", .0.display())]
    NoFolder(PathBuf),
    #[error("There is not enough room on the drive. This needs about {}, and {} is free.", size(*.needed), size(*.free))]
    NoSpace { needed: u64, free: u64 },
    #[error("The drive is full.")]
    Full,
    #[error("The file could not be saved: {}", in_words(.0))]
    Other(io::Error),
}

impl SaveError {
    pub fn from_io(error: io::Error, folder: &Path) -> Self {
        match error.kind() {
            io::ErrorKind::PermissionDenied => SaveError::NotAllowed(folder.to_owned()),
            io::ErrorKind::NotFound => SaveError::NoFolder(folder.to_owned()),
            io::ErrorKind::StorageFull => SaveError::Full,
            _ => SaveError::Other(error),
        }
    }
}

/// What Windows says about an error, without the number that the standard library adds.
pub(crate) fn in_words(error: &io::Error) -> String {
    let text = error.to_string();
    let words = text.split(" (os error").next().unwrap_or_default().trim();
    format!("{}.", words.trim_end_matches('.'))
}

/// A size as people read it: "812 MB".
pub fn size(bytes: u64) -> String {
    const UNITS: [(u64, &str); 3] = [(1_000_000_000, "GB"), (1_000_000, "MB"), (1_000, "KB")];
    for (unit, name) in UNITS {
        if bytes >= unit {
            let tenths = (bytes * 10 / unit) as f64 / 10.0;
            return if tenths < 100.0 {
                format!("{tenths} {name}")
            } else {
                format!("{} {name}", bytes / unit)
            };
        }
    }
    format!("{bytes} bytes")
}

/// Says no before the work starts, instead of failing at 90%.
pub fn check_space(folder: &Path, needed: u64) -> Result<(), SaveError> {
    let free = sys::free_space(folder).map_err(|e| SaveError::from_io(e, folder))?;
    if free < needed {
        return Err(SaveError::NoSpace { needed, free });
    }
    Ok(())
}

/// A file that is being made. Dropping it before `finish` removes it.
#[derive(Debug)]
pub struct Output {
    folder: PathBuf,
    stem: String,
    extension: &'static str,
    number: u32,
    partial: PathBuf,
    finished: bool,
}

impl Output {
    /// Takes a free name and creates the empty `.partial` file, so no other job can take it too.
    pub fn new(folder: &Path, stem: &str, extension: &'static str) -> Result<Self, SaveError> {
        Output::announced(folder, stem, extension, &mut |_| {})
    }

    /// The same, and `before` hears each name just before the file is made.
    pub fn announced(
        folder: &Path,
        stem: &str,
        extension: &'static str,
        before: &mut dyn FnMut(&Path),
    ) -> Result<Self, SaveError> {
        let mut output = Output {
            folder: folder.to_owned(),
            stem: shorten(stem, extension),
            extension,
            number: 1,
            partial: PathBuf::new(),
            finished: false,
        };
        loop {
            let partial = output.folder.join(format!("{}{PARTIAL}", output.name()));
            if !exists(&output.folder.join(output.name())) && !exists(&partial) {
                before(&partial);
                match File::create_new(&partial) {
                    Ok(_) => {
                        output.partial = partial;
                        return Ok(output);
                    }
                    Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
                    Err(e) => {
                        output.finished = true; // there is nothing to remove
                        return Err(SaveError::from_io(e, folder));
                    }
                }
            }
            output.number += 1;
        }
    }

    /// Where the engine writes.
    pub fn partial(&self) -> &Path {
        &self.partial
    }

    /// Gives the file its real name. If that was taken in the meantime, it gets the next number.
    pub fn finish(mut self) -> Result<PathBuf, SaveError> {
        let failed = |e| SaveError::from_io(e, &self.folder);
        // Everything has to be on the drive before the name says that the file is complete.
        File::options()
            .write(true)
            .open(&self.partial)
            .and_then(|file| file.sync_all())
            .map_err(failed)?;
        loop {
            let path = self.folder.join(self.name());
            match sys::rename_without_replacing(&self.partial, &path) {
                Ok(()) => {
                    self.finished = true;
                    return Ok(path);
                }
                Err(_) if exists(&path) => self.number += 1,
                Err(e) => return Err(SaveError::from_io(e, &self.folder)),
            }
        }
    }

    fn name(&self) -> String {
        let Output {
            stem, extension, ..
        } = self;
        match self.number {
            1 => format!("{stem}.{extension}"),
            n => format!("{stem} ({n}).{extension}"),
        }
    }
}

impl Drop for Output {
    fn drop(&mut self) {
        if !self.finished {
            // Nothing can be done if this fails. The next start removes leftovers as well.
            let _ = fs::remove_file(&self.partial);
        }
    }
}

pub const PARTIAL: &str = ".partial";

/// A link that leads nowhere is still a taken name.
fn exists(path: &Path) -> bool {
    path.symlink_metadata().is_ok()
}

/// Windows allows 255 UTF-16 units in a name, and ours also needs room for " (999)" and ".partial".
fn shorten(stem: &str, extension: &str) -> String {
    let room = 255 - PARTIAL.len() - ".".len() - extension.len() - " (99999)".len();
    let mut length = 0;
    stem.chars()
        .take_while(|c| {
            length += c.len_utf16();
            length <= room
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn folder() -> tempfile::TempDir {
        tempfile::tempdir().unwrap()
    }

    fn save(output: Output, text: &str) -> PathBuf {
        fs::write(output.partial(), text).unwrap();
        output.finish().unwrap()
    }

    #[test]
    fn it_is_partial_until_it_is_finished() {
        let folder = folder();
        let output = Output::new(folder.path(), "photo", "jpg").unwrap();
        assert_eq!(output.partial(), folder.path().join("photo.jpg.partial"));
        assert!(!folder.path().join("photo.jpg").exists());
        let saved = save(output, "new");
        assert_eq!(saved, folder.path().join("photo.jpg"));
        assert_eq!(fs::read_to_string(saved).unwrap(), "new");
        assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 1);
    }

    #[test]
    fn it_never_replaces_a_file() {
        let folder = folder();
        fs::write(folder.path().join("photo.jpg"), "yours").unwrap();
        fs::write(folder.path().join("photo (2).jpg"), "also yours").unwrap();
        let saved = save(Output::new(folder.path(), "photo", "jpg").unwrap(), "new");
        assert_eq!(saved, folder.path().join("photo (3).jpg"));
        assert_eq!(
            fs::read_to_string(folder.path().join("photo.jpg")).unwrap(),
            "yours"
        );
        assert_eq!(
            fs::read_to_string(folder.path().join("photo (2).jpg")).unwrap(),
            "also yours"
        );
    }

    #[test]
    fn a_file_that_appears_during_the_job_is_not_replaced() {
        let folder = folder();
        let output = Output::new(folder.path(), "photo", "jpg").unwrap();
        fs::write(folder.path().join("photo.jpg"), "yours").unwrap();
        let saved = save(output, "new");
        assert_eq!(saved, folder.path().join("photo (2).jpg"));
        assert_eq!(
            fs::read_to_string(folder.path().join("photo.jpg")).unwrap(),
            "yours"
        );
    }

    #[test]
    fn two_jobs_with_the_same_name_do_not_meet() {
        let folder = folder();
        let a = Output::new(folder.path(), "photo", "jpg").unwrap();
        let b = Output::new(folder.path(), "photo", "jpg").unwrap();
        assert_ne!(a.partial(), b.partial());
        assert_eq!(fs::read_to_string(save(a, "a")).unwrap(), "a");
        assert_eq!(fs::read_to_string(save(b, "b")).unwrap(), "b");
    }

    #[test]
    fn many_jobs_at_once_all_keep_their_file() {
        let folder = folder();
        let saved: Vec<PathBuf> = std::thread::scope(|scope| {
            let jobs: Vec<_> = (0..24)
                .map(|i| {
                    let path = folder.path();
                    scope.spawn(move || {
                        save(Output::new(path, "photo", "jpg").unwrap(), &i.to_string())
                    })
                })
                .collect();
            jobs.into_iter().map(|job| job.join().unwrap()).collect()
        });
        let texts: std::collections::HashSet<_> = saved
            .iter()
            .map(|p| fs::read_to_string(p).unwrap())
            .collect();
        assert_eq!(texts.len(), 24);
    }

    #[test]
    fn a_job_that_ends_early_leaves_nothing_behind() {
        let folder = folder();
        let output = Output::new(folder.path(), "photo", "jpg").unwrap();
        fs::write(output.partial(), "half").unwrap();
        drop(output);
        assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 0);
    }

    #[test]
    fn odd_names_and_long_paths_work() {
        let folder = folder();
        let mut deep = folder.path().to_path_buf();
        while deep.as_os_str().len() < 300 {
            deep.push("a folder with a rather long name, as people have them");
        }
        fs::create_dir_all(&deep).unwrap();
        for stem in [
            "my photo",
            "ছবি",
            "🏖️ beach",
            "100% %d & 'co' $(x)",
            "a.b.c",
            "-i",
        ] {
            let saved = save(Output::new(&deep, stem, "jpg").unwrap(), "new");
            assert_eq!(saved, deep.join(format!("{stem}.jpg")));
            assert!(saved.exists());
        }
    }

    #[test]
    fn a_name_that_is_too_long_is_shortened() {
        let folder = folder();
        let stem = "ছবি".repeat(80); // 240 letters: fits as a photo, but not with ".partial"
        let saved = save(Output::new(folder.path(), &stem, "webp").unwrap(), "new");
        let name = saved.file_name().unwrap().to_str().unwrap();
        assert!(name.encode_utf16().count() <= 255);
        assert!(name.starts_with("ছবিছবি") && name.ends_with(".webp"));
    }

    #[test]
    fn a_folder_without_permission_says_so() {
        let folder = folder();
        let locked = folder.path().join("locked");
        fs::create_dir(&locked).unwrap();
        // Everyone may read this folder, and nobody may create files in it.
        let rule = |args: &[&str]| {
            assert!(
                std::process::Command::new("icacls")
                    .arg(&locked)
                    .args(args)
                    .output()
                    .unwrap()
                    .status
                    .success()
            );
        };
        rule(&["/deny", "*S-1-1-0:(WD,AD)"]);
        let result = Output::new(&locked, "photo", "jpg");
        rule(&["/remove:d", "*S-1-1-0"]);
        assert!(
            matches!(result, Err(SaveError::NotAllowed(_))),
            "{result:?}"
        );
    }

    #[test]
    fn a_folder_that_is_gone_says_so() {
        let folder = folder();
        let result = Output::new(&folder.path().join("gone"), "photo", "jpg");
        assert!(matches!(result, Err(SaveError::NoFolder(_))), "{result:?}");
    }

    #[test]
    fn a_folder_that_goes_during_the_job_says_so_too() {
        let folder = folder();
        let place = folder.path().join("out");
        fs::create_dir(&place).unwrap();
        let output = Output::new(&place, "photo", "jpg").unwrap();
        let error = sys::rename_without_replacing(&place.join("gone"), &place.join("new"));
        assert_eq!(error.unwrap_err().kind(), io::ErrorKind::NotFound);
        fs::remove_dir_all(&place).unwrap();
        let error = check_space(&place, 1).unwrap_err();
        assert!(matches!(error, SaveError::NoFolder(_)), "{error:?}");
        assert!(matches!(output.finish(), Err(SaveError::NoFolder(_))));
    }

    #[test]
    fn a_rare_error_is_told_without_its_number() {
        // The network path was not found.
        let error = SaveError::Other(io::Error::from_raw_os_error(53));
        let text = error.to_string();
        assert!(text.ends_with('.') && !text.contains("os error"), "{text}");
    }

    #[test]
    fn too_little_space_is_noticed_before_the_work() {
        let folder = folder();
        assert!(check_space(folder.path(), 1000).is_ok());
        let result = check_space(folder.path(), u64::MAX / 2);
        let Err(SaveError::NoSpace { needed, free }) = result else {
            panic!("{result:?}");
        };
        assert!(needed > free && free > 0);
    }
}
