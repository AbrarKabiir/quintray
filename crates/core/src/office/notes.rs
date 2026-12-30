//! Office writes notes for itself: "I am starting", "this document was open". When it is ended in the
//! middle, they stay, and at the next start it asks the person whether it should start in safe mode,
//! or it blocks a document. An Office that Quintray has ended must not do that to a person. So its
//! notes are removed, and nobody else's: each one names its process or our copy of the file.

use std::env;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE};

use super::App;

const OFFICE: &str = r"Software\Microsoft\Office";

/// The copy of a file that Office gets carries such a name, so that every trace of it can be told
/// from the person's own files.
pub const NAME: &str = "quintray-office-";

/// Removes what is left of an Office that was ended. `file` is the copy that it had.
pub fn remove(app: App, process: u32, file: &Path) {
    let Some(name) = file.file_stem().filter(|name| is_ours(name)) else {
        return;
    };
    let office = RegKey::predef(HKEY_CURRENT_USER).open_subkey(OFFICE);
    // The versions, such as "16.0", and a few other things that have no such key inside.
    let keys = office
        .iter()
        .flat_map(|key| key.enum_keys().flatten().collect::<Vec<_>>());
    for version in keys {
        let key = format!(r"{OFFICE}\{version}\{}\Resiliency", app.name());
        // What cannot be removed only leads to a question, so there is no error to report.
        let is_ours = |note: &[u8]| is_of(note, process) || names(note, name);
        let _ = remove_values(&format!(r"{key}\StartupItems"), is_ours);
        let _ = remove_values(&format!(r"{key}\DisabledItems"), is_ours);
        let _ = remove_documents(&format!(r"{key}\DocumentRecovery"), is_ours);
    }
    for link in links(file, name) {
        let _ = fs::remove_file(link);
    }
}

fn is_ours(name: &OsStr) -> bool {
    name.to_string_lossy().starts_with(NAME)
}

fn remove_values(key: &str, is_ours: impl Fn(&[u8]) -> bool) -> std::io::Result<()> {
    let key =
        RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(key, KEY_READ | KEY_WRITE)?;
    let ours: Vec<OsString> = key
        .enum_values_os_string()
        .flatten()
        .filter(|(_, note)| is_ours(&note.bytes))
        .map(|(name, _)| name)
        .collect();
    ours.iter().try_for_each(|name| key.delete_value(name))
}

/// Here every document has a key of its own.
fn remove_documents(key: &str, is_ours: impl Fn(&[u8]) -> bool) -> std::io::Result<()> {
    let key =
        RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(key, KEY_READ | KEY_WRITE)?;
    let documents: Vec<String> = key.enum_keys().flatten().collect();
    for document in documents {
        let notes = key.open_subkey(&document)?;
        let values = || notes.enum_values_os_string().flatten();
        if values().any(|(_, note)| is_ours(&note.bytes)) || stays_empty(&values) {
            key.delete_subkey_all(&document)?;
        }
    }
    Ok(())
}

/// Office makes the key and fills it a moment later. One that was ended in between leaves an empty key
/// that names nobody. A person's own Office may be in that moment just now, so it gets some time.
fn stays_empty<V>(values: &impl Fn() -> V) -> bool
where
    V: Iterator,
{
    let is_empty = || values().next().is_none();
    is_empty() && {
        thread::sleep(Duration::from_millis(300));
        is_empty()
    }
}

/// Every note has four bytes of its own first, and then the number of the process that wrote it.
fn is_of(note: &[u8], process: u32) -> bool {
    note.get(4..8) == Some(&process.to_le_bytes())
}

/// Whether the text in a note contains this name. Office writes some of them in small letters.
fn names(note: &[u8], name: &OsStr) -> bool {
    let name = name.to_string_lossy().to_lowercase();
    // The text can begin at an odd place.
    [0, 1].iter().any(|start| {
        let letters = note.get(*start..).unwrap_or_default().as_chunks().0;
        let text: Vec<u16> = letters.iter().copied().map(u16::from_le_bytes).collect();
        String::from_utf16_lossy(&text)
            .to_lowercase()
            .contains(&name)
    })
}

/// "Recent files", of Office and of Windows.
fn links(file: &Path, name: &OsStr) -> Vec<PathBuf> {
    let Some(data) = env::var_os("APPDATA").map(PathBuf::from) else {
        return Vec::new();
    };
    let folders = [r"Microsoft\Office\Recent", r"Microsoft\Windows\Recent"];
    let names = [Some(name), file.file_name()];
    let mut links = Vec::new();
    for folder in folders {
        for name in names.into_iter().flatten() {
            let mut link = name.to_owned();
            link.push(".lnk");
            links.push(data.join(folder).join(link));
        }
    }
    links
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_is_ours_only_by_its_process_or_its_file() {
        // As Office has written it on this PC, for process 19132.
        let start = [0x6c, 0x3f, 0x26, 0, 0xbc, 0x4a, 0, 0, 0, 0, 5, 0x40];
        assert!(is_of(&start, 19132));
        assert!(!is_of(&start, 19133) && !is_of(&start[..6], 19132));

        let path = r"c:\temp\quintray-office-ab12cd\quintray-office-ab12cd.docx";
        let text: Vec<u8> = path.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let ours = OsStr::new("quintray-office-Ab12Cd");
        for front in [vec![0; 8], vec![0; 13]] {
            assert!(names(&[front, text.clone()].concat(), ours));
        }
        assert!(!names(&text, OsStr::new("quintray-office-other")));
        assert!(!names(&[], ours));
    }

    /// Word makes the key first and fills it a moment later. When it is ended in between, the key
    /// names nobody.
    #[test]
    fn a_note_that_was_only_begun_is_removed_and_others_stay() {
        let root = RegKey::predef(HKEY_CURRENT_USER);
        let place = format!(r"Software\quintray-test-{}", std::process::id());
        let (key, _) = root.create_subkey(&place).unwrap();
        for (name, note) in [
            ("begun", None),
            ("ours", Some("ours")),
            ("theirs", Some("letter")),
        ] {
            let (document, _) = key.create_subkey(name).unwrap();
            if let Some(note) = note {
                document.set_value("note", &note).unwrap();
            }
        }
        let done = remove_documents(&place, |note| names(note, OsStr::new("ours")));
        let left: Vec<_> = key.enum_keys().flatten().collect();
        root.delete_subkey_all(&place).unwrap();
        done.unwrap();
        assert_eq!(left, ["theirs"]);
    }

    #[test]
    fn a_file_of_the_person_is_never_looked_for() {
        assert!(is_ours(OsStr::new("quintray-office-x1")));
        assert!(!is_ours(OsStr::new("letter")) && !is_ours(OsStr::new("")));
    }
}
