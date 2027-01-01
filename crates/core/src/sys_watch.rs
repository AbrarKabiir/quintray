//! Windows tells what changes in a folder. While nothing changes, that costs nothing: the thread
//! sleeps until Windows wakes it.
#![allow(unsafe_code)]

use std::collections::HashMap;
use std::ffi::{OsString, c_void};
use std::io;
use std::os::windows::ffi::OsStringExt as _;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::{Path, PathBuf};
use std::ptr;
use std::sync::Arc;
use std::time::Duration;

use windows::Win32::Foundation::{
    ERROR_NOTIFY_ENUM_DIR, HANDLE, INVALID_HANDLE_VALUE, WAIT_TIMEOUT,
};
use windows::Win32::Storage::FileSystem::{
    BusTypeUsb, CreateFileW, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OVERLAPPED,
    FILE_FLAGS_AND_ATTRIBUTES, FILE_LIST_DIRECTORY, FILE_NOTIFY_CHANGE_ATTRIBUTES,
    FILE_NOTIFY_CHANGE_DIR_NAME, FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE,
    FILE_NOTIFY_CHANGE_SIZE, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, GetDriveTypeW,
    GetVolumePathNameW, OPEN_EXISTING, ReadDirectoryChangesW,
};
use windows::Win32::System::IO::{
    CancelIoEx, CreateIoCompletionPort, DeviceIoControl, GetQueuedCompletionStatus, OVERLAPPED,
    PostQueuedCompletionStatus,
};
use windows::Win32::System::Ioctl::{
    IOCTL_STORAGE_QUERY_PROPERTY, STORAGE_DEVICE_DESCRIPTOR, STORAGE_PROPERTY_QUERY,
};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::core::HSTRING;

use crate::sys::{as_io, long};

/// Room for the names that change while nobody listens, in units of 4 bytes. With more than 64 KB,
/// Windows refuses to watch folders on other PCs.
const ROOM: usize = 16 * 1024;

/// What has happened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// These paths, inside the folder with this number.
    Changed(i64, Vec<PathBuf>),
    /// So much has changed at once that Windows did not keep the names.
    ChangedMuch(i64),
    /// The folder itself is gone. It is not watched any more.
    Gone(i64),
    /// Somebody has called `wake`.
    Woken,
    /// The time is over.
    Nothing,
}

/// All folders that are watched. One thread waits for all of them.
#[derive(Debug)]
pub struct Watcher {
    port: Arc<OwnedHandle>,
    folders: HashMap<usize, Box<Watched>>,
    /// Windows may still write into these, until it says that it has stopped.
    ending: HashMap<usize, Box<Watched>>,
    last_key: usize,
}

/// Windows holds two addresses inside of this while it watches, so it always stays in its `Box`.
#[repr(C)]
struct Watched {
    overlapped: OVERLAPPED,
    names: [u32; ROOM],
    handle: OwnedHandle,
    id: i64,
}

impl std::fmt::Debug for Watched {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Watched")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

// SAFETY: the pointers in `OVERLAPPED` are only used by Windows, and no part belongs to one thread.
unsafe impl Send for Watched {}

/// Wakes the thread that waits. Every thread may have one.
#[derive(Debug, Clone)]
pub struct Waker(Arc<OwnedHandle>);

impl Waker {
    pub fn wake(&self) {
        // SAFETY: the port lives as long as this. A key of 0 is never a folder.
        let _ = unsafe { PostQueuedCompletionStatus(HANDLE(self.0.as_raw_handle()), 0, 0, None) };
    }
}

impl Watcher {
    pub fn new() -> io::Result<Self> {
        // SAFETY: makes a new port, which belongs to nobody else.
        let port =
            unsafe { CreateIoCompletionPort(INVALID_HANDLE_VALUE, None, 0, 1) }.map_err(as_io)?;
        // SAFETY: the handle was made in the line above.
        let port = unsafe { OwnedHandle::from_raw_handle(port.0) };
        Ok(Watcher {
            port: Arc::new(port),
            folders: HashMap::new(),
            ending: HashMap::new(),
            last_key: 0,
        })
    }

    pub fn waker(&self) -> Waker {
        Waker(Arc::clone(&self.port))
    }

