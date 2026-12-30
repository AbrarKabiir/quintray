//! The inside of `quintray-office`, the small program that uses Word, Excel and PowerPoint.
//!
//! Windows starts Office, not we. So Office would go on when Quintray dies, and a person could never
//! see it. This program finds the Office that it has caused to start and ties it to itself: when this
//! program ends, for any reason, that Office ends too (ADR 16).
//!
//! One thing counts more: a person's own documents. Windows may hand a document that somebody opens
//! by hand to the Office that we started. As soon as it shows a window, it is theirs, and the tie is
//! cut.

use std::ffi::OsString;
use std::io::{self, Write as _};
use std::os::windows::io::AsHandle as _;
use std::path::{Path, PathBuf};
use std::process::{self, ExitCode};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use windows::Win32::System::Variant::VARIANT;

use super::App;
use super::com::{self, Object, left_out, text};
pub use super::ours::STOPPED;
use super::ours::{Ours, log};
use crate::sys::{self, Tie};

/// PowerPoint runs only once. If the person has it open, it is not touched.
pub const IN_USE: u8 = 4;
/// Office waits for something, perhaps for an answer to a question that nobody can see.
pub const STUCK: u8 = 5;
/// Office does not start.
pub const NO_OFFICE: u8 = 6;

/// How long Office may do nothing at all.
const PATIENCE: Duration = Duration::from_secs(60);
/// How long it may take to close.
const QUIT: Duration = Duration::from_secs(3);
const LOOK: Duration = Duration::from_millis(250);

/// What this program tells Quintray, one line of JSON each.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Line {
    /// The Office that belongs to this job.
    Process(u32),
    /// How many pages the document has, says Office.
    Pages(u32),
    /// The new file is written.
    Saved,
}

/// What Office has to do, once it runs.
type Work<'a> = Box<dyn Fn(&Session) -> Result<(), Trouble> + 'a>;

/// `to-pdf word <input> <output>` or `to-word <input> <output> <the output, printed as a PDF>`.
pub fn main(args: &[OsString]) -> ExitCode {
    let words: Vec<_> = args.iter().map(|arg| arg.to_string_lossy()).collect();
    let words: Vec<_> = words.iter().map(AsRef::as_ref).collect();
    let file = |i: usize| PathBuf::from(&args[i]);
    let (app, job): (_, Work) = match words[..] {
        ["to-pdf", "word", _, _] => (App::Word, Box::new(|s| word_to_pdf(s, &file(2), &file(3)))),
        ["to-pdf", "excel", _, _] => (
            App::Excel,
            Box::new(|s| excel_to_pdf(s, &file(2), &file(3))),
        ),
        ["to-pdf", "powerpoint", _, _] => (
            App::PowerPoint,
            Box::new(|s| slides_to_pdf(s, &file(2), &file(3))),
        ),
        ["to-word", _, _, _] => (
            App::Word,
            Box::new(|s| pdf_to_word(s, &file(1), &file(2), &file(3))),
        ),
        _ => {
            log("unknown order");
            return ExitCode::FAILURE;
        }
    };
    let input = if words[0] == "to-word" {
        file(1)
    } else {
        file(2)
    };
    let ours = Ours::new(app, input);
    ours.listen();
    let done = Session::start(app, &ours).and_then(|session| {
        job(&session)?;
        say(&Line::Saved)?;
        session.end();
        Ok(())
    });
    ours.leave(match done {
        Ok(()) => 0,
        Err(trouble) => {
            log(&trouble.words);
            trouble.code
        }
    })
}

struct Trouble {
    code: u8,
    words: String,
}

impl From<windows::core::Error> for Trouble {
    fn from(error: windows::core::Error) -> Self {
        Trouble {
            code: 1,
            words: format!("{error}"),
        }
    }
}

impl From<io::Error> for Trouble {
    fn from(error: io::Error) -> Self {
        Trouble {
            code: 1,
            words: error.to_string(),
        }
    }
}

fn say(line: &Line) -> io::Result<()> {
    let mut out = io::stdout().lock();
    serde_json::to_writer(&mut out, line)?;
    out.write_all(b"\n")?;
    out.flush()
}

/// An Office of our own.
struct Session {
    app: App,
    office: Object,
    tie: Arc<Tie>,
}

