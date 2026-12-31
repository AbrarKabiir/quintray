//! Saving without ever touching a file that is already there.
//!
//! A job writes to `<name>.partial`. Only when its check has passed is that renamed to its real name.
//! A job that makes many files does the same with one new folder, so they appear all at once.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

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

/// A file, or a folder with files, that is being made. Dropping it before `finish` removes it.
#[derive(Debug)]
pub struct Output {
    folder: PathBuf,
    stem: String,
    /// `None` for a folder.
    extension: Option<&'static str>,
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
        Output::take_name(folder, stem, Some(extension), before)
    }

    /// The same for a folder with this name. Only files may be put into it, no other folders.
    pub fn announced_folder(
        folder: &Path,
        name: &str,
        before: &mut dyn FnMut(&Path),
    ) -> Result<Self, SaveError> {
        Output::take_name(folder, name, None, before)
    }

    fn take_name(
        folder: &Path,
        stem: &str,
        extension: Option<&'static str>,
        before: &mut dyn FnMut(&Path),
    ) -> Result<Self, SaveError> {
        let mut output = Output {
            folder: folder.to_owned(),
            stem: shorten(stem, extension.map_or(0, |e| e.len() + 1)),
            extension,
            number: 1,
            partial: PathBuf::new(),
            finished: false,
        };
        loop {
            let partial = output.folder.join(format!("{}{PARTIAL}", output.name()));
            if !exists(&output.folder.join(output.name())) && !exists(&partial) {
                before(&partial);
                let made = match extension {
                    Some(_) => File::create_new(&partial).map(drop),
                    None => fs::create_dir(&partial),
                };
                match made {
                    Ok(()) => {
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

    /// Where the engine writes: into this file, or files into this folder.
    pub fn partial(&self) -> &Path {
        &self.partial
    }

    /// Gives the file its real name. If that was taken in the meantime, it gets the next number.
    pub fn finish(mut self) -> Result<PathBuf, SaveError> {
        let failed = |e| SaveError::from_io(e, &self.folder);
        // Everything has to be on the drive before the name says that the file is complete.
        let on_drive = |path: &Path| File::options().write(true).open(path)?.sync_all();
        if self.extension.is_some() {
            on_drive(&self.partial).map_err(failed)?;
        } else {
            for file in fs::read_dir(&self.partial).map_err(failed)? {
                on_drive(&file.map_err(failed)?.path()).map_err(failed)?;
            }
        }
        let mut tries = 0;
        loop {
            let path = self.folder.join(self.name());
            match sys::rename_without_replacing(&self.partial, &path) {
                Ok(()) => {
                    self.finished = true;
                    return Ok(path);
                }
                Err(_) if exists(&path) => self.number += 1,
                // Windows does not rename a folder while a virus scanner reads a file in it.
                Err(e)
                    if self.extension.is_none()
                        && e.kind() == io::ErrorKind::PermissionDenied
                        && tries < 40 =>
                {
                    tries += 1;
                    thread::sleep(Duration::from_millis(50));
                }
                Err(e) => return Err(SaveError::from_io(e, &self.folder)),
            }
        }
    }

    fn name(&self) -> String {
        let number = match self.number {
            1 => String::new(),
            n => format!(" ({n})"),
        };
        let extension = self.extension.map(|e| format!(".{e}"));
        format!("{}{number}{}", self.stem, extension.unwrap_or_default())
    }
}

impl Drop for Output {
    fn drop(&mut self) {
        if !self.finished {
            remove(&self.partial, |_| true);
        }
    }
}

pub const PARTIAL: &str = ".partial";

/// Removes what a job has left: a file, or a folder and the files in it that are `ours`. A folder
/// inside that folder is never ours, so it stays with everything in it.
///
/// A virus scanner may be reading one of them, so this waits up to two seconds for it.
pub(crate) fn remove(partial: &Path, ours: impl Fn(&Path) -> bool) {
    let end = Instant::now() + Duration::from_secs(2);
    if !partial.is_dir() {
        when_nobody_reads(end, || fs::remove_file(partial));
        return;
    }
    let mut stays = false;
    for file in fs::read_dir(partial).into_iter().flatten().flatten() {
        let file = file.path();
        if file.is_dir() || !ours(&file) {
            stays = true;
        } else {
            when_nobody_reads(end, || fs::remove_file(&file));
        }
    }
    if !stays {
        // Only works on an empty folder.
        when_nobody_reads(end, || fs::remove_dir(partial));
    }
}

/// Tries again as long as the reason is that another program has it open.
fn when_nobody_reads(end: Instant, remove: impl Fn() -> io::Result<()>) {
    const OPEN_ELSEWHERE: i32 = 32;
    while let Err(e) = remove() {
        let may_pass = e.raw_os_error() == Some(OPEN_ELSEWHERE)
            || matches!(
                e.kind(),
                io::ErrorKind::PermissionDenied | io::ErrorKind::DirectoryNotEmpty
            );
        if !may_pass || Instant::now() >= end {
            return;
        }
        thread::sleep(Duration::from_millis(50));
    }
}

/// A link that leads nowhere is still a taken name.
fn exists(path: &Path) -> bool {
    path.symlink_metadata().is_ok()
}

/// Windows allows 255 UTF-16 units in a name. `end` of them come after this one, and ours also needs
/// room for " (999)" and ".partial".
pub(crate) fn shorten(stem: &str, end: usize) -> String {
    let room = 255_usize.saturating_sub(PARTIAL.len() + end + " (99999)".len());
    let mut length = 0;
    // A name is only a name, and never a way into another folder.
    let no_way = |c| if r"\/:".contains(c) { '-' } else { c };
    stem.chars()
        .map(no_way)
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

    #[test]
    fn a_folder_of_files_appears_at_once_and_never_replaces_another() {
        let folder = folder();
        fs::create_dir(folder.path().join("Pages")).unwrap();
        fs::write(folder.path().join("Pages").join("1.pdf"), "yours").unwrap();
        let output = Output::announced_folder(folder.path(), "Pages", &mut |_| {}).unwrap();
        assert_eq!(output.partial(), folder.path().join("Pages (2).partial"));
        fs::write(output.partial().join("1.pdf"), "new").unwrap();
        assert!(!folder.path().join("Pages (2)").exists());
        let saved = output.finish().unwrap();
        assert_eq!(saved, folder.path().join("Pages (2)"));
        assert_eq!(fs::read_to_string(saved.join("1.pdf")).unwrap(), "new");
        let yours = folder.path().join("Pages").join("1.pdf");
        assert_eq!(fs::read_to_string(yours).unwrap(), "yours");
        assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 2);
    }

    #[test]
    fn a_folder_that_is_not_finished_leaves_nothing_behind() {
        let folder = folder();
        let output = Output::announced_folder(folder.path(), "Pages", &mut |_| {}).unwrap();
        fs::write(output.partial().join("1.pdf"), "half").unwrap();
        drop(output);
        assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 0);
    }

    #[test]
    fn a_folder_waits_for_a_program_that_reads_a_new_file() {
        let folder = folder();
        let output = Output::announced_folder(folder.path(), "Pages", &mut |_| {}).unwrap();
        let file = output.partial().join("1.pdf");
        fs::write(&file, "new").unwrap();
        let reader = File::open(&file).unwrap();
        let read = thread::spawn(move || {
            thread::sleep(Duration::from_millis(300));
            drop(reader);
        });
        assert_eq!(output.finish().unwrap(), folder.path().join("Pages"));
        read.join().unwrap();
    }

    /// A virus scanner or the search of Windows often opens a file that has just been made.
    #[test]
    fn what_is_left_goes_as_soon_as_nobody_reads_it() {
        use std::os::windows::fs::OpenOptionsExt;
        const OTHERS_MAY_READ: u32 = 1;
        let folder = folder();
        let place = Output::announced_folder(folder.path(), "Pages", &mut |_| {}).unwrap();
        let file = Output::announced(folder.path(), "photo", "jpg", &mut |_| {}).unwrap();
        let inside = place.partial().join("1.pdf");
        fs::write(&inside, "half").unwrap();
        let readers = [inside.as_path(), file.partial()].map(|path| {
            let mut how = File::options();
            how.read(true)
                .share_mode(OTHERS_MAY_READ)
                .open(path)
                .unwrap()
        });
        let read = thread::spawn(move || {
            thread::sleep(Duration::from_millis(300));
            drop(readers);
        });
        drop(place);
        drop(file);
        assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 0);
        read.join().unwrap();
    }

    #[test]
    fn nobody_waits_for_a_folder_that_has_to_stay() {
        let folder = folder();
        let output = Output::announced_folder(folder.path(), "Pages", &mut |_| {}).unwrap();
        let theirs = output.partial().join("theirs");
        fs::create_dir(&theirs).unwrap();
        let start = Instant::now();
        drop(output);
        assert!(theirs.is_dir());
        assert!(start.elapsed() < Duration::from_millis(500));
    }
}
