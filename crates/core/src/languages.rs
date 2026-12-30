//! The languages that Tesseract can read here. Two come with Quintray. A person adds others by
//! putting a file into a folder.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use crate::convert::Problem;
use crate::engines::{Engine, Engines};

const EXTENSION: &str = "traineddata";
/// Not a language. Tesseract asks it how a page is turned.
const TURNS: &str = "osd";

/// Some of the names that Tesseract uses, and what people call them.
const NAMES: [(&str, &str); 24] = [
    ("ara", "Arabic"),
    ("ben", "Bangla"),
    ("chi_sim", "Chinese, simplified"),
    ("chi_tra", "Chinese, traditional"),
    ("deu", "German"),
    ("ell", "Greek"),
    ("eng", "English"),
    ("equ", "Formulas"),
    ("fra", "French"),
    ("grc", "Ancient Greek"),
    ("hin", "Hindi"),
    ("ind", "Indonesian"),
    ("ita", "Italian"),
    ("jpn", "Japanese"),
    ("kor", "Korean"),
    ("lat", "Latin"),
    ("nld", "Dutch"),
    ("pol", "Polish"),
    ("por", "Portuguese"),
    ("rus", "Russian"),
    ("san", "Sanskrit"),
    ("spa", "Spanish"),
    ("tur", "Turkish"),
    ("urd", "Urdu"),
];

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Language {
    /// What a person reads.
    pub name: String,
    /// The name of its file, such as "eng".
    pub code: String,
}

/// Everything that can be read here, sorted by name. `own` is the folder for more languages.
pub fn languages(engines: &Engines, own: Option<&Path>) -> Vec<Language> {
    let all = [Some(built_in(engines)), own.map(Path::to_owned)];
    let codes = all.iter().flatten().flat_map(|folder| codes_in(folder));
    let codes: BTreeSet<String> = codes.collect();
    let mut languages: Vec<_> = codes
        .into_iter()
        .map(|code| Language {
            name: name_of(&code),
            code,
        })
        .collect();
    languages.sort();
    languages
}

fn built_in(engines: &Engines) -> PathBuf {
    engines.path(Engine::Tesseract).with_file_name("tessdata")
}

fn name_of(code: &str) -> String {
    let known = NAMES.iter().find(|(known, _)| *known == code);
    known.map_or(code, |(_, name)| name).to_owned()
}

/// The files with a simple name. The names go to Tesseract joined with "+", so nothing else is
/// taken.
fn codes_in(folder: &Path) -> Vec<String> {
    let Ok(files) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let code = |path: PathBuf| {
        let code = path.file_stem()?.to_str()?;
        let simple = code.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        let right = path.extension()? == EXTENSION && simple && code != TURNS && path.is_file();
        right.then(|| code.to_owned())
    };
    files
        .flatten()
        .filter_map(|file| code(file.path()))
        .collect()
}

/// The languages of one job in the form that Tesseract wants: one folder, and names with a "+".
pub(crate) struct Chosen {
    pub folder: PathBuf,
    pub names: String,
    /// The folder, if it was made for this job.
    _made: Option<TempDir>,
}

pub(crate) fn choose(
    engines: &Engines,
    own: Option<&Path>,
    codes: &[String],
) -> Result<Chosen, Problem> {
    let ours = built_in(engines);
    let (here, theirs) = (codes_in(&ours), own.map(codes_in).unwrap_or_default());
    if codes.is_empty() {
        return Err(Problem::NoLanguage("a language".into()));
    }
    if let Some(code) = codes
        .iter()
        .find(|c| !here.contains(c) && !theirs.contains(c))
    {
        return Err(Problem::NoLanguage(name_of(code)));
    }
    let names = codes.join("+");
    let foreign: Vec<_> = codes.iter().filter(|code| !here.contains(code)).collect();
    let Some(own) = own.filter(|_| !foreign.is_empty()) else {
        return Ok(Chosen {
            folder: ours,
            names,
            _made: None,
        });
    };
    // Tesseract knows only one folder, so the files meet in a new one.
    let made = tempfile::Builder::new()
        .prefix("languages")
        .tempdir_in(engines.scratch())?;
    for code in codes {
        let from = if foreign.contains(&code) { own } else { &ours };
        let file = format!("{code}.{EXTENSION}");
        fs::copy(from.join(&file), made.path().join(&file))?;
    }
    Ok(Chosen {
        folder: made.path().to_owned(),
        names,
        _made: Some(made),
    })
}