impl Session {
    fn start(app: App, ours: &Arc<Ours>) -> Result<Self, Trouble> {
        com::start()?;
        let in_use = || Trouble {
            code: IN_USE,
            words: format!("{} is open", app.name()),
        };
        // Word and Excel start once more for us. PowerPoint does not.
        if app == App::PowerPoint && !sys::processes(app.program())?.is_empty() {
            return Err(in_use());
        }
        ours.starts();
        let started = Object::create(app.com_name()).map_err(|error| Trouble {
            code: NO_OFFICE,
            words: error.to_string(),
        });
        let tied = started.and_then(|office| {
            let process = process_of(app, &office)?;
            // Somebody was faster than we between the two lines above, or Windows gave us a program
            // that was running already. It is not ours, so it is left as it is.
            if sys::shows_window(process) {
                return Err(in_use());
            }
            Ok((office, Arc::new(Tie::new(process)?)))
        });
        let (office, tie) = tied.inspect_err(|_| ours.does_not_start())?;
        ours.runs(Arc::clone(&tie));
        say(&Line::Process(tie.process()))?;
        watch(Arc::clone(ours), Arc::clone(&tie));
        // 3: never run a macro, and do not ask.
        office.set("AutomationSecurity", 3)?;
        Ok(Session { app, office, tie })
    }

    /// Closes Office. It takes its time, and nobody has to wait: `Ours::leave` ends what is left.
    fn end(self) {
        if self.tie.is_cut() {
            return;
        }
        let list = match self.app {
            App::Word => "Documents",
            App::Excel => "Workbooks",
            App::PowerPoint => "Presentations",
        };
        // A document that is not ours. The person gets the program.
        if self
            .office
            .object(list)
            .and_then(|l| l.number("Count"))
            .is_ok_and(|n| n > 0)
        {
            self.tie.cut();
            let _ = self.office.set("Visible", true);
            return;
        }
        // Word asks whether to save its template otherwise.
        let quit = if self.app == App::Word {
            vec![VARIANT::from(0)]
        } else {
            Vec::new()
        };
        let _ = self.office.call("Quit", quit);
        drop(self.office);
        let start = Instant::now();
        while start.elapsed() < QUIT && self.tie.is_running() {
            thread::sleep(Duration::from_millis(50));
        }
    }
}

/// The process behind an Office object.
fn process_of(app: App, office: &Object) -> Result<u32, Trouble> {
    match app {
        App::Excel => Ok(sys::process_of_window(office.number("Hwnd")? as isize)?),
        // There is never more than one, and there was none before.
        App::PowerPoint => {
            let running = sys::processes(app.program())?;
            running.first().copied().ok_or_else(|| Trouble {
                code: NO_OFFICE,
                words: "PowerPoint is gone".into(),
            })
        }
        // Word has no such number until a document is open. But its hidden window carries any title
        // we like.
        App::Word => {
            let title = format!("quintray {}", process::id());
            office.set("Caption", text(&title))?;
            let process = sys::process_with_title(&title)?;
            office.set("Caption", text(""))?;
            process.ok_or_else(|| Trouble {
                code: NO_OFFICE,
                words: "Word has no window".into(),
            })
        }
    }
}

/// Looks after Office from another thread, because the first one waits for its answers.
fn watch(ours: Arc<Ours>, tie: Arc<Tie>) {
    thread::spawn(move || {
        let mut quiet = Duration::ZERO;
        let mut last = sys::Work::default();
        loop {
            thread::sleep(LOOK);
            if tie.is_cut() || !tie.is_running() {
                return;
            }
            if sys::shows_window(tie.process()) {
                tie.cut();
                return;
            }
            let Ok(work) = sys::work_done(tie.as_handle()) else {
                return;
            };
            // Office that waits still blinks and listens. That is far less than 2 % of a core.
            let busy = work.processor.saturating_sub(last.processor) >= LOOK / 50
                || work.bytes.saturating_sub(last.bytes) > 16_000;
            quiet = if busy { Duration::ZERO } else { quiet + LOOK };
            last = work;
            if quiet >= PATIENCE {
                log("nothing happens in Office");
                ours.leave(STUCK);
            }
        }
    });
}

