//! The command lines of Windows hand `*.jpg` to the program as it is, so it is looked up here.

use std::fs;
use std::path::{Path, PathBuf};

/// Replaces every name with `*` or `?` by the files it stands for. Windows does not allow the two in
/// a file name, so nothing else can be meant. The second list holds the ones that match no file.
pub fn expand(paths: &[PathBuf]) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let (mut files, mut missing) = (Vec::new(), Vec::new());
    for path in paths {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if !name.contains(['*', '?']) {
            files.push(path.clone());
            continue;
        }
        let mut found = matching(path.parent().unwrap_or(Path::new("")), &name);
        found.sort();
        if found.is_empty() {
            missing.push(path.clone());
        }
        files.append(&mut found);
    }
    (files, missing)
}

fn matching(folder: &Path, pattern: &str) -> Vec<PathBuf> {
    let here = folder.as_os_str().is_empty();
    let pattern: Vec<char> = pattern.to_lowercase().chars().collect();
    let entries = fs::read_dir(if here { Path::new(".") } else { folder });
    let entries = entries.into_iter().flatten().flatten();
    entries
        .filter(|entry| entry.path().is_file())
        .map(|entry| entry.file_name())
        .filter(|name| {
            let name: Vec<char> = name.to_string_lossy().to_lowercase().chars().collect();
            matches(&pattern, &name)
        })
        .map(|name| folder.join(name))
        .collect()
}

fn matches(pattern: &[char], name: &[char]) -> bool {
    // Where to go on after the last star, if the rest does not fit where it was tried first.
    let mut star = None;
    let (mut p, mut n) = (0, 0);
    while n < name.len() {
        match pattern.get(p) {
            Some('*') => {
                star = Some((p + 1, n));
                p += 1;
            }
            Some(&c) if c == '?' || c == name[n] => {
                p += 1;
                n += 1;
            }
            _ => {
                let Some((after, tried)) = star else {
                    return false;
                };
                star = Some((after, tried + 1));
                p = after;
                n = tried + 1;
            }
        }
    }
    pattern[p..].iter().all(|&c| c == '*')
}

#[cfg(test)]
mod tests {
    use super::matches;

    #[test]
    fn stars_and_question_marks() {
        let fits = |pattern: &str, name: &str| {
            let chars = |text: &str| text.chars().collect::<Vec<_>>();
            matches(&chars(pattern), &chars(name))
        };
        for (pattern, name) in [
            ("*", ""),
            ("*.jpg", "a.b.jpg"),
            ("*a*b", "xaxab"),
            ("?.png", "ভ.png"),
            ("a**", "a"),
        ] {
            assert!(fits(pattern, name), "{pattern} {name}");
        }
        for (pattern, name) in [
            ("?", ""),
            ("*.jpg", "a.jpgx"),
            ("a?c", "ac"),
            ("*a*b", "ab "),
        ] {
            assert!(!fits(pattern, name), "{pattern} {name}");
        }
        // No slow search, however many stars there are.
        assert!(!fits(&"*a".repeat(40), &"a".repeat(39)));
        assert!(!fits(&format!("{}b", "*a".repeat(40)), &"a".repeat(200)));
    }
}
