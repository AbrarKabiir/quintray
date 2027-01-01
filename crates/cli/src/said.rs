//! What a command says when it ends, in words for the person.

use std::io;
use std::process::ExitCode;

/// A result, or why there is none.
pub type Said<T> = Result<T, String>;

pub fn said(error: impl ToString) -> String {
    error.to_string()
}

pub fn end(result: Said<ExitCode>) -> io::Result<ExitCode> {
    Ok(result.unwrap_or_else(|why| {
        eprintln!("{why}");
        ExitCode::FAILURE
    }))
}

/// Text from a file, without the letters that would steer the terminal or begin a new line.
pub fn one_line(text: &str) -> String {
    let safe = |c: char| if c.is_control() { ' ' } else { c };
    text.chars().map(safe).collect()
}
