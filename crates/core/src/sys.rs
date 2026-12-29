//! The few calls into Windows that the standard library does not offer. All `unsafe` code is here.
#![allow(unsafe_code)]

use std::ffi::OsString;
use std::io;
use std::path::{Component, Path, Prefix};

use windows::Win32::Storage::FileSystem::{
    GetDiskFreeSpaceExW, MOVEFILE_WRITE_THROUGH, MoveFileExW,
};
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
