//! Small files in the data folder, such as the settings.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;

/// The old file stays until the new one is complete, so a power cut never leaves half of one.
pub fn replace(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let mut new = path.as_os_str().to_owned();
    new.push(".new");
    let mut file = File::create(&new)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(new, path)
}
