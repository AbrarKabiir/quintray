//! Stands between Quintray and a real engine, and spoils what the engine makes.

use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};
use std::{env, iter};

/// What the note beside this program says: how to lie, the real engine, and another original.
pub struct Orders {
    lie: String,
    real: PathBuf,
    other: PathBuf,
}

pub fn orders() -> Option<Orders> {
    let note = env::current_exe().ok()?.with_extension("lie");
    let note = fs::read_to_string(note).ok()?;
    let mut lines = note.lines();
    Some(Orders {
        lie: lines.next()?.to_owned(),
        real: lines.next()?.into(),
        other: lines.next().unwrap_or_default().into(),
    })
}

/// Where the new file goes. Every other call only looks at something.
enum Target {
    /// ImageMagick writes to its standard output.
    Output,
    /// FFmpeg gets a name.
    File(PathBuf),
    /// qpdf reads its orders from a list. The new file is in its last line.
    List(PathBuf),
    /// `quintray-pages` puts drawn pages into a folder.
    Folder(PathBuf),
}

fn target(args: &[OsString]) -> Option<Target> {
    let last = args.last()?.to_string_lossy();
    if let Some(path) = last.strip_prefix("file:") {
        return Some(Target::File(path.into()));
    }
    if let Some(list) = last.strip_prefix('@') {
        let list = fs::read_to_string(list).ok()?;
        return Some(Target::List(list.lines().last()?.into()));
    }
    if args.first()? == "draw" {
        return Some(Target::Folder(args.get(args.len() - 2)?.into()));
    }
    (last.ends_with(":-") && last != "info:-").then_some(Target::Output)
}

pub fn tell(orders: &Orders) -> io::Result<ExitCode> {
    let mut args: Vec<OsString> = env::args_os().skip(1).collect();
    if orders.lie == "HangWithChip" && args.iter().any(|a| a == "h264_qsv") {
        // The test counts how often the chip was asked.
        let mut asked = File::options()
            .create(true)
            .append(true)
            .open(env::current_exe()?.with_extension("asked"))?;
        asked.write_all(b"once\n")?;
        hang_and_talk(Duration::from_secs(60));
        return Ok(ExitCode::SUCCESS);
    }
    let mut real = Command::new(&orders.real);
    if let Some(folder) = orders.real.parent() {
        real.current_dir(folder);
        real.env("MAGICK_CONFIGURE_PATH", folder);
    }
    let Some(target) = target(&args) else {
        return pass_on(real.args(&args));
    };
    match orders.lie.as_str() {
        // A page that was never drawn is not even named, so there the lie is an empty picture.
        "Empty" if !matches!(target, Target::Folder(_)) => return Ok(ExitCode::SUCCESS),
        "Other" if !matches!(target, Target::Folder(_) | Target::List(_)) => {
            real.stdin(File::open(&orders.other)?);
        }
        "Format" => use_another_format(&mut args, &target),
        "Green" => paint_green(&mut args),
        _ => {}
    }
    real.args(&args);
    let spoil = |bytes: Vec<u8>| spoil(&orders.lie, bytes);
    match target {
        Target::Output => {
            if orders.lie != "Other" {
                real.stdin(Stdio::inherit());
            }
            let said = real.stderr(Stdio::inherit()).output()?;
            io::stdout().write_all(&spoil(said.stdout))?;
            Ok(ExitCode::SUCCESS)
        }
        Target::File(path) => {
            let code = pass_on(&mut real)?;
            fs::write(&path, spoil(fs::read(&path)?))?;
            Ok(code)
        }
        Target::List(path) => {
            let code = pass_on(&mut real)?;
            instead(orders, &path)?;
            Ok(code)
        }
        Target::Folder(folder) => {
            let code = pass_on(&mut real)?;
            for picture in fs::read_dir(folder)? {
                instead(orders, &picture?.path())?;
            }
            Ok(code)
        }
    }
}

/// Spoils a file, or puts something else in its place.
fn instead(orders: &Orders, path: &Path) -> io::Result<()> {
    let bytes = match orders.lie.as_str() {
        "Empty" => Vec::new(),
        "Other" => fs::read(&orders.other)?,
        lie => spoil(lie, fs::read(path)?),
    };
    fs::write(path, bytes)
}

pub fn hang_and_talk(time: Duration) {
    let start = Instant::now();
    while start.elapsed() < time {
        println!("frame=2\nout_time_us=33333");
        sleep(Duration::from_millis(250));
    }
}

fn pass_on(real: &mut Command) -> io::Result<ExitCode> {
    let code = real.status()?.code();
    Ok(code
        .and_then(|c| u8::try_from(c).ok())
        .map_or(ExitCode::FAILURE, ExitCode::from))
}

fn spoil(lie: &str, mut bytes: Vec<u8>) -> Vec<u8> {
    let part = |percent: usize| bytes.len() * percent / 100;
    let (middle, end) = (part(40), part(70));
    match lie {
        "Cut" => bytes.truncate(end),
        "Corrupt" => {
            let rubbish = iter::successors(Some(7_u32), |n| Some(n.wrapping_mul(69069) + 1));
            for (byte, r) in bytes[middle..end].iter_mut().zip(rubbish) {
                *byte = (r >> 24) as u8;
            }
        }
        _ => {}
    }
    bytes
}

/// Some graphics chips do this and report success.
fn paint_green(args: &mut [OsString]) {
    let filters = ["-filter:0", "-filter_complex"];
    if let Some(place) = args.iter().position(|a| filters.iter().any(|f| a == f)) {
        let filter = args[place + 1].to_string_lossy();
        let green = "scale=iw:ih,drawbox=color=green:t=fill";
        args[place + 1] = match filter.split_once(']') {
            Some((input, rest)) => format!("{input}]{green},{rest}").into(),
            None => format!("{filter},{green}").into(),
        };
    }
}

/// A container that can hold the same streams.
fn use_another_format(args: &mut [OsString], target: &Target) {
    let place = match target {
        Target::Output => args.len() - 1,
        _ => args.len() - 2,
    };
    let other = match args[place].to_string_lossy().as_ref() {
        "png:-" => "tiff:-",
        name if name.ends_with(":-") => "png:-",
        "mp4" | "matroska" => "mov",
        "mov" | "ipod" | "mp3" => "mp4",
        "webm" => "matroska",
        "flac" => "ogg",
        "ogg" => "matroska",
        "wav" => "aiff",
        _ => "nut",
    };
    args[place] = other.into();
}
