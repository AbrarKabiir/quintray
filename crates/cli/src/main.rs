//! Quintray on the command line. New files go to standard output, everything else to standard error.

use std::io::{self, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use clap::{Parser, Subcommand};
use quintray_core::convert::Request;
use quintray_core::engines::{Chip, Engine, Engines};
use quintray_core::formats::Format;
use quintray_core::history::{Outcome, Record};
use quintray_core::languages::languages;
use quintray_core::office::App;
use quintray_core::process::{crash_in_private, stop_engines_with_us};
use quintray_core::queue::{Job, Limits, Queue, State, Task};
use quintray_core::session::{Session, data_folder};
use quintray_core::study::practice::Topic;

use papers::{Microsoft, Pictures, Place, Range};
use quintray_core::limits::Limit;
use share::Assignment;

mod find;
mod papers;
mod said;
mod share;
mod star;
mod study;

/// What a program returns after Ctrl+C.
const STOPPED: u8 = 130;

/// Convert files and work with documents on this PC. Nothing is uploaded, and your originals are never changed.
#[derive(Debug, Parser)]
#[command(name = "quintray", version = quintray_core::VERSION, arg_required_else_help = true)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Make new files in another format
    Convert {
        /// The files. * and ? stand for any letters: *.heic
        #[arg(required = true)]
        files: Vec<PathBuf>,
        /// The new format, such as jpg or mp4
        #[arg(long, value_parser = format)]
        to: Format,
        #[command(flatten)]
        place: Place,
        /// Take more time to make a smaller video
        #[arg(long)]
        smallest: bool,
    },
    /// Put PDFs together, in this order
    Join {
        #[arg(required = true, num_args = 2..)]
        files: Vec<PathBuf>,
        #[command(flatten)]
        place: Place,
    },
    /// Make a new PDF from some pages of another one: in a new order, turned, or fewer
    Arrange {
        file: PathBuf,
        /// The pages of the new PDF in their order, such as 3,1-2
        #[arg(long, required = true, value_delimiter = ',', value_parser = Range::parse)]
        keep: Vec<Range>,
        /// Turn pages to the right, such as 2:90 or 1-3:180
        #[arg(long, value_delimiter = ',', value_parser = papers::turn)]
        turn: Vec<(Range, u16)>,
        #[command(flatten)]
        place: Place,
    },
    /// Cut a PDF into several
    Split {
        file: PathBuf,
        /// So many pages in each new PDF
        #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(u32).range(1..))]
        every: u32,
        /// Or these pages: 1-3,4-10 makes two PDFs
        #[arg(long, value_delimiter = ',', value_parser = Range::parse, conflicts_with = "every")]
        at: Vec<Range>,
        #[command(flatten)]
        place: Place,
    },
    /// Make a PDF smaller
    Shrink {
        #[arg(required = true)]
        files: Vec<PathBuf>,
        /// Photos lose some sharpness
        #[arg(long)]
        smallest: bool,
        #[command(flatten)]
        place: Place,
    },
    /// Turn the pages of a PDF into pictures
    Pictures {
        file: PathBuf,
        #[arg(long, value_enum, default_value_t = Pictures::Png)]
        to: Pictures,
        /// Dots for each inch. 150 is good for a screen, 300 for paper
        #[arg(long, default_value_t = 150, value_parser = clap::value_parser!(u32).range(36..=600))]
        dpi: u32,
        /// Only these pages, such as 1-3,7
        #[arg(long, value_delimiter = ',', value_parser = Range::parse)]
        pages: Vec<Range>,
        #[command(flatten)]
        place: Place,
    },
    /// Make PDFs. Pictures become one PDF together, and each Office file its own
    ToPdf {
        #[arg(required = true)]
        files: Vec<PathBuf>,
        #[command(flatten)]
        microsoft: Microsoft,
        #[command(flatten)]
        place: Place,
    },
    /// Turn PDFs into Word documents. This needs Microsoft Word
    ToWord {
        #[arg(required = true)]
        files: Vec<PathBuf>,
        #[command(flatten)]
        microsoft: Microsoft,
        #[command(flatten)]
        place: Place,
    },
    /// Read the printed words of scans and photos. Several files become one text
    Read {
        #[arg(required = true)]
        files: Vec<PathBuf>,
        /// What it is written in. "quintray languages" lists them: eng,ben
        #[arg(long, value_delimiter = ',', default_value = "eng")]
        language: Vec<String>,
        /// Make a PDF that looks like the scan, with words to search and to copy
        #[arg(long)]
        pdf: bool,
        #[command(flatten)]
        place: Place,
    },
    /// Make photos, PDFs and videos fit under a limit
    Fit {
        #[arg(required = true)]
        files: Vec<PathBuf>,
        /// A size such as 10mb, or a name from "quintray limits": whatsapp
        #[arg(long, value_parser = share::limit)]
        under: Limit,
        /// If it cannot get that small, save the smallest one
        #[arg(long)]
        or_smallest: bool,
        /// Take out place, time and camera as well
        #[arg(long)]
        clean: bool,
        #[command(flatten)]
        place: Place,
    },
    /// Take place, time and camera out of photos and videos
    Clean {
        #[arg(required = true)]
        files: Vec<PathBuf>,
        #[command(flatten)]
        place: Place,
    },
    /// Put a folder into a ZIP to hand it in, without secrets and without what programs make again
    Pack {
        #[arg(value_name = "FOLDER")]
        folder_to_pack: PathBuf,
        /// The name of the ZIP. Without this, the name of the folder
        #[arg(long)]
        name: Option<String>,
        /// Do not save it when it is larger than this: 10mb, or a name from "quintray limits"
        #[arg(long, value_parser = share::limit)]
        under: Option<Limit>,
        /// Pack these too, although Quintray would leave them out: bin,keys/server.pem
        #[arg(long, value_delimiter = ',')]
        put_back: Vec<PathBuf>,
        /// Only show what would be in it
        #[arg(long)]
        list: bool,
        #[command(flatten)]
        place: Place,
    },
    /// Show the limits of apps and portals
    Limits,
    /// Find words in your files. Quotation marks look for a whole phrase
    Find {
        #[arg(required = true)]
        words: Vec<String>,
        /// How many files at most
        #[arg(long, default_value_t = 20, value_parser = clap::value_parser!(u16).range(1..=1000))]
        most: u16,
    },
    /// Show or change the folders in which "find" looks
    Folders {
        #[command(subcommand)]
        what: Option<find::Folders>,
    },
    /// Read what is new or changed in these folders
    Index {
        /// What photos and scans are written in: eng,ben. Kept for the next time. "quintray languages"
        /// lists them
        #[arg(long, value_delimiter = ',')]
        language: Vec<String>,
        /// In a chat, is 3/4 the third of April?
        #[arg(long, value_parser = find::yes_or_no, value_name = "yes|no")]
        day_first: Option<bool>,
        /// Name the files that are left out, and why
        #[arg(long)]
        left_out: bool,
    },
    /// Show how many cards there are today, and work with them
    Cards {
        #[command(subcommand)]
        what: Option<study::Cards>,
    },
    /// Answer questions that are made up on the spot. A wrong answer becomes a card
    Practise {
        /// numbers, floats, subnets or truth-tables. Without one, all of them in turn
        #[arg(value_parser = study::topic)]
        topic: Option<Topic>,
        /// How many questions
        #[arg(long, default_value_t = 10)]
        count: u32,
        /// The same number asks the same questions again
        #[arg(long)]
        seed: Option<u64>,
    },
    /// List the deadlines, the next one first
    Deadlines {
        #[command(subcommand)]
        what: Option<study::Deadlines>,
    },
    /// Show which languages can be read
    Languages,
    /// Show what each format can become
    Formats,
    /// Show the programs that do the work, and test the graphics chip
    Engines,
    /// Show what was converted, the newest first
    History {
        /// How many lines
        #[arg(long, default_value_t = 20)]
        last: u32,
        /// Forget the list. No file is deleted
        #[arg(long)]
        clear: bool,
    },
}

