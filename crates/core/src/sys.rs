//! The few calls into Windows that the standard library does not offer. All `unsafe` code is here.
#![allow(unsafe_code)]

use std::ffi::{OsString, c_char, c_void};
use std::io;
use std::mem::transmute;
use std::os::windows::io::{AsHandle, AsRawHandle, BorrowedHandle, FromRawHandle, OwnedHandle};
use std::path::{Component, Path, Prefix};
use std::ptr::null;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use windows::Win32::Foundation::{FILETIME, HANDLE, HWND, LPARAM, WAIT_TIMEOUT};
use windows::Win32::Security::Cryptography::{
    BCRYPT_HASH_HANDLE, BCRYPT_SHA256_ALG_HANDLE, BCryptCreateHash, BCryptDestroyHash,
    BCryptFinishHash, BCryptHashData,
};
use windows::Win32::Storage::FileSystem::{
    FileTimeToLocalFileTime, GetDiskFreeSpaceExW, GetFileVersionInfoSizeW, GetFileVersionInfoW,
    MOVEFILE_WRITE_THROUGH, MoveFileExW, VS_FIXEDFILEINFO, VerQueryValueW,
};
use windows::Win32::System::Diagnostics::Debug::{
    GetErrorMode, SEM_FAILCRITICALERRORS, SEM_NOGPFAULTERRORBOX, SetErrorMode, THREAD_ERROR_MODE,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_BREAKAWAY_OK,
    JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOB_OBJECT_LIMIT_PROCESS_MEMORY,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
    SetInformationJobObject,
};
use windows::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};
use windows::Win32::System::SystemInformation::{
    GetLogicalProcessorInformationEx, GlobalMemoryStatusEx, MEMORYSTATUSEX, RelationProcessorCore,
};
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetProcessIoCounters, GetProcessTimes, IO_COUNTERS, OpenProcess,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_QUOTA, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
    TerminateProcess, WaitForSingleObject,
};
use windows::Win32::System::WindowsProgramming::FileTimeToDosDateTime;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GWL_STYLE, GetWindowLongPtrW, GetWindowTextW, GetWindowThreadProcessId,
    IsWindowVisible, WS_MAXIMIZEBOX,
};
use windows::core::{BOOL, HSTRING, s, w};

