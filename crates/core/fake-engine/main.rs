//! Stands in for an engine in tests. The first argument says how it behaves. It is never shipped.

use std::fs::File;
use std::io::{self, Read, Write};
use std::mem::ManuallyDrop;
use std::os::windows::io::{AsRawHandle, FromRawHandle};
use std::process::ExitCode;
use std::thread::sleep;
use std::time::{Duration, Instant};
use std::{env, iter};

use quintray_core::convert::Request;
use quintray_core::engines::Engines;
use quintray_core::formats::Format;
use quintray_core::office::to_pdf::OfficePdf;
use quintray_core::process::{
    Cancel, Run, crash_in_private, reports_crashes, stop_engines_with_us,
};
use quintray_core::queue::{Job, Limits, Queue, State};
use quintray_core::session::Session;

mod fill;
mod lie;

fn main() -> io::Result<ExitCode> {
    if let Some(orders) = lie::orders() {
        return lie::tell(&orders);
    }
    let args: Vec<String> = env::args().skip(1).collect();
    let number = |i: usize| args.get(i).and_then(|n| n.parse().ok()).unwrap_or(0);
    match args.first().map_or("", String::as_str) {
        "say-args" => {
            for arg in args.iter().skip(1) {
                println!("{arg}");
            }
        }
        "read-input" => {
            let mut bytes = Vec::new();
            io::stdin().read_to_end(&mut bytes)?;
            println!("{}", bytes.len());
            println!(
                "{}",
                if can_write_to_input() {
                    "changed it"
                } else {
                    "refused"
                }
            );
        }
        "copy" => {
            io::copy(&mut io::stdin(), &mut io::stdout())?;
        }
        "tick" => {
            for i in 0..number(1) {
                println!("tick {i}");
                sleep(Duration::from_millis(number(2)));
            }
        }
        "noise" => {
            let line = [b'x'; 1000];
            for _ in 0..3000 {
                io::stderr().write_all(&line)?;
                io::stdout().write_all(&line)?;
            }
        }
        "fail" => {
            eprintln!("moov atom not found");
            return Ok(ExitCode::from(3));
        }
        "folder" => println!("{}", env::current_dir()?.display()),
        // Takes so many megabytes, and really uses them.
        "eat" => {
            let mut all = Vec::new();
            for i in 1..=number(1) {
                all.push(vec![1_u8; 1 << 20]);
                println!("{i}");
            }
            println!("full after {}", all.len());
        }
        "hang" => {
            println!("{}", std::process::id());
            sleep(Duration::from_secs(600));
        }
        // What FFmpeg does when the graphics chip hangs: the same line again and again.
        "hang-and-talk" => lie::hang_and_talk(Duration::from_millis(number(1))),
        // A film on a slow drive: hardly any work for the processor.
        "read-slowly" => {
            let start = Instant::now();
            let mut bytes = vec![0; 64 * 1024];
            while start.elapsed() < Duration::from_millis(number(1)) {
                File::open(env::current_exe()?)?.read_exact(&mut bytes)?;
                sleep(Duration::from_millis(50));
            }
        }
        "work-silently" => {
            let start = Instant::now();
            while start.elapsed() < Duration::from_millis(number(1)) {}
        }
        "reports-crashes" => println!("{}", reports_crashes()),
        // Starts an engine after the promise that no crash is reported.
        "crash-in-private" => {
            crash_in_private();
            let engine = Run::new(env::current_exe()?).args(["reports-crashes"]);
            let _ = engine.lines(&Cancel::default(), |line| println!("{line}"));
        }
        // A small Quintray with one engine that never ends.
        "be-quintray" => {
            stop_engines_with_us()?;
            let engine = Run::new(env::current_exe()?).args(["hang"]);
            let _ = engine.lines(&Cancel::default(), |line| println!("{line}"));
        }
        // The same with two real jobs: "convert-to-webm data input folder".
        "convert-to-webm" => {
            stop_engines_with_us()?;
            let session = Session::start(args[1].as_ref())?;
            let engines = Engines::find().with_scratch(session.scratch());
            let queue = Queue::new(engines, Limits::for_this_pc(), session.history(), |job| {
                if job.state == State::Running(0.0) {
                    println!("running");
                }
            });
            let request = Request {
                input: args[2].clone().into(),
                to: Format::Webm,
                folder: args[3].clone().into(),
                smallest: false,
            };
            queue.add(vec![request; 2]);
            queue.wait();
        }
        // A job for Microsoft Office: "use-office data input folder".
        "use-office" => {
            stop_engines_with_us()?;
            let session = Session::start(args[1].as_ref())?;
            let engines = Engines::find().with_scratch(session.scratch());
            let say = |job: &Job| {
                if matches!(job.state, State::Running(share) if share > 0.0) {
                    println!("running");
                }
            };
            let queue = Queue::new(engines, Limits::for_this_pc(), session.history(), say);
            queue.add(vec![OfficePdf {
                input: args[2].clone().into(),
                microsoft: true,
                folder: args[3].clone().into(),
            }]);
            queue.wait();
        }
        // A job with many new files, stopped in the middle: "fill-a-folder data folder".
        "fill-a-folder" => {
            let session = Session::start(args[1].as_ref())?;
            let queue = Queue::new(
                Engines::find(),
                Limits::for_this_pc(),
                session.history(),
                |_| {},
            );
            queue.add(vec![fill::Fill {
                folder: args[2].clone().into(),
            }]);
            queue.wait();
        }
        other => {
            eprintln!("unknown: {other}");
            return Ok(ExitCode::FAILURE);
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// Tries to write through the handle that the engine was given for reading.
fn can_write_to_input() -> bool {
    #![allow(unsafe_code)]
    // SAFETY: the handle is open for as long as this program runs, and ManuallyDrop keeps it open.
    let mut input =
        ManuallyDrop::new(unsafe { File::from_raw_handle(io::stdin().as_raw_handle()) });
    input
        .write_all(&iter::repeat_n(b'!', 10).collect::<Vec<u8>>())
        .is_ok()
}
