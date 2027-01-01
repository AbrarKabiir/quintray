//! Starts an engine, listens to it, and makes sure that it ends.

use std::ffi::OsString;
use std::fs::File;
use std::io::{self, Read};
use std::os::windows::io::AsHandle;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel};
use std::thread;
use std::time::{Duration, Instant};

use windows::Win32::System::Threading::{
    BELOW_NORMAL_PRIORITY_CLASS, CREATE_BREAKAWAY_FROM_JOB, CREATE_NO_WINDOW,
};

use crate::sys::{self, Work};

/// How often a silent engine is looked at, and so how long a cancel can take.
const TICK: Duration = Duration::from_millis(50);
/// How long a program may take to end itself. Office cannot be ended while it is starting.
const TIDY: Duration = Duration::from_secs(20);
/// The first messages name the cause. Later ones only repeat it.
const LOG_LIMIT: usize = 64 * 1024;

/// Ties every engine to this process. If Quintray is killed, Windows ends the engines as well.
///
/// Call it once, before the first engine starts.
pub fn stop_engines_with_us() -> io::Result<()> {
    sys::end_children_with_this_process()
}

/// Tells Windows not to report a crash of this program, or of an engine that it starts (ADR 37).
///
/// A report goes to Microsoft with a part of the memory, and a document may be in it. Every program
/// of Quintray calls this first.
pub fn crash_in_private() {
    sys::report_no_crash();
}

/// Whether Windows would report a crash of this program.
pub fn reports_crashes() -> bool {
    sys::reports_crashes()
}

/// A switch that stops a job. Every copy is the same switch.
#[derive(Debug, Clone, Default)]
pub struct Cancel(Arc<AtomicBool>);

impl Cancel {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum RunError {
    #[error("{} is missing or does not start.", .0.display())]
    Missing(PathBuf),
    #[error("The file cannot be opened: {0}")]
    Input(io::Error),
    #[error("Stopped.")]
    Cancelled,
    #[error("The engine stopped working.")]
    Stuck,
    #[error("The engine gave up: {log}")]
    Failed { code: Option<i32>, log: String },
    #[error("The engine could not be used: {0}")]
    Io(#[from] io::Error),
}

/// What an engine said when it was done.
#[derive(Debug, Default)]
pub struct Said {
    pub stdout: Vec<u8>,
    pub log: String,
}

/// One start of an engine. The arguments are a list, so nothing in a file name can become a command.
#[derive(Debug, Clone)]
pub struct Run {
    program: PathBuf,
    args: Vec<OsString>,
    env: Vec<(&'static str, OsString)>,
    input: Option<PathBuf>,
    save_to: Option<PathBuf>,
    patience: Duration,
    longest_silence: Option<Duration>,
    most_memory: Option<usize>,
    ends_itself: bool,
}

impl Run {
    pub fn new(program: impl Into<PathBuf>) -> Self {
        Run {
            program: program.into(),
            args: Vec::new(),
            env: Vec::new(),
            input: None,
            save_to: None,
            patience: Duration::from_secs(60),
            longest_silence: None,
            most_memory: None,
            ends_itself: false,
        }
    }

    #[must_use]
    pub fn args<A: Into<OsString>>(mut self, args: impl IntoIterator<Item = A>) -> Self {
        self.args.extend(args.into_iter().map(Into::into));
        self
    }

    #[must_use]
    pub fn env(mut self, name: &'static str, value: impl Into<OsString>) -> Self {
        self.env.push((name, value.into()));
        self
    }

    /// The engine reads this file from its standard input. It gets an open file that Windows does
    /// not let it write to, and it never sees the name.
    #[must_use]
    pub fn input(mut self, path: impl Into<PathBuf>) -> Self {
        self.input = Some(path.into());
        self
    }

    /// What the engine writes to its standard output goes into this file, which must exist.
    #[must_use]
    pub fn save_to(mut self, path: impl Into<PathBuf>) -> Self {
        self.save_to = Some(path.into());
        self
    }

    /// For our own programs that have something to tidy up. They are not ended by force, but asked:
    /// their standard input closes. Windows closes it too when this process dies, so they have to
    /// outlive us for that moment.
    #[must_use]
    pub fn ends_itself(mut self) -> Self {
        self.ends_itself = true;
        self
    }