/// The `windows` crate wraps the number of an error in a larger one, which the standard library does
/// not know. Unpacked, it can tell a full drive from a folder that is gone.
pub(crate) fn as_io(error: windows::core::Error) -> io::Error {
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

/// Day and time of a file as a ZIP stores them, on the clock of this PC. `None` before 1980.
pub fn dos_time(written: u64) -> Option<(u16, u16)> {
    let written = FILETIME {
        dwLowDateTime: written as u32,
        dwHighDateTime: (written >> 32) as u32,
    };
    let (mut here, mut day, mut time) = (FILETIME::default(), 0, 0);
    // SAFETY: all of them live until the calls return.
    unsafe {
        FileTimeToLocalFileTime(&raw const written, &raw mut here).ok()?;
        FileTimeToDosDateTime(&raw const here, &raw mut day, &raw mut time).ok()?;
    }
    Some((day, time))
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

/// Windows neither shows nor sends a report when this process crashes. The processes that it starts
/// take this over.
pub fn report_no_crash() {
    // SAFETY: both calls only read and set a number that belongs to this process.
    unsafe {
        SetErrorMode(
            THREAD_ERROR_MODE(GetErrorMode()) | SEM_NOGPFAULTERRORBOX | SEM_FAILCRITICALERRORS,
        );
    }
}

pub fn reports_crashes() -> bool {
    // SAFETY: the call only reads a number that belongs to this process.
    let mode = unsafe { GetErrorMode() };
    mode & SEM_NOGPFAULTERRORBOX.0 == 0
}

/// Puts this process into a job object that ends every process in it when its last handle closes.
///
/// The children of a process start in its job. The only handle is never closed by us, so Windows
/// closes it when this process ends, for any reason.
pub fn end_children_with_this_process() -> io::Result<()> {
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    // Only a program that is started with a special flag may leave the job (ADR 16).
    limits.BasicLimitInformation.LimitFlags =
        JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_BREAKAWAY_OK;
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

/// Ties a process that somebody else has started to this one: it ends when this process ends.
#[derive(Debug)]
pub struct Tie {
    process: u32,
    open: OwnedHandle,
    job: OwnedHandle,
    cut: AtomicBool,
}

impl Tie {
    pub fn new(process: u32) -> io::Result<Self> {
        let rights = PROCESS_SET_QUOTA | PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION;
        // SAFETY: both calls return a handle that is ours alone, so an `OwnedHandle` may close it.
        let (open, job) = unsafe {
            (
                OwnedHandle::from_raw_handle(
                    OpenProcess(rights | PROCESS_SYNCHRONIZE, false, process)?.0,
                ),
                OwnedHandle::from_raw_handle(CreateJobObjectW(None, None)?.0),
            )
        };
        ends_with_its_job(&job, true)?;
        // SAFETY: both handles are open.
        unsafe {
            AssignProcessToJobObject(HANDLE(job.as_raw_handle()), HANDLE(open.as_raw_handle()))?;
        }
        Ok(Tie {
            process,
            open,
            job,
            cut: AtomicBool::new(false),
        })
    }

    pub fn process(&self) -> u32 {
        self.process
    }

    pub fn is_running(&self) -> bool {
        // SAFETY: the handle is open.
        unsafe { WaitForSingleObject(HANDLE(self.open.as_raw_handle()), 0) == WAIT_TIMEOUT }
    }

    /// From now on the process lives on its own.
    pub fn cut(&self) {
        if ends_with_its_job(&self.job, false).is_ok() {
            self.cut.store(true, Ordering::SeqCst);
        }
    }

    /// Ends the process now, and waits until it is gone.
    pub fn end(&self) {
        let open = HANDLE(self.open.as_raw_handle());
        // SAFETY: the handle is open and may end the process. It fails when that is gone already.
        unsafe {
            let _ = TerminateProcess(open, 1);
            WaitForSingleObject(open, 5000);
        }
    }

    pub fn is_cut(&self) -> bool {
        self.cut.load(Ordering::SeqCst)
    }
}

impl AsHandle for Tie {
    fn as_handle(&self) -> BorrowedHandle<'_> {
        self.open.as_handle()
    }
}

/// From now on Windows gives this process no more memory than that. What it asks for beyond fails.
///
/// The job object needs no owner: it stays as long as the process is in it.
pub fn limit_memory(process: BorrowedHandle, most: usize) -> io::Result<()> {
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION {
        ProcessMemoryLimit: most,
        ..JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default()
    };
    limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_PROCESS_MEMORY;
    // SAFETY: the call returns a handle that is ours alone, so an `OwnedHandle` may close it.
    let job = unsafe { OwnedHandle::from_raw_handle(CreateJobObjectW(None, None)?.0) };
    set_limits(&job, &limits)?;
    // SAFETY: both handles are open.
    unsafe {
        AssignProcessToJobObject(HANDLE(job.as_raw_handle()), HANDLE(process.as_raw_handle()))
    }?;
    Ok(())
}

fn ends_with_its_job(job: &OwnedHandle, ends: bool) -> io::Result<()> {
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    if ends {
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    }
    set_limits(job, &limits)
}

fn set_limits(job: &OwnedHandle, limits: &JOBOBJECT_EXTENDED_LIMIT_INFORMATION) -> io::Result<()> {
    let size = u32::try_from(size_of_val(limits)).map_err(io::Error::other)?;
    // SAFETY: `limits` has the type that this information class asks for, `size` is its length, and
    // Windows copies it before the call returns.
    unsafe {
        SetInformationJobObject(
            HANDLE(job.as_raw_handle()),
            JobObjectExtendedLimitInformation,
            std::ptr::from_ref(limits).cast(),
            size,
        )
    }?;
    Ok(())
}

/// The numbers of all running processes of a program, such as "WINWORD.EXE".
pub fn processes(program: &str) -> io::Result<Vec<u32>> {
    let all = all_processes()?;
    let named = all
        .iter()
        .filter(|p| p.program.eq_ignore_ascii_case(program));
    Ok(named.map(|p| p.id).collect())
}

/// Whether Windows has started this process because another program asked for it. What a person
/// starts belongs to the desktop.
pub fn was_asked_for(process: u32) -> io::Result<bool> {
    let all = all_processes()?;
    let parent = all.iter().find(|p| p.id == process).map(|p| p.parent);
    let parent = all.iter().find(|p| Some(p.id) == parent);
    Ok(parent.is_some_and(|p| p.program.eq_ignore_ascii_case("svchost.exe")))
}

struct Process {
    id: u32,
    parent: u32,
    program: String,
}

fn all_processes() -> io::Result<Vec<Process>> {
    let mut entry = PROCESSENTRY32W {
        dwSize: u32::try_from(size_of::<PROCESSENTRY32W>()).map_err(io::Error::other)?,
        ..PROCESSENTRY32W::default()
    };
    let mut found = Vec::new();
    // SAFETY: the list is ours and is closed at the end. `entry` says how long it is.
    unsafe {
        let list = OwnedHandle::from_raw_handle(CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)?.0);
        let list = HANDLE(list.as_raw_handle());
        let mut more = Process32FirstW(list, &raw mut entry);
        while more.is_ok() {
            let name = &entry.szExeFile;
            let end = name.iter().position(|c| *c == 0).unwrap_or(name.len());
            found.push(Process {
                id: entry.th32ProcessID,
                parent: entry.th32ParentProcessID,
                program: String::from_utf16_lossy(&name[..end]),
            });
            more = Process32NextW(list, &raw mut entry);
        }
    }
    Ok(found)
}

/// Whose window this is. `window` is the number that a program gives for it.
pub fn process_of_window(window: isize) -> io::Result<u32> {
    let mut process = 0;
    let window = HWND(std::ptr::with_exposed_provenance_mut(
        window.cast_unsigned(),
    ));
    // SAFETY: Windows checks the number itself and returns 0 for a wrong one.
    if unsafe { GetWindowThreadProcessId(window, Some(&raw mut process)) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(process)
}

/// The process that has a window with this in its title, whether anybody can see it or not.
pub fn process_with_title(title: &str) -> io::Result<Option<u32>> {
    for window in windows() {
        let mut text = [0_u16; 512];
        // SAFETY: the window may be gone by now, and then the text is empty.
        let length = unsafe { GetWindowTextW(window, &mut text) };
        let text = String::from_utf16_lossy(&text[..length.cast_unsigned() as usize]);
        if text.contains(title) {
            return process_of_window(window.0.expose_provenance().cast_signed()).map(Some);
        }
    }
    Ok(None)
}

/// Whether a person can see a main window of this process. Small windows with a question do not
/// count: those can also come from a job that nobody watches.
pub fn shows_window(process: u32) -> bool {
    windows().into_iter().any(|window| {
        let mut owner = 0;
        // SAFETY: the window may be gone by now, and then the answers are 0 and "no".
        unsafe {
            GetWindowThreadProcessId(window, Some(&raw mut owner));
            owner == process
                && IsWindowVisible(window).as_bool()
                && GetWindowLongPtrW(window, GWL_STYLE) & MAXIMIZE_BOX != 0
        }
    })
}

/// A window that can be made as large as the screen. Windows with a question cannot.
const MAXIMIZE_BOX: isize = WS_MAXIMIZEBOX.0 as isize;

/// All windows that do not stand in another one.
fn windows() -> Vec<HWND> {
    unsafe extern "system" fn collect(window: HWND, all: LPARAM) -> BOOL {
        // SAFETY: `all` is the address of the list below, and nobody else uses it meanwhile.
        unsafe { &mut *std::ptr::with_exposed_provenance_mut::<Vec<HWND>>(all.0.cast_unsigned()) }
            .push(window);
        true.into()
    }
    let mut all: Vec<HWND> = Vec::new();
    let place = LPARAM((&raw mut all).expose_provenance().cast_signed());
    // SAFETY: `collect` runs only until this call returns, and `all` lives longer.
    let _ = unsafe { EnumWindows(Some(collect), place) };
    all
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

/// Adds bytes up to one number of 256 bits. Windows does it with the help of the processor.
pub struct Sha256(BCRYPT_HASH_HANDLE);

impl Sha256 {
    pub fn new() -> io::Result<Self> {
        let mut hash = BCRYPT_HASH_HANDLE::default();
        // SAFETY: the first handle always exists, and `hash` outlives the call.
        unsafe { BCryptCreateHash(BCRYPT_SHA256_ALG_HANDLE, &raw mut hash, None, None, 0) }
            .ok()
            .map_err(as_io)?;
        Ok(Sha256(hash))
    }

    pub fn add(&mut self, bytes: &[u8]) -> io::Result<()> {
        // SAFETY: the handle lives as long as `self`.
        unsafe { BCryptHashData(self.0, bytes, 0) }
            .ok()
            .map_err(as_io)
    }

    pub fn finish(self) -> io::Result<[u8; 32]> {
        let mut number = [0; 32];
        // SAFETY: the same, and the place has the size of the answer.
        unsafe { BCryptFinishHash(self.0, &mut number, 0) }
            .ok()
            .map_err(as_io)?;
        Ok(number)
    }
}

impl Drop for Sha256 {
    fn drop(&mut self) {
        // SAFETY: nobody else has this handle.
        let _ = unsafe { BCryptDestroyHash(self.0) };
    }
}

/// Windows refuses paths over 260 characters unless they start with `\\?\`.
pub(crate) fn long(path: &Path) -> io::Result<HSTRING> {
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

/// `ucal_getTimeZoneIDForWindowsID`: a name and its length, a country or nothing, room for the answer
/// and its length, and how it went.
type ZoneOfWindows =
    unsafe extern "C" fn(*const u16, i32, *const c_char, *mut u16, i32, *mut i32) -> i32;

/// Looked up when it is needed. A program that is linked with the library does not even start on a
/// Windows that lacks it.
fn icu() -> Option<ZoneOfWindows> {
    static ICU: OnceLock<Option<ZoneOfWindows>> = OnceLock::new();
    *ICU.get_or_init(|| {
        // SAFETY: only the folder of Windows is searched, and the library is never let go, so the
        // address stays good.
        let found = unsafe {
            let library =
                LoadLibraryExW(w!("icuin.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
            GetProcAddress(library, s!("ucal_getTimeZoneIDForWindowsID"))?
        };
        // SAFETY: this is how ICU declares the function of that name, and ICU never changes it.
        Some(unsafe { transmute::<unsafe extern "system" fn() -> isize, ZoneOfWindows>(found) })
    })
}

/// The name that the rest of the world uses for a time zone of Windows: "W. Europe Standard Time" is
/// "Europe/Berlin". Windows brings the list itself (ICU), since version 1703 of Windows 10.
pub(crate) fn zone_of_windows(name: &str) -> Option<String> {
    let ask = icu()?;
    let name: Vec<u16> = name.encode_utf16().collect();
    let mut found = [0_u16; 128];
    let mut status = 0;
    // SAFETY: both texts are ours, and Windows gets the length of each.
    let length = unsafe {
        ask(
            name.as_ptr(),
            i32::try_from(name.len()).ok()?,
            null(),
            found.as_mut_ptr(),
            i32::try_from(found.len()).ok()?,
            &raw mut status,
        )
    };
    let length = usize::try_from(length).ok().filter(|length| *length > 0)?;
    // A warning is below zero, and an error above.
    (status <= 0).then(|| String::from_utf16_lossy(found.get(..length).unwrap_or_default()))
}
