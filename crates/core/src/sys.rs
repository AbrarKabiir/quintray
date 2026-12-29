//! The few calls into Windows that the standard library does not offer. All `unsafe` code is here.
#![allow(unsafe_code)]

use std::ffi::OsString;
use std::io;
use std::os::windows::io::{AsRawHandle, BorrowedHandle};
use std::path::{Component, Path, Prefix};
use std::time::Duration;

use windows::Win32::Foundation::{FILETIME, HANDLE};
use windows::Win32::Storage::FileSystem::{
    GetDiskFreeSpaceExW, MOVEFILE_WRITE_THROUGH, MoveFileExW,
};
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
    SetInformationJobObject,
};
use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
use windows::core::HSTRING;

/// Renames a file inside its folder. If the new name is taken, this fails and changes nothing.
///
/// `std::fs::rename` would replace the other file.
pub fn rename_without_replacing(from: &Path, to: &Path) -> io::Result<()> {
    let (from, to) = (long(from)?, long(to)?);
    // SAFETY: both strings end with a zero and live until the call returns.
    unsafe { MoveFileExW(&from, &to, MOVEFILE_WRITE_THROUGH) }?;
    Ok(())
}

/// Bytes this person may still write on the drive that holds `folder`.
pub fn free_space(folder: &Path) -> io::Result<u64> {
    let folder = long(folder)?;
    let mut free = 0;
    // SAFETY: the string ends with a zero, and `free` outlives the call.
    unsafe { GetDiskFreeSpaceExW(&folder, Some(&raw mut free), None, None) }?;
    Ok(free)
}

/// Puts this process into a job object that ends every process in it when its last handle closes.
///
/// The children of a process start in its job. The only handle is never closed by us, so Windows
/// closes it when this process ends, for any reason.
pub fn end_children_with_this_process() -> io::Result<()> {
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    let size = u32::try_from(size_of_val(&limits)).map_err(io::Error::other)?;
    // SAFETY: `limits` has the type that this information class asks for, `size` is its length, and
    // Windows copies it before the call returns.
    unsafe {
        let job = CreateJobObjectW(None, None)?;
        SetInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            (&raw const limits).cast(),
            size,
        )?;
        AssignProcessToJobObject(job, GetCurrentProcess())?;
    }
    Ok(())
}

/// How long the processor has worked for a process so far.
pub fn processor_time(process: BorrowedHandle<'_>) -> io::Result<Duration> {
    let [mut created, mut ended, mut system, mut user] = [FILETIME::default(); 4];
    // SAFETY: the handle is borrowed, so it is open, and the four places outlive the call.
    unsafe {
        GetProcessTimes(
            HANDLE(process.as_raw_handle()),
            &raw mut created,
            &raw mut ended,
            &raw mut system,
            &raw mut user,
        )
    }?;
    let ticks = |t: FILETIME| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
    // Windows counts in steps of 100 nanoseconds.
    Ok(Duration::from_nanos((ticks(system) + ticks(user)) * 100))
}

/// Windows refuses paths over 260 characters unless they start with `\\?\`.
fn long(path: &Path) -> io::Result<HSTRING> {
    let path = std::path::absolute(path)?;
    let text = path.as_os_str();
    let Some(Component::Prefix(prefix)) = path.components().next() else {
        return Ok(HSTRING::from(text));
    };
    Ok(match prefix.kind() {
        Prefix::Disk(_) => {
            let mut long = OsString::from(r"\\?\");
            long.push(text);
            HSTRING::from(&long)
        }
        Prefix::UNC(server, share) => {
            let mut long = OsString::from(r"\\?\UNC\");
            long.push(server);
            long.push(r"\");
            long.push(share);
            // `components` starts with the server and share, which are already written.
            long.push(path.components().skip(1).collect::<std::path::PathBuf>());
            HSTRING::from(&long)
        }
        _ => HSTRING::from(text),
    })
}