    /// How long the engine may do nothing.
    #[must_use]
    pub fn patience(mut self, patience: Duration) -> Self {
        self.patience = patience;
        self
    }

    /// How long the engine may say nothing, however hard it works. For one that tells every small
    /// step: a file from a stranger can keep it busy for ever.
    #[must_use]
    pub fn longest_silence(mut self, longest: Duration) -> Self {
        self.longest_silence = Some(longest);
        self
    }

    /// How many bytes the engine may use. A file from a stranger can be made to ask for all of them.
    #[must_use]
    pub fn most_memory(mut self, bytes: usize) -> Self {
        self.most_memory = Some(bytes);
        self
    }

    /// Waits until the engine is done. Returns what it wrote to its log.
    pub fn finish(&self, cancel: &Cancel) -> Result<String, RunError> {
        self.run(cancel, |_| {})
    }

    /// Collects everything the engine writes to its standard output.
    pub fn read(&self, cancel: &Cancel) -> Result<Said, RunError> {
        let mut stdout = Vec::new();
        let log = self.run(cancel, |bytes| stdout.extend_from_slice(bytes))?;
        Ok(Said { stdout, log })
    }

    /// Calls `on_line` for each line the engine writes, at the moment it writes it.
    pub fn lines(
        &self,
        cancel: &Cancel,
        mut on_line: impl FnMut(&str),
    ) -> Result<String, RunError> {
        let mut rest = Vec::new();
        self.run(cancel, |bytes| {
            rest.extend_from_slice(bytes);
            while let Some(end) = rest.iter().position(|b| *b == b'\n') {
                let line: Vec<u8> = rest.drain(..=end).collect();
                on_line(String::from_utf8_lossy(&line).trim_end_matches(['\r', '\n']));
            }
        })
    }

    fn run(&self, cancel: &Cancel, mut on_output: impl FnMut(&[u8])) -> Result<String, RunError> {
        if cancel.is_cancelled() {
            return Err(RunError::Cancelled);
        }
        let mut engine = self.start()?;
        let heard = listen(&mut engine.0);
        let mut log = Vec::new();
        let mut pulse = Pulse::new(self.patience);
        let mut silent = Duration::ZERO;
        let mut last_tick = Instant::now();
        let exit = loop {
            match heard.recv_timeout(TICK) {
                Ok(Heard::Output(bytes)) => {
                    on_output(&bytes);
                    silent = Duration::ZERO;
                    last_tick = Instant::now();
                }
                Ok(Heard::Log(bytes)) => {
                    let room = LOG_LIMIT.saturating_sub(log.len());
                    log.extend_from_slice(bytes.get(..room).unwrap_or(&bytes));
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    if let Some(exit) = engine.0.try_wait()? {
                        break exit;
                    }
                    thread::sleep(TICK);
                }
            }
            // As below, the hours that the PC sleeps do not count.
            silent += last_tick.elapsed().min(TICK * 4);
            last_tick = Instant::now();
            let too_silent = self.longest_silence.is_some_and(|longest| silent > longest);
            if too_silent || pulse.has_stopped(&engine.0)? {
                return Err(RunError::Stuck);
            }
            if cancel.is_cancelled() {
                return Err(RunError::Cancelled);
            }
        };
        let log = String::from_utf8_lossy(&log).into_owned();
        if exit.success() {
            Ok(log)
        } else {
            let code = exit.code();
            Err(RunError::Failed { code, log })
        }
    }

