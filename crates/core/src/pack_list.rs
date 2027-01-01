//! Decides which files of a folder belong into an assignment, and says why the others do not.

use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use crate::convert::Problem;
use crate::process::Cancel;

/// Everything in these folders is made again when the project is built, or belongs to a tool.
pub(crate) const FOLDERS: [&str; 9] = [
    "node_modules",
    "bin",
    "obj",
    "target",
    ".git",
    ".vs",
    ".gradle",
    ".venv",
    "__pycache__",
];
/// Left behind by Windows, macOS and Office.
const CLUTTER: [&str; 3] = ["thumbs.db", "desktop.ini", ".ds_store"];
/// More files than this are no assignment. Somebody chose the wrong folder.
pub const MOST_FILES: usize = 20_000;
/// A text with a key in it is small. Larger files are not searched.
const LARGEST_TEXT: u64 = 5_000_000;

/// Why something stays at home.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reason {
    /// The name of a folder that a program fills by itself.
    MadeAgain,
    /// What was found in it, such as "a private key".
    Secret(&'static str),
    /// What a file with such a name holds.
    SecretName(&'static str),
    /// It leads to another place, which may be outside the folder.
    Link,
    Clutter,
    /// Windows would open another file than this one, or none.
    OddName,
}

impl Reason {
    /// For the person, after the name of the file.
    pub fn in_words(&self) -> String {
        match self {
            Reason::MadeAgain => "A program makes this again by itself.".into(),
            Reason::Secret(what) => format!("There is {what} in it."),
            Reason::SecretName(what) => format!("A file with this name holds {what}."),
            Reason::Link => "This only points to another place.".into(),
            Reason::Clutter => "Windows or another program left this behind.".into(),
            Reason::OddName => "Windows cannot open something with this name.".into(),
        }
    }
}

/// A file, or a whole folder that stays at home.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Inside the chosen folder.
    pub path: PathBuf,
    /// Of everything in it.
    pub bytes: u64,
    /// 1 for a file.
    pub files: usize,
    pub left_out: Option<Reason>,
}

/// What an assignment would contain.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PackList {
    /// Sorted by path. A folder is listed only when all of it stays at home.
    pub entries: Vec<Entry>,
}

impl PackList {
    pub fn packed(&self) -> impl Iterator<Item = &Entry> {
        self.entries.iter().filter(|entry| entry.left_out.is_none())
    }

    pub fn bytes(&self) -> u64 {
        self.packed().map(|entry| entry.bytes).sum()
    }
}

/// Looks through the folder. `put_back` has the paths that the person wants in it all the same.
pub fn list(
    root: &Path,
    put_back: &BTreeSet<PathBuf>,
    cancel: &Cancel,
) -> Result<PackList, Problem> {
    if !root.is_dir() {
        return Err(Problem::NoFolder);
    }
    let mut walk = Walk {
        root,
        put_back,
        cancel,
        list: PackList::default(),
        seen: 0,
    };
    walk.folder(Path::new(""))?;
    walk.list.entries.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(walk.list)
}

struct Walk<'a> {
    root: &'a Path,
    put_back: &'a BTreeSet<PathBuf>,
    cancel: &'a Cancel,
    list: PackList,
    seen: usize,
}

impl Walk<'_> {
    fn folder(&mut self, inside: &Path) -> Result<(), Problem> {
        for found in self.entries(inside)? {
            let (path, kind) = found;
            let whole = self.root.join(&path);
            let wanted = self.put_back.contains(&path);
            let name = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_lowercase();
            // Git sometimes keeps only a note here that says where the rest is.
            let is_git = name == ".git" && !wanted;
            if is_odd(&path) {
                self.add(path, 0, 1, Some(Reason::OddName));
            } else if kind.is_symlink() {
                // Never followed, not even when somebody asks: it could lead to the whole drive.
                self.add(path, 0, 1, Some(Reason::Link));
            } else if kind.is_dir() {
                if FOLDERS.contains(&name.as_str()) && !wanted {
                    let (files, bytes) = self.weigh(&path)?;
                    self.add(path, bytes, files, Some(Reason::MadeAgain));
                } else {
                    self.folder(&path)?;
                }
            } else {
                let named = |error| one_of_them(&path, error);
                let bytes = fs::metadata(&whole).map_err(named)?.len();
                let reason = if wanted {
                    None
                } else if is_git {
                    Some(Reason::MadeAgain)
                } else if CLUTTER.contains(&name.as_str()) || name.starts_with("~$") {
                    Some(Reason::Clutter)
                } else {
                    secret_in(&whole, &name, bytes).map_err(named)?
                };
                self.add(path, bytes, 1, reason);
            }
        }
        Ok(())
    }

    fn entries(&mut self, inside: &Path) -> Result<Vec<(PathBuf, fs::FileType)>, Problem> {
        if self.cancel.is_cancelled() {
            return Err(Problem::Cancelled);
        }
        let mut all = Vec::new();
        for entry in fs::read_dir(self.root.join(inside)).map_err(Problem::Input)? {
            let entry = entry.map_err(Problem::Input)?;
            self.seen += 1;
            if self.seen > MOST_FILES * 10 {
                return Err(Problem::TooManyFiles);
            }
            all.push((
                inside.join(entry.file_name()),
                entry.file_type().map_err(Problem::Input)?,
            ));
        }
        Ok(all)
    }

    /// How many files a folder that stays at home has, and their size.
    fn weigh(&mut self, inside: &Path) -> Result<(usize, u64), Problem> {
        let mut sum = (0, 0);
        let mut open = vec![inside.to_owned()];
        while let Some(folder) = open.pop() {
            if is_odd(&folder) {
                continue;
            }
            for (path, kind) in self.entries(&folder)? {
                if kind.is_dir() && !kind.is_symlink() {
                    open.push(path);
                } else {
                    sum.0 += 1;
                    let about = self.root.join(path).symlink_metadata();
                    sum.1 += about.map(|about| about.len()).unwrap_or(0);
                }
            }
        }
        Ok(sum)
    }

    fn add(&mut self, path: PathBuf, bytes: u64, files: usize, left_out: Option<Reason>) {
        self.list.entries.push(Entry {
            path,
            bytes,
            files,
            left_out,
        });
    }
}

