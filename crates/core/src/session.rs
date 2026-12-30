//! One run of Quintray: its own folder for half-done work, and the clean-up after a run that died.

use std::fs::{self, File};
use std::io;
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};
use std::{env, process};

use crate::history::History;

/// Lives as long as the program. The open lock file tells other copies of Quintray that this one
/// is alive. Windows closes it when the program ends, for any reason.
#[derive(Debug)]
pub struct Session {
    history: Arc<History>,
    scratch: PathBuf,
    lock: Mutex<Option<File>>,
    lock_path: PathBuf,
}

/// Where the history and the settings are kept.
pub fn data_folder() -> PathBuf {
    env::var_os("QUINTRAY_DATA_DIR")
        .map(PathBuf::from)
        .or_else(usual_data_folder)
        .unwrap_or_else(|| env::temp_dir().join("Quintray"))
}

fn usual_data_folder() -> Option<PathBuf> {
    Some(Path::new(&env::var_os("LOCALAPPDATA")?).join("app.quintray.desktop"))
}

impl Session {
    /// Starts a run, and tidies up after every earlier one that did not end by itself.
    pub fn start(data: &Path) -> io::Result<Self> {
        let sessions = data.join("sessions");
        fs::create_dir_all(&sessions)?;
        let name = new_name();
        let lock_path = sessions.join(format!("{name}.lock"));
        let lock = Mutex::new(Some(hold(&lock_path, true)?));
        let scratch = sessions.join(&name);
        fs::create_dir(&scratch)?;
        let history = History::open(&data.join("history.db"), &name)?;
        clean_up(&sessions, &history);
        Ok(Session {
            history: Arc::new(history),
            scratch,
            lock,
            lock_path,
        })
    }

    /// The same, but never fails. Without a place for data, this run is not remembered.
    pub fn start_somehow(data: &Path) -> Self {
        Session::start(data).unwrap_or_else(|_| {
            let scratch = env::temp_dir().join(format!("quintray-{}", new_name()));
            // If even this fails, each job says so.
            let _ = fs::create_dir_all(&scratch);
            Session {
                history: Arc::new(History::in_memory()),
                scratch,
                lock: Mutex::default(),
                lock_path: PathBuf::new(),
            }
        })
    }

    pub fn history(&self) -> Arc<History> {
        Arc::clone(&self.history)
    }

    /// Removes what is of no use after this run. The jobs have to be over before.
    pub fn end(&self) {
        // The next start does what fails here.
        let _ = fs::remove_dir_all(&self.scratch);
        let mut lock = self.lock.lock().unwrap_or_else(PoisonError::into_inner);
        if lock.take().is_some() {
            let _ = fs::remove_file(&self.lock_path);
        }
    }

    /// A folder for things that are of no use after a job.
    pub fn scratch(&self) -> &Path {
        &self.scratch
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.end();
    }
}

fn new_name() -> String {
    let time = SystemTime::now().duration_since(UNIX_EPOCH);
    format!("{}-{}", process::id(), time.unwrap_or_default().as_nanos())
}

/// Opens a file that nobody else can open at the same time. That makes it a lock.
fn hold(path: &Path, new: bool) -> io::Result<File> {
    File::options()
        .write(true)
        .create_new(new)
        .share_mode(0)
        .open(path)
}

fn clean_up(sessions: &Path, history: &History) {
    let is_alive = |name: &str| {
        let lock = sessions.join(format!("{name}.lock"));
        lock.exists() && hold(&lock, false).is_err()
    };
    for name in history.unfinished_sessions() {
        if !is_alive(&name) {
            history.recover(&name);
        }
    }
    let locks = fs::read_dir(sessions).into_iter().flatten().flatten();
    for lock in locks.map(|entry| entry.path()) {
        let Some(name) = lock.file_stem().and_then(|n| n.to_str()) else {
            continue;
        };
        if lock.extension().is_some_and(|e| e == "lock") && !is_alive(name) {
            let _ = fs::remove_dir_all(sessions.join(name));
            let _ = fs::remove_file(&lock);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The installer puts the program into `%LOCALAPPDATA%\Quintray`, and the uninstaller offers to
    /// delete the folder with this identifier. So the data belongs there, and nowhere else.
    #[test]
    fn the_data_has_the_folder_that_the_uninstaller_knows() {
        let config = include_str!("../../../apps/desktop/src-tauri/tauri.conf.json");
        let folder = usual_data_folder().unwrap();
        let name = folder.file_name().unwrap().to_str().unwrap();
        assert!(
            config.contains(&format!(r#""identifier": "{name}""#)),
            "{name}"
        );
    }
}
