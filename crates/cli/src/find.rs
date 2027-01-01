//! The commands that search in files.

use std::io::{self, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::Subcommand;
use quintray_core::convert::Problem;
use quintray_core::engines::Engines;
use quintray_core::find::ask::Part;
use quintray_core::find::index::{Place, Results};
use quintray_core::find::library::{CaughtUp, Library, Progress};
use quintray_core::find::photo::Eyes;
use quintray_core::process::{Cancel, stop_engines_with_us};
use quintray_core::session::{Session, data_folder};

use crate::{STOPPED, absolute, own_languages};

#[derive(Debug, Subcommand)]
pub enum Folders {
    /// Search in these folders too. A single file works as well, such as an exported chat
    Add {
        #[arg(required = true)]
        paths: Vec<PathBuf>,
        /// Also read the words on photos and scans. That takes a second or more for each
        #[arg(long)]
        photos: bool,
    },
    /// Do not search in these any more. Their words are deleted, and no file of yours
    Remove {
        #[arg(required = true)]
        paths: Vec<PathBuf>,
    },
    /// Forget every folder and every word. No file of yours is deleted
    Forget,
}

pub fn yes_or_no(text: &str) -> Result<bool, String> {
    match text.to_lowercase().as_str() {
        "yes" | "y" => Ok(true),
        "no" | "n" => Ok(false),
        _ => Err("say yes or no".into()),
    }
}

/// Something that ends the command, in words for the person.
type Said<T> = Result<T, String>;

fn said(error: impl ToString) -> String {
    error.to_string()
}

fn end(result: Said<ExitCode>) -> io::Result<ExitCode> {
    Ok(result.unwrap_or_else(|why| {
        eprintln!("{why}");
        ExitCode::FAILURE
    }))
}

fn open() -> Said<Library> {
    Library::open(&data_folder()).map_err(|error| format!("The index could not be opened: {error}"))
}

pub fn folders(what: Option<Folders>) -> io::Result<ExitCode> {
    let library = match open() {
        Ok(library) => library,
        Err(why) => return end(Err(why)),
    };
    match what {
        None => list(&library),
        Some(Folders::Add { paths, photos }) => {
            let mut code = ExitCode::SUCCESS;
            for path in &paths {
                let added = library.add(&absolute(path)).and_then(|folder| {
                    if photos {
                        library.read_photos(folder.id, true)?;
                    }
                    Ok(folder)
                });
                match added {
                    Ok(folder) => println!("{}", folder.path.display()),
                    Err(why) => {
                        eprintln!("{}: {why}", path.display());
                        code = ExitCode::FAILURE;
                    }
                }
            }
            eprintln!("\"quintray index\" reads what is new.");
            Ok(code)
        }
        Some(Folders::Remove { paths }) => {
            let mut code = ExitCode::SUCCESS;
            for path in &paths {
                let removed = match library.folder_at(&absolute(path)) {
                    Some(folder) => library.remove(folder.id).map_err(said),
                    None => Err("This one is not searched.".to_owned()),
                };
                if let Err(why) = removed {
                    eprintln!("{}: {why}", path.display());
                    code = ExitCode::FAILURE;
                }
            }
            Ok(code)
        }
        Some(Folders::Forget) => end(library
            .forget()
            .map(|()| {
                eprintln!("Forgotten. Your files are where they were.");
                ExitCode::SUCCESS
            })
            .map_err(|error| format!("Not everything could be deleted: {error}"))),
    }
}

fn list(library: &Library) -> io::Result<ExitCode> {
    let mut out = io::stdout().lock();
    let all = library.folders().all;
    if all.is_empty() {
        eprintln!("No folder is searched yet. \"quintray folders add\" adds one.");
    }
    for folder in all {
        let count = library.count(folder.id).unwrap_or_default();
        let mut about = vec![format!("{} files", count.files)];
        if count.skipped > 0 {
            about.push(format!("{} left out", count.skipped));
        }
        if folder.photos {
            about.push("with photos".into());
        } else if count.photos > 0 {
            about.push(format!("{} photos and scans not read", count.photos));
        }
        if !folder.path.exists() {
            about.push("not there now".into());
        }
        writeln!(out, "{}  ({})", folder.path.display(), about.join(", "))?;
    }
    Ok(ExitCode::SUCCESS)
}

/// Reads what is new. `left_out` also names the files that are not searched.
pub fn index(
    languages: Vec<String>,
    day_first: Option<bool>,
    left_out: bool,
) -> io::Result<ExitCode> {
    end(try_to_index(languages, day_first, left_out))
}

fn try_to_index(languages: Vec<String>, day_first: Option<bool>, left_out: bool) -> Said<ExitCode> {
    stop_engines_with_us().map_err(said)?;
    let library = open()?;
    if let Some(yes) = day_first {
        library.day_comes_first(yes).map_err(said)?;
    }
    if library.folders().all.is_empty() {
        return Err("No folder is searched yet. \"quintray folders add\" adds one.".into());
    }
    let session = Session::start_somehow(&data_folder());
    let engines = Engines::find().with_scratch(session.scratch());
    let known = quintray_core::languages::languages(&engines, Some(&own_languages()));
    let is_known = |code: &String| known.iter().any(|language| language.code == *code);
    if let Some(unknown) = languages.iter().find(|code| !is_known(code)) {
        return Err(Problem::NoLanguage(unknown.clone()).to_string());
    }
    library.photos_are_in(&languages).map_err(said)?;
    let eyes = Eyes {
        languages: library.folders().languages,
        own_languages: Some(own_languages()),
    };
    let cancel = Cancel::default();
    let stop = cancel.clone();
    ctrlc::set_handler(move || stop.cancel()).map_err(said)?;
    let tells = io::stderr().is_terminal();
    let result = library.catch_up(&engines, &eyes, &cancel, &mut |news| {
        if tells {
            tell(news);
        }
    });
    if tells {
        eprint!("\r\x1b[K");
    }
    let caught = match result {
        Ok(caught) => caught,
        Err(Problem::Cancelled) => {
            eprintln!("Stopped. The next time it goes on from here.");
            return Ok(ExitCode::from(STOPPED));
        }
        Err(problem) => return Err(problem.to_string()),
    };
    sum_up(&library, &caught, left_out);
    Ok(if caught.too_large.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

fn tell(news: &Progress) {
    /// A line that is too long would break, and then it cannot be wiped away.
    const LONGEST: usize = 50;
    let name = news.now.file_name().unwrap_or_default().to_string_lossy();
    let name: String = name.chars().take(LONGEST).collect();
    let next = news.total.min(news.done + 1);
    eprint!("\r\x1b[K{next} of {}: {name}", news.total);
    let _ = io::stderr().flush();
}

fn sum_up(library: &Library, caught: &CaughtUp, left_out: bool) {
    let folders = library.folders().all;
    let path_of = |id: &i64| {
        let folder = folders.iter().find(|folder| folder.id == *id);
        folder.map_or(String::new(), |folder| folder.path.display().to_string())
    };
    for id in &caught.missing {
        eprintln!("{}: not there now. What is known of it stays.", path_of(id));
    }
    for id in &caught.too_large {
        eprintln!("{}: {}", path_of(id), Problem::TooManyToSearch);
    }
    let (mut files, mut skipped, mut open) = (0, 0, 0);
    for folder in &folders {
        let count = library.count(folder.id).unwrap_or_default();
        files += count.files;
        skipped += count.skipped;
        open += count.day_or_month;
        if left_out {
            for (path, why) in library.skipped(folder.id).unwrap_or_default() {
                println!("{}: {}", path.display(), why.in_words());
            }
        }
    }
    if open > 0 && library.folders().day_first.is_none() {
        eprintln!(
            "In {open} of your chats, 3/4 can be in March or in April. \
             Say it with --day-first yes or --day-first no."
        );
    }
    eprintln!(
        "{} read, {} gone. {files} files can be searched.",
        caught.read, caught.gone
    );
    if skipped > 0 && !left_out {
        eprintln!("{skipped} are left out. --left-out names them.");
    }
}

pub fn find(words: &[String], most: usize) -> io::Result<ExitCode> {
    let asked = words.join(" ");
    let results = match open().and_then(|library| library.search(&asked, most).map_err(said)) {
        Ok(results) => results,
        Err(why) => return end(Err(why)),
    };
    let mut out = io::stdout().lock();
    let colours = out.is_terminal();
    for hit in &results.hits {
        line(&mut out, &hit.path, &hit.place, &hit.snippet, colours)?;
        for other in &hit.others {
            line(&mut out, &hit.path, &other.place, &other.snippet, colours)?;
        }
    }
    drop(out);
    if results.hits.is_empty() {
        eprintln!("{}", nothing(&results));
        return Ok(ExitCode::FAILURE);
    }
    if results.more {
        eprintln!("There are more files. --most 100 shows up to 100 of them.");
    }
    Ok(ExitCode::SUCCESS)
}

fn nothing(results: &Results) -> String {
    if let Some(instead) = &results.instead {
        return format!("Nothing found. Did you mean {instead}?");
    }
    if results.alone.is_empty() {
        return "Nothing found.".into();
    }
    let alone = results
        .alone
        .iter()
        .map(|(word, files)| format!("{word} ({files})"));
    let alone: Vec<_> = alone.collect();
    format!(
        "Nothing found with all of these words in one place. In so many files is each: {}.",
        alone.join(", ")
    )
}

/// The path, the place and the sentence, with a tab between them. Other programs can cut that.
fn line(
    out: &mut impl Write,
    path: &Path,
    place: &Place,
    snippet: &[Part],
    colours: bool,
) -> io::Result<()> {
    write!(out, "{}\t{}\t", path.display(), place.in_words())?;
    for part in snippet {
        // A file can hold letters that would steer the terminal.
        let text: String = part
            .text
            .chars()
            .map(|c| if c.is_control() { ' ' } else { c })
            .collect();
        if colours && part.marked {
            write!(out, "\x1b[1m{text}\x1b[0m")?;
        } else {
            write!(out, "{text}")?;
        }
    }
    writeln!(out)
}
