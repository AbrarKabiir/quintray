//! The one Office that belongs to this program, and how to part from it.

use std::io::{self, Read as _, Write as _};
use std::path::PathBuf;
use std::process;
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use super::{App, notes};
use crate::sys::{self, Tie};

/// Quintray wants no result any more, or it is gone.
pub const STOPPED: u8 = 7;
/// Office starts in about two seconds. When it asks a question nobody sees, it never does.
const LONGEST_START: Duration = Duration::from_secs(60);

/// Quintray may be gone, and then nobody listens. `eprintln!` would panic, and nobody would tidy up.
pub fn log(words: &str) {
    let _ = writeln!(io::stderr(), "{words}");
}

enum State {
    /// There is no Office yet, or none any more.
    None,
    /// Windows is starting it. Nobody knows its process yet, so nobody could end it.
    Starting,
    Runs(Arc<Tie>),
}

/// Several threads know it: one works with Office, one watches it, and one listens to Quintray.
pub struct Ours {
    app: App,
    /// The copy of the file that Office has open.
    file: PathBuf,
    state: Mutex<State>,
    changed: Condvar,
}

impl Ours {
    pub fn new(app: App, file: PathBuf) -> Arc<Self> {
        Arc::new(Ours {
            app,
            file,
            state: Mutex::new(State::None),
            changed: Condvar::new(),
        })
    }

    pub fn starts(self: &Arc<Self>) {
        let before = sys::processes(self.app.program()).unwrap_or_default();
        self.set(State::Starting);
        let ours = Arc::clone(self);
        thread::spawn(move || {
            thread::sleep(LONGEST_START);
            let state = ours.lock();
            if matches!(*state, State::Starting) {
                log("Office does not start");
                ours.end_half_started(&before);
                process::exit(super::driver::STUCK.into());
            }
        });
    }

    pub fn runs(&self, tie: Arc<Tie>) {
        self.set(State::Runs(tie));
    }

    pub fn does_not_start(&self) {
        self.set(State::None);
    }

    fn set(&self, state: State) {
        *self.lock() = state;
        self.changed.notify_all();
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// It never told us its number. If it stayed, no other program could start Office either.
    fn end_half_started(&self, before: &[u32]) {
        let is_new = |process: &u32| {
            !before.contains(process)
                && !sys::shows_window(*process)
                && sys::was_asked_for(*process).unwrap_or(false)
        };
        let all = sys::processes(self.app.program()).unwrap_or_default();
        let new: Vec<u32> = all.into_iter().filter(is_new).collect();
        // With two of them nobody knows which one is ours.
        if let [process] = new[..]
            && let Ok(tie) = Tie::new(process)
        {
            tie.end();
            notes::remove(self.app, process, &self.file);
        }
    }

    /// Ends Office, removes its notes, and then ends this program. Whoever comes first does it, and
    /// everybody else waits for the end.
    pub fn leave(&self, code: u8) -> ! {
        let mut state = self.lock();
        while matches!(*state, State::Starting) {
            state = self
                .changed
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner);
        }
        if let State::Runs(tie) = &*state {
            // Somebody may have opened a document in it a moment ago.
            if !tie.is_cut() && sys::shows_window(tie.process()) {
                tie.cut();
            }
            if !tie.is_cut() {
                tie.end();
                notes::remove(self.app, tie.process(), &self.file);
            }
        }
        // The lock is still held, so no other thread can do anything in between.
        process::exit(code.into())
    }

    /// Quintray holds the other end of the standard input and never writes to it. It lets go to stop
    /// this program, and Windows does it when Quintray dies.
    pub fn listen(self: &Arc<Self>) {
        let ours = Arc::clone(self);
        thread::spawn(move || {
            let _ = io::copy(&mut io::stdin().lock().by_ref(), &mut io::sink());
            ours.leave(STOPPED);
        });
    }
}
