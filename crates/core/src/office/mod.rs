//! Microsoft Office and LibreOffice. They are not part of Quintray: a person has them or not.

use std::env;
use std::io;
use std::path::{Path, PathBuf};

use winreg::RegKey;
use winreg::enums::{HKEY_CLASSES_ROOT, HKEY_LOCAL_MACHINE};

use crate::sys;

mod com;
pub mod driver;
pub mod file;
pub mod notes;
mod ours;
pub mod to_pdf;
pub mod to_word;

/// A program of Microsoft Office.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum App {
    Word,
    Excel,
    PowerPoint,
}

impl App {
    pub const ALL: [App; 3] = [App::Word, App::Excel, App::PowerPoint];

    pub fn name(self) -> &'static str {
        match self {
            App::Word => "Word",
            App::Excel => "Excel",
            App::PowerPoint => "PowerPoint",
        }
    }

    pub(crate) fn program(self) -> &'static str {
        match self {
            App::Word => "WINWORD.EXE",
            App::Excel => "EXCEL.EXE",
            App::PowerPoint => "POWERPNT.EXE",
        }
    }

    /// The name under which other programs can ask Windows to start it.
    pub(crate) fn com_name(self) -> &'static str {
        match self {
            App::Word => "Word.Application",
            App::Excel => "Excel.Application",
            App::PowerPoint => "PowerPoint.Application",
        }
    }
}

/// What is installed here. Nothing is started to find out.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Office {
    pub word: Option<PathBuf>,
    pub excel: Option<PathBuf>,
    pub powerpoint: Option<PathBuf>,
    /// LibreOffice's `soffice.bin`.
    pub libre: Option<PathBuf>,
}

impl Office {
    /// Asks the registry, and then looks whether the program is really there: an entry can stay
    /// behind when Office is removed.
    pub fn find() -> Self {
        Office {
            word: microsoft(App::Word),
            excel: microsoft(App::Excel),
            powerpoint: microsoft(App::PowerPoint),
            libre: libre(),
        }
    }

    pub fn microsoft(&self, app: App) -> Option<&Path> {
        match app {
            App::Word => self.word.as_deref(),
            App::Excel => self.excel.as_deref(),
            App::PowerPoint => self.powerpoint.as_deref(),
        }
    }

    /// Such as "16.0.19426.20170".
    pub fn version(&self, app: App) -> io::Result<String> {
        let path = self.microsoft(app).ok_or(io::ErrorKind::NotFound)?;
        sys::file_version(path)
    }
}

fn microsoft(app: App) -> Option<PathBuf> {
    // The version from the Microsoft Store is a different program with the same name, and it cannot
    // be used by others. It does not write this entry.
    text_of(HKEY_CLASSES_ROOT, &format!(r"{}\CLSID", app.com_name()))?;
    let program = app.program();
    let entry = format!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\{program}");
    program_in(&text_of(HKEY_LOCAL_MACHINE, &entry)?)
}

/// `QUINTRAY_LIBREOFFICE` names the folder of one that was only unpacked and not installed.
fn libre() -> Option<PathBuf> {
    let installed = || text_of(HKEY_LOCAL_MACHINE, r"SOFTWARE\LibreOffice\UNO\InstallPath");
    let folder = env::var("QUINTRAY_LIBREOFFICE").ok().or_else(installed)?;
    program_in(&PathBuf::from(folder).join("soffice.bin").to_string_lossy())
}

/// The unnamed text of a key. `None` when there is none.
fn text_of(hive: winreg::HKEY, key: &str) -> Option<String> {
    RegKey::predef(hive)
        .open_subkey(key)
        .ok()?
        .get_value("")
        .ok()
}

/// Some installers write quotes around the path.
fn program_in(entry: &str) -> Option<PathBuf> {
    let path = PathBuf::from(entry.trim().trim_matches('"'));
    (path.is_absolute() && path.is_file()).then_some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_entry_without_its_program_is_nothing() {
        let here = std::env::current_exe().unwrap();
        let text = here.to_str().unwrap();
        assert_eq!(program_in(text).as_ref(), Some(&here));
        assert_eq!(program_in(&format!("\"{text}\"")), Some(here));
        for gone in [
            "",
            "winword.exe",
            r"C:\Program Files\Gone\WINWORD.EXE",
            r"C:\",
        ] {
            assert_eq!(program_in(gone), None, "{gone}");
        }
    }
}