    fn start(&self) -> Result<Engine, RunError> {
        let program = std::path::absolute(&self.program)?;
        let input = match &self.input {
            Some(path) => File::open(path).map_err(RunError::Input)?.into(),
            None if self.ends_itself => Stdio::piped(),
            None => Stdio::null(),
        };
        let output = match &self.save_to {
            Some(path) => File::options()
                .write(true)
                .truncate(true)
                .open(path)?
                .into(),
            None => Stdio::piped(),
        };
        // Its own folder, so that it never loads a library that lies next to someone's photos.
        let folder = program.parent().unwrap_or(Path::new("/"));
        let mut command = Command::new(&program);
        command
            .args(&self.args)
            .envs(self.env.iter().map(|(name, value)| (name, value)))
            .current_dir(folder)
            .stdin(input)
            .stdout(output)
            .stderr(Stdio::piped());
        let flags = CREATE_NO_WINDOW.0 | BELOW_NORMAL_PRIORITY_CLASS.0;
        let mut started = Err(io::ErrorKind::PermissionDenied.into());
        if self.ends_itself {
            // Refused when somebody has put Quintray into a job object of their own.
            let alone = flags | CREATE_BREAKAWAY_FROM_JOB.0;
            started = command.creation_flags(alone).spawn();
        }
        let started = started.or_else(|_| command.creation_flags(flags).spawn());
        let engine = started
            .map(Engine)
            .map_err(|_| RunError::Missing(program))?;
        if let Some(most) = self.most_memory {
            // One that has ended already needs no limit.
            let _ = sys::limit_memory(engine.0.as_handle(), most);
        }
        Ok(engine)
    }
}

/// Tells an engine that is slow from one that hangs. What it prints says nothing: FFmpeg goes on
/// reporting the same progress while the graphics chip hangs. So only work counts.
struct Pulse {
    patience: Duration,
    /// How long nothing has been done.
    quiet: Duration,
    last_tick: Instant,
    /// Since the last look.
    waited: Duration,
    work: Work,
}

impl Pulse {
    /// Looks in every period of patience.
    const LOOKS: u32 = 4;

    fn new(patience: Duration) -> Self {
        Pulse {
            patience,
            quiet: Duration::ZERO,
            last_tick: Instant::now(),
            waited: Duration::ZERO,
            work: Work::default(),
        }
    }

    fn has_stopped(&mut self, engine: &Child) -> io::Result<bool> {
        // The clock goes on while the PC sleeps, and then one step would be hours long.
        self.waited += self.last_tick.elapsed().min(TICK * 4);
        self.last_tick = Instant::now();
        if self.waited < self.patience / Pulse::LOOKS {
            return Ok(false);
        }
        let work = sys::work_done(engine.as_handle())?;
        // A hung FFmpeg took 0.4% of one core and 600 bytes a second. A slow USB stick reads at
        // least a few million.
        let processor = work.processor.saturating_sub(self.work.processor) >= self.waited / 50;
        let bytes = work.bytes.saturating_sub(self.work.bytes) as f64;
        if processor || bytes >= 64_000.0 * self.waited.as_secs_f64() {
            self.quiet = Duration::ZERO;
        } else {
            self.quiet += self.waited;
        }
        self.waited = Duration::ZERO;
        self.work = work;
        Ok(self.quiet >= self.patience)
    }
}

/// A running engine. It is ended when this goes away, whatever the reason.
struct Engine(Child);

impl Drop for Engine {
    fn drop(&mut self) {
        // Only a program that ends itself has this.
        if self.0.stdin.take().is_some() {
            let start = Instant::now();
            while start.elapsed() < TIDY && matches!(self.0.try_wait(), Ok(None)) {
                thread::sleep(TICK / 5);
            }
        }
        // Both do nothing when the engine has ended by itself.
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

enum Heard {
    Output(Vec<u8>),
    Log(Vec<u8>),
}

/// Reads both pipes at the same time. An engine blocks when nobody empties one of them.
fn listen(engine: &mut Child) -> Receiver<Heard> {
    let (send, heard) = sync_channel(16);
    if let Some(pipe) = engine.stdout.take() {
        forward(pipe, send.clone(), Heard::Output);
    }
    if let Some(pipe) = engine.stderr.take() {
        forward(pipe, send, Heard::Log);
    }
    heard
}

fn forward(
    mut pipe: impl Read + Send + 'static,
    to: SyncSender<Heard>,
    kind: impl Fn(Vec<u8>) -> Heard + Send + 'static,
) {
    thread::spawn(move || {
        let mut buffer = [0; 32 * 1024];
        while let Ok(length @ 1..) = pipe.read(&mut buffer) {
            if to.send(kind(buffer[..length].to_vec())).is_err() {
                return; // nobody listens any more
            }
        }
    });
}
