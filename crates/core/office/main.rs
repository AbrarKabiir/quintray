//! `quintray-office`: the only program that uses Word, Excel and PowerPoint. What it does is in
//! `quintray_core::office::driver`.

use std::env;
use std::process::ExitCode;

fn main() -> ExitCode {
    quintray_core::process::crash_in_private();
    let args: Vec<_> = env::args_os().skip(1).collect();
    quintray_core::office::driver::main(&args)
}