    /// The numbers of the folders that are watched.
    pub fn ids(&self) -> Vec<i64> {
        self.folders.values().map(|folder| folder.id).collect()
    }

    /// Watches a folder with everything in it. It can still be renamed or deleted.
    pub fn watch(&mut self, id: i64, folder: &Path) -> io::Result<()> {
        // SAFETY: the name lives until the call is over.
        let handle = unsafe {
            CreateFileW(
                &long(folder)?,
                FILE_LIST_DIRECTORY.0,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                None,
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OVERLAPPED,
                None,
            )
        }
        .map_err(as_io)?;
        // SAFETY: the handle was made in the line above.
        let handle = unsafe { OwnedHandle::from_raw_handle(handle.0) };
        self.last_key += 1;
        let key = self.last_key;
        let raw = HANDLE(handle.as_raw_handle());
        // SAFETY: both handles are open.
        unsafe { CreateIoCompletionPort(raw, Some(HANDLE(self.port.as_raw_handle())), key, 0) }
            .map_err(as_io)?;
        let mut watched = Box::new(Watched {
            overlapped: OVERLAPPED::default(),
            names: [0; ROOM],
            handle,
            id,
        });
        watched.listen()?;
        self.folders.insert(key, watched);
        Ok(())
    }

    pub fn unwatch(&mut self, id: i64) {
        let keys: Vec<usize> = self
            .folders
            .iter()
            .filter(|(_, folder)| folder.id == id)
            .map(|(key, _)| *key)
            .collect();
        for key in keys {
            if let Some(folder) = self.folders.remove(&key) {
                folder.stop();
                self.ending.insert(key, folder);
            }
        }
    }

    /// Sleeps until something happens. `None` waits for ever.
    pub fn wait(&mut self, longest: Option<Duration>) -> io::Result<Event> {
        let longest = longest.map_or(u32::MAX, |time| {
            u32::try_from(time.as_millis()).unwrap_or(u32::MAX - 1)
        });
        loop {
            let Some((key, result)) = self.next(longest)? else {
                return Ok(Event::Nothing);
            };
            if key == 0 {
                return Ok(Event::Woken);
            }
            if self.ending.remove(&key).is_some() {
                // Now nobody writes into it any more, and it is gone.
                continue;
            }
            let Some(folder) = self.folders.get_mut(&key) else {
                continue;
            };
            let id = folder.id;
            let event = match result {
                Ok(0) => Event::ChangedMuch(id),
                Ok(bytes) => Event::Changed(id, folder.paths(bytes)),
                Err(error)
                    if error.raw_os_error() == Some(ERROR_NOTIFY_ENUM_DIR.0.cast_signed()) =>
                {
                    Event::ChangedMuch(id)
                }
                Err(_) => Event::Gone(id),
            };
            // The names are copied, so Windows may write new ones.
            if event == Event::Gone(id) || folder.listen().is_err() {
                self.folders.remove(&key);
                return Ok(Event::Gone(id));
            }
            return Ok(event);
        }
    }

    /// The next message: from which folder, and how many bytes of names there are.
    fn next(&self, longest: u32) -> io::Result<Option<(usize, io::Result<usize>)>> {
        let (mut bytes, mut key) = (0, 0);
        let mut overlapped = ptr::null_mut();
        // SAFETY: all three places live until the call is over.
        let said = unsafe {
            GetQueuedCompletionStatus(
                HANDLE(self.port.as_raw_handle()),
                &raw mut bytes,
                &raw mut key,
                &raw mut overlapped,
                longest,
            )
        };
        match said {
            Ok(()) => Ok(Some((key, Ok(bytes as usize)))),
            // A folder has trouble, and not the port.
            Err(error) if !overlapped.is_null() => Ok(Some((key, Err(as_io(error))))),
            Err(error) => {
                let error = as_io(error);
                if error.raw_os_error() == Some(WAIT_TIMEOUT.0.cast_signed()) {
                    Ok(None)
                } else {
                    Err(error)
                }
            }
        }
    }
}

impl Watched {
    /// Asks for the next names. Windows answers through the port.
    fn listen(&mut self) -> io::Result<()> {
        self.overlapped = OVERLAPPED::default();
        // SAFETY: this lives in a `Box` and is only dropped after Windows has said that it is done.
        unsafe {
            ReadDirectoryChangesW(
                HANDLE(self.handle.as_raw_handle()),
                self.names.as_mut_ptr().cast(),
                size_of_val(&self.names) as u32,
                true,
                FILE_NOTIFY_CHANGE_FILE_NAME
                    | FILE_NOTIFY_CHANGE_DIR_NAME
                    | FILE_NOTIFY_CHANGE_ATTRIBUTES
                    | FILE_NOTIFY_CHANGE_LAST_WRITE
                    | FILE_NOTIFY_CHANGE_SIZE,
                None,
                Some(&raw mut self.overlapped),
                None,
            )
        }
        .map_err(as_io)
    }