/// Linux and some programs make names such as "notes." or "NUL". Windows leaves the dot away or means
/// a device, so under this name it would open something else. Windows itself is asked for its rules.
pub(crate) fn is_odd(path: &Path) -> bool {
    let Some(name) = path.file_name() else {
        return false;
    };
    let whole = std::path::absolute(Path::new(r"C:\folder").join(name));
    whole.is_ok_and(|whole| whole.file_name() != Some(name))
}

/// In a folder with many files, "the file" says nothing.
pub(crate) fn one_of_them(path: &Path, error: io::Error) -> Problem {
    Problem::OneOfThem(path.display().to_string(), Box::new(Problem::Input(error)))
}

/// Says what is secret in a file, by its name or by its content.
fn secret_in(path: &Path, name: &str, bytes: u64) -> io::Result<Option<Reason>> {
    let ending = Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default();
    let is_example = ["example", "sample", "template", "dist"].contains(&ending);
    if name == ".env" || name.starts_with(".env.") && !is_example {
        return Ok(Some(Reason::SecretName("passwords")));
    }
    if ["pfx", "p12", "jks", "keystore", "kdbx"].contains(&ending) {
        return Ok(Some(Reason::SecretName("a private key")));
    }
    if [".netrc", ".git-credentials", ".pgpass"].contains(&name) {
        return Ok(Some(Reason::SecretName("a password")));
    }
    if bytes > LARGEST_TEXT {
        return Ok(None);
    }
    let mut text = Vec::new();
    File::open(path)?
        .take(LARGEST_TEXT)
        .read_to_end(&mut text)?;
    // Windows PowerShell writes two bytes for each letter. The second one is 0 for a key.
    if text.starts_with(&[0xff, 0xfe]) {
        text = text.into_iter().skip(2).step_by(2).collect();
    }
    // Pictures and programs are no texts. A key in them would be chance.
    if text.iter().take(8000).any(|byte| *byte == 0) {
        return Ok(None);
    }
    Ok(secret_in_text(&text).map(Reason::Secret))
}

/// How the keys of well-known services begin, how many letters follow at least, and what they are.
const KEYS: [(&str, usize, &str); 16] = [
    ("AKIA", 16, "a key for Amazon's cloud"),
    ("ASIA", 16, "a key for Amazon's cloud"),
    ("AIza", 35, "a key for Google"),
    ("ghp_", 36, "a key for GitHub"),
    ("gho_", 36, "a key for GitHub"),
    ("ghs_", 36, "a key for GitHub"),
    ("ghu_", 36, "a key for GitHub"),
    ("github_pat_", 22, "a key for GitHub"),
    ("glpat-", 20, "a key for GitLab"),
    ("sk-ant-", 24, "a key for an AI service"),
    ("sk-proj-", 24, "a key for an AI service"),
    ("sk-", 40, "a key for an AI service"),
    ("sk_live_", 20, "a key for payments"),
    ("rk_live_", 20, "a key for payments"),
    ("xoxb-", 20, "a key for Slack"),
    ("xoxp-", 20, "a key for Slack"),
];

pub(crate) fn secret_in_text(text: &[u8]) -> Option<&'static str> {
    let is_letter = |byte: &u8| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-');
    for at in 0..text.len() {
        let rest = &text[at..];
        if rest.starts_with(b"-----BEGIN ") {
            let line = rest.split(|byte| *byte == b'\n').next().unwrap_or_default();
            if line.windows(11).any(|part| part == b"PRIVATE KEY") {
                return Some("a private key");
            }
        }
        // In the middle of a longer word it is chance.
        if at > 0 && is_letter(&text[at - 1]) {
            continue;
        }
        for (start, least, what) in KEYS {
            if let Some(after) = rest.strip_prefix(start.as_bytes()) {
                let long = after.iter().take_while(|byte| is_letter(byte)).count();
                // A row of the same letter stands for a key in a manual.
                let first = after.first();
                let is_real = after.iter().take(long).any(|byte| Some(byte) != first);
                if long >= least && is_real {
                    return Some(what);
                }
            }
        }
    }
    None
}
