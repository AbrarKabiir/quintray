//! The commands that make files ready to be sent.

use std::collections::BTreeSet;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use quintray_core::fit::Fit;
use quintray_core::limits::{self, Limit};
use quintray_core::pack::{Pack, fill};
use quintray_core::pack_list::list;
use quintray_core::process::Cancel;
use quintray_core::session::data_folder;

use crate::papers::Place;
use crate::{Tasks, task, work};

/// A size such as "10mb", or the name of a limit. A part of the name is enough.
pub fn limit(text: &str) -> Result<Limit, String> {
    if text.starts_with(|c: char| c.is_ascii_digit()) {
        let bytes = limits::size_from(text)
            .ok_or_else(|| format!("{text} is not a size such as 10mb or 800kb"))?;
        if bytes < 1000 {
            return Err(format!("{text} is too small for any file"));
        }
        return Ok(Limit {
            name: text.to_owned(),
            bytes: Some(bytes),
            width: None,
        });
    }
    let mut known = limits::load(&data_folder());
    let wanted = text.trim().to_lowercase();
    let is_exact = |limit: &Limit| limit.name.to_lowercase() == wanted;
    if known.iter().any(is_exact) {
        known.retain(is_exact);
    } else {
        known.retain(|limit| limit.name.to_lowercase().contains(&wanted));
    }
    let names: Vec<_> = known.iter().map(|limit| limit.name.as_str()).collect();
    match names[..] {
        [] => Err(format!(
            "There is no limit {text}. \"quintray limits\" lists them"
        )),
        [_] => Ok(known.swap_remove(0)),
        _ => Err(format!("{text} could be {}", names.join(" or "))),
    }
}

pub fn fit(
    files: Vec<PathBuf>,
    limit: Option<&Limit>,
    clean: bool,
    or_smallest: bool,
    place: &Place,
) -> Tasks {
    let one = |input: PathBuf| Fit {
        folder: place.of(&input),
        input,
        limit: limit.cloned(),
        clean,
        or_smallest,
    };
    files.into_iter().map(|file| task(one(file))).collect()
}

pub fn list_limits() -> io::Result<ExitCode> {
    let mut out = io::stdout().lock();
    for limit in limits::load(&data_folder()) {
        writeln!(out, "{:<20}  {}", limit.name, limit.in_words())?;
    }
    Ok(ExitCode::SUCCESS)
}

/// What somebody said about an assignment.
pub struct Assignment {
    pub root: PathBuf,
    pub name: Option<String>,
    pub limit: Option<Limit>,
    pub put_back: Vec<PathBuf>,
    pub only_list: bool,
}

pub fn pack(wish: Assignment, place: &Place) -> io::Result<ExitCode> {
    let failed = |why: &dyn std::fmt::Display| {
        eprintln!("{why}");
        Ok(ExitCode::FAILURE)
    };
    let own_name = wish.root.file_name().unwrap_or_default().to_string_lossy();
    let name = match fill(wish.name.as_deref().unwrap_or(&own_name), &|_| None) {
        Ok(name) => name,
        Err(why) => return failed(&why),
    };
    let put_back: BTreeSet<PathBuf> = wish.put_back.iter().map(|path| plain(path)).collect();
    let found = match list(&wish.root, &put_back, &Cancel::default()) {
        Ok(found) => found,
        Err(why) => return failed(&why),
    };
    for entry in &found.entries {
        if let Some(reason) = &entry.left_out {
            eprintln!("{}: {}", entry.path.display(), reason.in_words());
        }
    }
    if wish.only_list {
        let mut out = io::stdout().lock();
        for entry in found.packed() {
            writeln!(out, "{}", entry.path.display())?;
        }
        return Ok(ExitCode::SUCCESS);
    }
    work(vec![task(Pack {
        folder: place.of(&wish.root),
        root: wish.root,
        name,
        put_back,
        most: wish.limit.and_then(|limit| limit.bytes),
    })])
}

/// "./bin/" and "bin" are the same.
fn plain(path: &Path) -> PathBuf {
    path.components()
        .filter(|part| matches!(part, std::path::Component::Normal(_)))
        .collect()
}