    fn stop(&self) {
        // SAFETY: the handle is open.
        let _ = unsafe { CancelIoEx(HANDLE(self.handle.as_raw_handle()), None) };
    }

    /// A row of entries. Each has the way to the next one, what happened, the length and the name.
    fn paths(&self, bytes: usize) -> Vec<PathBuf> {
        let known = &self.names[..bytes.div_ceil(4).min(ROOM)];
        let mut paths = Vec::new();
        let mut at = 0;
        while let Some(&[next, _, long, ..]) = known.get(at..) {
            let long = long as usize;
            let name = known
                .get(at + 3..at + 3 + long.div_ceil(4))
                .unwrap_or_default();
            // Two letters of Windows lie in one number.
            let letters: Vec<u16> = name
                .iter()
                .flat_map(|two| [*two as u16, (*two >> 16) as u16])
                .take(long / 2)
                .collect();
            paths.push(OsString::from_wide(&letters).into());
            if next == 0 {
                break;
            }
            at += next as usize / 4;
        }
        paths
    }
}

impl Drop for Watcher {
    fn drop(&mut self) {
        for folder in self.folders.values() {
            folder.stop();
        }
        self.ending.extend(self.folders.drain());
        while !self.ending.is_empty() {
            match self.next(5_000) {
                Ok(Some((key, _))) => drop(self.ending.remove(&key)),
                _ => break,
            }
        }
        // Windows did not answer. Memory that it may still write into is never given back.
        for (_, folder) in self.ending.drain() {
            std::mem::forget(folder);
        }
    }
}

/// Is this folder on a drive that stays in the PC? An open folder would keep Windows from letting go
/// of a stick, and a folder on another PC may not tell of its changes.
pub fn is_on_own_drive(folder: &Path) -> bool {
    const FIXED: u32 = 3;
    let mut volume = [0_u16; 512];
    let Ok(path) = long(folder) else {
        return false;
    };
    // SAFETY: the function gets the length of the place together with it.
    if unsafe { GetVolumePathNameW(&path, &mut volume) }.is_err() {
        return false;
    }
    let end = volume.iter().position(|c| *c == 0).unwrap_or(0);
    let volume = HSTRING::from_wide(&volume[..end]);
    // SAFETY: the name ends with a zero and lives until the call is over.
    let is_fixed = unsafe { GetDriveTypeW(&volume) } == FIXED;
    is_fixed && !is_usb(&volume)
}

/// A large USB drive says of itself that it is fixed.
fn is_usb(volume: &HSTRING) -> bool {
    let name = volume.to_string_lossy();
    // "C:\" is its first folder, and "\\.\C:" is the drive.
    let letter = name.trim_start_matches(r"\\?\").trim_end_matches('\\');
    let drive = HSTRING::from(format!(r"\\.\{letter}"));
    // SAFETY: without any right, this only opens the drive to ask about it.
    let Ok(handle) = (unsafe {
        CreateFileW(
            &drive,
            0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_FLAGS_AND_ATTRIBUTES(0),
            None,
        )
    }) else {
        return false;
    };
    // SAFETY: the handle was made in the line above.
    let handle = unsafe { OwnedHandle::from_raw_handle(handle.0) };
    let question = STORAGE_PROPERTY_QUERY::default();
    let mut answer = [0_u64; 128];
    // SAFETY: both places live until the call is over, and their sizes are right.
    let said = unsafe {
        DeviceIoControl(
            HANDLE(handle.as_raw_handle()),
            IOCTL_STORAGE_QUERY_PROPERTY,
            Some((&raw const question).cast::<c_void>()),
            size_of_val(&question) as u32,
            Some(answer.as_mut_ptr().cast()),
            size_of_val(&answer) as u32,
            None,
            None,
        )
    };
    // SAFETY: the place is larger than the answer, and it lies on a border of 8 bytes.
    let about = unsafe { &*answer.as_ptr().cast::<STORAGE_DEVICE_DESCRIPTOR>() };
    said.is_ok() && about.BusType == BusTypeUsb
}

/// Does the PC run on its battery? One without a battery never does.
pub fn on_battery() -> bool {
    const BATTERY: u8 = 0;
    let mut status = SYSTEM_POWER_STATUS::default();
    // SAFETY: the place lives until the call is over.
    unsafe { GetSystemPowerStatus(&raw mut status) }.is_ok() && status.ACLineStatus == BATTERY
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use std::fs;
    use std::thread;
    use std::time::Instant;

    use super::*;

    fn all(watcher: &mut Watcher) -> HashSet<(i64, PathBuf)> {
        let mut seen = HashSet::new();
        loop {
            match watcher.wait(Some(Duration::from_millis(500))).unwrap() {
                Event::Changed(id, paths) => seen.extend(paths.into_iter().map(|path| (id, path))),
                Event::Nothing => return seen,
                other => panic!("{other:?}"),
            }
        }
    }

    #[test]
    fn it_names_what_changes_in_each_folder() {
        let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        fs::create_dir(a.path().join("deep")).unwrap();
        let mut watcher = Watcher::new().unwrap();
        watcher.watch(1, a.path()).unwrap();
        watcher.watch(2, b.path()).unwrap();
        assert_eq!(
            watcher.wait(Some(Duration::from_millis(50))).unwrap(),
            Event::Nothing
        );
        fs::write(a.path().join("deep/আমার নোট.txt"), "x").unwrap();
        fs::write(b.path().join("odd"), "x").unwrap();
        let seen = all(&mut watcher);
        assert!(seen.contains(&(1, r"deep\আমার নোট.txt".into())), "{seen:?}");
        assert!(seen.contains(&(2, "odd".into())), "{seen:?}");

        watcher.unwatch(2);
        fs::write(b.path().join("later"), "x").unwrap();
        fs::remove_file(a.path().join("deep/আমার নোট.txt")).unwrap();
        let seen = all(&mut watcher);
        assert!(
            !seen.is_empty() && seen.iter().all(|(id, _)| *id == 1),
            "{seen:?}"
        );
    }

    #[test]
    fn a_flood_of_changes_is_still_noticed() {
        let folder = tempfile::tempdir().unwrap();
        let mut watcher = Watcher::new().unwrap();
        watcher.watch(1, folder.path()).unwrap();
        let long = "n".repeat(200);
        for i in 0..2000 {
            fs::write(folder.path().join(format!("{long}{i}")), "x").unwrap();
        }
        let mut much = false;
        while let event @ (Event::Changed(..) | Event::ChangedMuch(_)) =
            watcher.wait(Some(Duration::from_millis(300))).unwrap()
        {
            much |= event == Event::ChangedMuch(1);
        }
        assert!(much);
    }

    #[test]
    fn the_folder_can_go_and_another_thread_can_wake_it() {
        let folder = tempfile::tempdir().unwrap();
        let mut watcher = Watcher::new().unwrap();
        let inner = folder.path().join("inner");
        fs::create_dir(&inner).unwrap();
        watcher.watch(7, &inner).unwrap();
        fs::remove_dir(&inner).unwrap();
        assert_eq!(
            watcher.wait(Some(Duration::from_secs(5))).unwrap(),
            Event::Gone(7)
        );
        assert!(watcher.ids().is_empty());
        assert!(watcher.watch(8, &inner).is_err());

        let waker = watcher.waker();
        let start = Instant::now();
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(100));
            waker.wake();
        });
        assert_eq!(watcher.wait(None).unwrap(), Event::Woken);
        assert!(start.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn the_drive_with_windows_stays_in_the_pc() {
        let windows = std::env::var("SystemRoot").unwrap();
        assert!(is_on_own_drive(Path::new(&windows)));
        assert!(!is_on_own_drive(Path::new(r"\\localhost\nothing\there")));
    }
}