/// A wrong password on purpose. For a file that needs none it does not matter. For one that does,
/// Office reports an error, and does not ask.
const NO_PASSWORD: &str = "quintray-has-no-password";

fn word_to_pdf(session: &Session, input: &Path, output: &Path) -> Result<(), Trouble> {
    print_in_word(&open_in_word(session, input)?, output)
}

/// Writes a document as a PDF and closes it.
fn print_in_word(document: &Object, output: &Path) -> Result<(), Trouble> {
    // 2: pages.
    let pages = i32::try_from(&document.call("ComputeStatistics", vec![VARIANT::from(2)])?)?;
    say(&Line::Pages(pages.unsigned_abs()))?;
    let options = vec![
        com::path(output),
        VARIANT::from(17),    // PDF
        VARIANT::from(false), // do not open it afterwards
        VARIANT::from(0),     // for printing
        VARIANT::from(0),     // all pages
        VARIANT::from(1),
        VARIANT::from(1),
        VARIANT::from(0),    // without comments and changes
        VARIANT::from(true), // title and author
        VARIANT::from(true),
        VARIANT::from(1),    // bookmarks from the headings
        VARIANT::from(true), // the order for people who listen to it
    ];
    document.call("ExportAsFixedFormat", options)?;
    document.call("Close", vec![VARIANT::from(0)])?;
    Ok(())
}

fn pdf_to_word(
    session: &Session,
    input: &Path,
    output: &Path,
    printed: &Path,
) -> Result<(), Trouble> {
    let document = open_in_word(session, input)?;
    let options = vec![
        com::path(output),
        VARIANT::from(16), // DOCX
        left_out(),
        left_out(),
        VARIANT::from(false), // not in the list of recent files
    ];
    document.call("SaveAs2", options)?;
    document.call("Close", vec![VARIANT::from(0)])?;
    // What a person sees who opens the new document.
    print_in_word(&open_in_word(session, output)?, printed)
}

fn open_in_word(session: &Session, input: &Path) -> Result<Object, Trouble> {
    let word = &session.office;
    // 0: no questions.
    word.set("DisplayAlerts", 0)?;
    let options = vec![
        com::path(input),
        VARIANT::from(false), // do not ask how to convert
        VARIANT::from(true),  // read only
        VARIANT::from(false), // not in the list of recent files
        text(NO_PASSWORD),
        text(""),
        VARIANT::from(false),
        text(""),
        text(""),
        left_out(),
        left_out(),
        VARIANT::from(false), // no window
    ];
    Ok(word.object("Documents")?.open("Open", options)?)
}

fn excel_to_pdf(session: &Session, input: &Path, output: &Path) -> Result<(), Trouble> {
    let excel = &session.office;
    excel.set("DisplayAlerts", false)?;
    // Not a macro of a file, but one of a person's own add-ins could react otherwise.
    excel.set("EnableEvents", false)?;
    let options = vec![
        com::path(input),
        VARIANT::from(0),    // do not fetch values from other files
        VARIANT::from(true), // read only
        left_out(),
        text(NO_PASSWORD),
    ];
    let book = excel.object("Workbooks")?.open("Open", options)?;
    // 0: PDF. 0: for printing.
    let options = vec![
        VARIANT::from(0),
        com::path(output),
        VARIANT::from(0),
        VARIANT::from(true),
        VARIANT::from(false),
        left_out(),
        left_out(),
        VARIANT::from(false),
    ];
    book.call("ExportAsFixedFormat", options)?;
    book.call("Close", vec![VARIANT::from(false)])?;
    Ok(())
}

fn slides_to_pdf(session: &Session, input: &Path, output: &Path) -> Result<(), Trouble> {
    let powerpoint = &session.office;
    // 1: no questions.
    powerpoint.set("DisplayAlerts", 1)?;
    // Read only, with its own name, without a window. PowerPoint counts "yes" as -1.
    let options = vec![
        com::path(input),
        VARIANT::from(-1),
        VARIANT::from(0),
        VARIANT::from(0),
    ];
    let slides = powerpoint.object("Presentations")?.open("Open", options)?;
    // 32: PDF.
    slides.call("SaveAs", vec![com::path(output), VARIANT::from(32)])?;
    slides.call("Close", Vec::new())?;
    Ok(())
}