fn format(word: &str) -> Result<Format, String> {
    Format::from_extension(word.trim_start_matches('.')).ok_or_else(|| {
        format!("Quintray does not know {word}. \"quintray formats\" lists what it knows")
    })
}

fn main() -> ExitCode {
    crash_in_private();
    match run(Cli::parse().command) {
        Ok(code) => code,
        // Whoever reads the output has gone, such as `more` after a Q.
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("Something in Windows went wrong: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run(command: Command) -> io::Result<ExitCode> {
    match command {
        Command::Convert {
            files,
            to,
            place,
            smallest,
        } => each(&files, |files| {
            let request = |input: PathBuf| Request {
                folder: place.of(&input),
                input,
                to,
                smallest,
            };
            files.into_iter().map(|f| task(request(f))).collect()
        }),
        Command::Join { files, place } => together(&files, |f| vec![papers::join(f, &place)]),
        Command::Arrange {
            file,
            keep,
            turn,
            place,
        } => work(vec![papers::arrange(absolute(&file), &keep, &turn, &place)]),
        Command::Split {
            file,
            every,
            at,
            place,
        } => work(vec![papers::split(absolute(&file), every, &at, &place)]),
        Command::Shrink {
            files,
            smallest,
            place,
        } => each(&files, |files| papers::shrink(files, smallest, &place)),
        Command::Pictures {
            file,
            to,
            dpi,
            pages,
            place,
        } => work(vec![papers::pictures(
            absolute(&file),
            to,
            dpi,
            &pages,
            &place,
        )]),
        Command::ToPdf {
            files,
            microsoft,
            place,
        } => together(&files, |files| {
            papers::to_pdf(files, microsoft.allow_microsoft, &place)
        }),
        Command::ToWord {
            files,
            microsoft,
            place,
        } => each(&files, |files| {
            papers::to_word(files, microsoft.allow_microsoft, &place)
        }),
        Command::Read {
            files,
            language,
            pdf,
            place,
        } => together(&files, |files| {
            vec![papers::read(files, language, own_languages(), pdf, &place)]
        }),
        Command::Fit {
            files,
            under,
            or_smallest,
            clean,
            place,
        } => each(&files, |files| {
            share::fit(files, Some(&under), clean, or_smallest, &place)
        }),
        Command::Clean { files, place } => {
            each(&files, |files| share::fit(files, None, true, false, &place))
        }
        Command::Pack {
            folder_to_pack,
            name,
            under,
            put_back,
            list,
            place,
        } => share::pack(
            Assignment {
                root: absolute(&folder_to_pack),
                name,
                limit: under,
                put_back,
                only_list: list,
            },
            &place,
        ),
        Command::Limits => share::list_limits(),
        Command::Find { words, most } => find::find(&words, most.into()),
        Command::Folders { what } => find::folders(what),
        Command::Index {
            language,
            day_first,
            left_out,
        } => find::index(language, day_first, left_out),
        Command::Cards { what } => study::cards(what),
        Command::Practise { topic, count, seed } => study::practise(topic, count, seed),
        Command::Deadlines { what } => study::deadlines(what),
        Command::Languages => list_languages(),
        Command::Formats => formats(),
        Command::Engines => engines(),
        Command::History { last, clear } => history(last, clear),
    }
}

fn absolute(path: &Path) -> PathBuf {
    std::path::absolute(path).unwrap_or_else(|_| path.to_owned())
}

fn folder_of(file: &Path) -> PathBuf {
    file.parent().unwrap_or(file).to_owned()
}

fn task(task: impl Task + 'static) -> Arc<dyn Task> {
    Arc::new(task)
}

/// A folder for more languages, beside the settings and the history.
fn own_languages() -> PathBuf {
    data_folder().join("languages")
}

type Tasks = Vec<Arc<dyn Task>>;

/// Every file is a job of its own, so a missing one stops only itself.
fn each(files: &[PathBuf], tasks: impl FnOnce(Vec<PathBuf>) -> Tasks) -> io::Result<ExitCode> {
    let (files, complete) = found(files);
    let code = work(tasks(files))?;
    Ok(if complete { code } else { ExitCode::FAILURE })
}

/// Several files become one. Without one of them the result would be wrong, so nothing is made.
fn together(files: &[PathBuf], tasks: impl FnOnce(Vec<PathBuf>) -> Tasks) -> io::Result<ExitCode> {
    match found(files) {
        (files, true) => work(tasks(files)),
        (_, false) => Ok(ExitCode::FAILURE),
    }
}

/// The files with their whole paths, because the history is read from other folders too, and whether
/// every pattern matched one.
fn found(files: &[PathBuf]) -> (Vec<PathBuf>, bool) {
    let (files, missing) = star::expand(files);
    for pattern in &missing {
        eprintln!("No file matches {}", pattern.display());
    }
    let files = files.iter().map(|file| absolute(file)).collect();
    (files, missing.is_empty())
}

fn work(tasks: Tasks) -> io::Result<ExitCode> {
    let all = tasks.len();
    if all == 0 {
        return Ok(ExitCode::FAILURE);
    }

    stop_engines_with_us()?;
    let session = Session::start_somehow(&data_folder());
    let engines = Engines::find().with_scratch(session.scratch());
    let tells = io::stderr().is_terminal();
    let queue = Queue::new(
        engines,
        Limits::for_this_pc(),
        session.history(),
        move |job| report(job, tells),
    );
    let queue = Arc::new(queue);
    let stopped = Arc::new(AtomicBool::new(false));
    let on_ctrl_c = {
        let (queue, stopped) = (Arc::downgrade(&queue), Arc::clone(&stopped));
        move || {
            stopped.store(true, Ordering::Relaxed);
            if let Some(queue) = queue.upgrade() {
                queue.cancel_all();
            }
        }
    };
    ctrlc::set_handler(on_ctrl_c).map_err(io::Error::other)?;

    queue.add(tasks);
    queue.wait();
    let ready = |job: &Job| matches!(job.state, State::Done(_));
    let ready = queue.jobs().iter().filter(|job| ready(job)).count();
    match (ready, all) {
        (1, 1) => eprintln!("Your file is ready."),
        (_, 1) => eprintln!("Your file is not ready."),
        _ => eprintln!("{ready} of {all} are ready."),
    }
    Ok(if stopped.load(Ordering::Relaxed) {
        ExitCode::from(STOPPED)
    } else if ready == all {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

/// One line when a job ends, and on a screen also how far it is.
fn report(job: &Job, tells: bool) {
    let first = job.task.inputs().first().and_then(|path| path.file_name());
    let name = first.unwrap_or_default().to_string_lossy();
    // Wipes the line that shows the progress.
    let wipe = if tells { "\r\x1b[K" } else { "" };
    match &job.state {
        State::Running(share) if tells => {
            eprint!("{wipe}{name}: {:.0}%", share * 100.0);
            let _ = io::stderr().flush();
        }
        State::Verifying if tells => {
            eprint!("{wipe}{name}: checking the new file");
            let _ = io::stderr().flush();
        }
        State::Done(done) => {
            eprint!("{wipe}");
            for note in &done.notes {
                eprintln!("{name}: {note}");
            }
            for line in done.report.iter().flat_map(papers::missing) {
                eprintln!("{name}: {line}");
            }
            let _ = writeln!(io::stdout(), "{}", done.path.display());
        }
        State::Failed { reason, next, .. } => {
            eprintln!("{wipe}{name}: {reason}");
            if let Some(advice) = papers::advice(*next, &name) {
                eprintln!("{advice}");
            }
        }
        State::Cancelled => eprintln!("{wipe}{name}: Cancelled."),
        State::Queued | State::Running(_) | State::Verifying => {}
    }
}

fn list_languages() -> io::Result<ExitCode> {
    let own = own_languages();
    let mut out = io::stdout().lock();
    for language in languages(&Engines::find(), Some(&own)) {
        writeln!(out, "{:<8} {}", language.code, language.name)?;
    }
    eprintln!(
        "For more, put a .traineddata file of Tesseract into {}",
        own.display()
    );
    Ok(ExitCode::SUCCESS)
}

fn formats() -> io::Result<ExitCode> {
    let mut out = io::stdout().lock();
    for from in Format::ALL {
        let targets: Vec<_> = from.targets().into_iter().map(Format::name).collect();
        if !targets.is_empty() {
            writeln!(out, "{:<5} {}", from.name(), targets.join(", "))?;
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn engines() -> io::Result<ExitCode> {
    let engines = Engines::find();
    let mut out = io::stdout().lock();
    let mut code = ExitCode::SUCCESS;
    for engine in Engine::ALL {
        let version = engines.version(engine).unwrap_or_else(|_| {
            code = ExitCode::FAILURE;
            "missing or does not start".into()
        });
        let path = engines.path(engine);
        writeln!(out, "{:<14} {version}  {}", engine.name(), path.display())?;
    }
    // These do not come with Quintray, so it is no mistake when they are missing.
    let office = engines.office();
    for app in [App::Word, App::Excel, App::PowerPoint] {
        if let Some(path) = office.microsoft(app) {
            let version = office.version(app).unwrap_or_default();
            writeln!(out, "{:<14} {version}  {}", app.name(), path.display())?;
        }
    }
    if let Some(path) = &office.libre {
        writeln!(out, "{:<14} {}", Engine::LibreOffice.name(), path.display())?;
    }
    let chip = engines
        .chip()
        .map_or("none, videos take longer", Chip::name);
    writeln!(out, "{:<14} {chip}", "Graphics chip")?;
    Ok(code)
}

fn history(last: u32, clear: bool) -> io::Result<ExitCode> {
    let history = Session::start_somehow(&data_folder()).history();
    if clear {
        history.clear();
    }
    let records = history.recent(last);
    let mut out = io::stdout().lock();
    if records.is_empty() {
        writeln!(out, "Nothing yet.")?;
    }
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    let now = now.unwrap_or_default().as_secs().cast_signed();
    for Record {
        input,
        outcome,
        ended,
        ..
    } in records
    {
        let result = match outcome {
            Outcome::Done(path) => path.display().to_string(),
            Outcome::Failed(reason) => reason,
            Outcome::Cancelled => "Cancelled".into(),
        };
        let name = input.file_name().unwrap_or_default().to_string_lossy();
        writeln!(out, "{:<12}  {name}: {result}", ago(now - ended))?;
    }
    Ok(ExitCode::SUCCESS)
}

fn ago(seconds: i64) -> String {
    let (minutes, hours, days) = (seconds / 60, seconds / 3600, seconds / 86400);
    match (minutes, hours, days) {
        (..1, ..) => "just now".into(),
        (_, ..1, _) => format!("{minutes} min ago"),
        (_, _, ..1) => format!("{hours} h ago"),
        (_, _, 1) => "1 day ago".into(),
        _ => format!("{days} days ago"),
    }
}
