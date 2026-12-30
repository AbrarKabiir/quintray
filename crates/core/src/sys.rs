//! The few calls into Windows that the standard library does not offer. All `unsafe` code is here.
#![allow(unsafe_code)]

use std::ffi::{OsString, c_void};
use std::io;
use std::os::windows::io::{AsRawHandle, BorrowedHandle};
use std::path::{Component, Path, Prefix};
use std::time::Duration;

use windows::Win32::Foundation::{FILETIME, HANDLE};
use windows::Win32::Storage::FileSystem::{
    GetDiskFreeSpaceExW, GetFileVersionInfoSizeW, GetFileVersionInfoW, MOVEFILE_WRITE_THROUGH,
    MoveFileExW, VS_FIXEDFILEINFO, VerQueryValueW,
};
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
    SetInformationJobObject,
};
use windows::Win32::System::Registry::{
    HKEY_CLASSES_ROOT, HKEY_LOCAL_MACHINE, RRF_RT_REG_EXPAND_SZ, RRF_RT_REG_SZ, RegGetValueW,
};
use windows::Win32::System::SystemInformation::{
    GetLogicalProcessorInformationEx, GlobalMemoryStatusEx, MEMORYSTATUSEX, RelationProcessorCore,
};
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetProcessIoCounters, GetProcessTimes, IO_COUNTERS,
};
use windows::core::{HSTRING, w};

/// The `windows` crate wraps the number of an error in a larger one, which the standard library does
/// not know. Unpacked, it can tell a full drive from a folder that is gone.
fn as_io(error: windows::core::Error) -> io::Error {
    match error.code().0.cast_unsigned() {
        code if code >> 16 == 0x8007 => io::Error::from_raw_os_error((code & 0xffff) as i32),
        _ => error.into(),
    }
}

/// The same path in the form that has no limit of 260 letters, for a program that has one.
pub fn any_length(path: &Path) -> io::Result<OsString> {
    Ok(long(path)?.to_os_string())
}

/// Renames a file inside its folder. If the new name is taken, this fails and changes nothing.
///
/// `std::fs::rename` would replace the other file.
pub fn rename_without_replacing(from: &Path, to: &Path) -> io::Result<()> {
    let (from, to) = (long(from)?, long(to)?);
    // SAFETY: both strings end with a zero and live until the call returns.
    unsafe { MoveFileExW(&from, &to, MOVEFILE_WRITE_THROUGH) }.map_err(as_io)
}

/// Bytes this person may still write on the drive that holds `folder`.
pub fn free_space(folder: &Path) -> io::Result<u64> {
    let folder = long(folder)?;
    let mut free = 0;
    // SAFETY: the string ends with a zero, and `free` outlives the call.
    unsafe { GetDiskFreeSpaceExW(&folder, Some(&raw mut free), None, None) }.map_err(as_io)?;
    Ok(free)
}

/// The version that a program or a library carries, such as "162.0.8244.0".
pub fn file_version(path: &Path) -> io::Result<String> {
    let path = long(path)?;
    // SAFETY: the string ends with a zero and lives until the call returns.
    let size = unsafe { GetFileVersionInfoSizeW(&path, None) };
    if size == 0 {
        return Err(io::Error::last_os_error());
    }
    let mut data = vec![0_u8; size as usize];
    // SAFETY: `data` has `size` bytes to write to.
    unsafe { GetFileVersionInfoW(&path, None, size, data.as_mut_ptr().cast()) }.map_err(as_io)?;
    let mut found: *mut c_void = std::ptr::null_mut();
    let mut length = 0;
    // SAFETY: `data` is what the call above has filled. Afterwards `found` points into it.
    let there = unsafe {
        VerQueryValueW(
            data.as_ptr().cast(),
            w!("\\"),
            &raw mut found,
            &raw mut length,
        )
    };
    if !there.as_bool() || (length as usize) < size_of::<VS_FIXEDFILEINFO>() {
        return Err(io::Error::other("no version inside"));
    }
    // SAFETY: Windows says that there are enough bytes for this struct, which is only numbers.
    let info = unsafe { found.cast::<VS_FIXEDFILEINFO>().read_unaligned() };
    let halves = |number: u32| format!("{}.{}", number >> 16, number & 0xffff);
    let (high, low) = (info.dwFileVersionMS, info.dwFileVersionLS);
    Ok(format!("{}.{}", halves(high), halves(low)))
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

/// What a process has done since it started.
#[derive(Debug, Default, Clone, Copy)]
pub struct Work {
    pub processor: Duration,
    /// Read and written, in files and pipes.
    pub bytes: u64,
}

pub fn work_done(process: BorrowedHandle<'_>) -> io::Result<Work> {
    let [mut created, mut ended, mut system, mut user] = [FILETIME::default(); 4];
    let mut io = IO_COUNTERS::default();
    let handle = HANDLE(process.as_raw_handle());
    // SAFETY: the handle is borrowed, so it is open, and all five places outlive the calls.
    unsafe {
        GetProcessTimes(
            handle,
            &raw mut created,
            &raw mut ended,
            &raw mut system,
            &raw mut user,
        )?;
        GetProcessIoCounters(handle, &raw mut io)?;
    }
    let ticks = |t: FILETIME| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
    Ok(Work {
        // Windows counts in steps of 100 nanoseconds.
        processor: Duration::from_nanos((ticks(system) + ticks(user)) * 100),
        bytes: io.ReadTransferCount + io.WriteTransferCount,
    })
}

/// Bytes of memory that programs could use right now.
pub fn free_memory() -> io::Result<u64> {
    let mut status = MEMORYSTATUSEX {
        dwLength: u32::try_from(size_of::<MEMORYSTATUSEX>()).map_err(io::Error::other)?,
        ..MEMORYSTATUSEX::default()
    };
    // SAFETY: `status` says how long it is, and it outlives the call.
    unsafe { GlobalMemoryStatusEx(&raw mut status) }?;
    Ok(status.ullAvailPhys)
}

/// Real cores. The standard library counts each one twice on most PCs.
pub fn physical_cores() -> Option<usize> {
    let mut length = 0;
    // SAFETY: without a place to write to, this only fills in the length and returns an error.
    let _ =
        unsafe { GetLogicalProcessorInformationEx(RelationProcessorCore, None, &raw mut length) };
    // Windows wants this at an address that can be divided by 8.
    let mut buffer = vec![0_u64; (length as usize).div_ceil(8)];
    // SAFETY: the buffer is at least `length` bytes long and outlives the call.
    unsafe {
        let place = Some(buffer.as_mut_ptr().cast());
        GetLogicalProcessorInformationEx(RelationProcessorCore, place, &raw mut length)
    }
    .ok()?;
    let bytes: Vec<u8> = buffer.iter().flat_map(|n| n.to_ne_bytes()).collect();
    // One record for each core. Its second number is its size.
    let mut at = 0;
    let mut cores = 0;
    while at < length as usize {
        let size = *bytes.get(at + 4..)?.first_chunk()?;
        at += (u32::from_ne_bytes(size) as usize).max(8);
        cores += 1;
    }
    (cores > 0).then_some(cores)
}

/// A part of the registry.
#[derive(Debug, Clone, Copy)]
pub enum Hive {
    /// What programs have told Windows about themselves.
    Classes,
    /// What counts for everybody on this PC.
    Machine,
}

/// The unnamed text of a key. `None` when there is none.
pub fn registry_text(hive: Hive, key: &str) -> Option<String> {
    let hive = match hive {
        Hive::Classes => HKEY_CLASSES_ROOT,
        Hive::Machine => HKEY_LOCAL_MACHINE,
    };
    let key = HSTRING::from(key);
    let mut text = [0_u16; 1024];
    let mut size = u32::try_from(size_of_val(&text)).ok()?;
    // SAFETY: `size` says how many bytes there are, Windows writes no more, and all of them outlive
    // the call.
    let result = unsafe {
        RegGetValueW(
            hive,
            &key,
            None,
            RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ,
            None,
            Some(text.as_mut_ptr().cast()),
            Some(&raw mut size),
        )
    };
    result.ok().ok()?;
    // Windows puts a zero at the end.
    let length = (size as usize / 2).checked_sub(1)?;
    String::from_utf16(text.get(..length)?).ok()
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
