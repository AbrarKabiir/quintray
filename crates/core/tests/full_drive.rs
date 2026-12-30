//! What happens on a drive that is really full. Making one takes administrator rights, so
//! `scripts/admin-checks.ps1` makes a small one, runs these tests and takes it away again.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::env;
use std::fs::File;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};

use common::{Workplace, ffmpeg, fixture};
use quintray_core::convert::{NextStep, Problem, Request};
use quintray_core::formats::Format::{Gif, Ogg, Png, Wav};
use quintray_core::output::{SaveError, check_space};
use quintray_core::queue::{Limits, Queue, State};
use quintray_core::session::Session;

/// The drive of the script has 64 MB. One with more room may be a person's own.
const NOT_OURS: u64 = 100_000_000;

/// Only one test at a time may say how much room there is.
static TURN: Mutex<()> = Mutex::new(());

struct SmallDrive {
    path: PathBuf,
    _turn: MutexGuard<'static, ()>,
}

impl SmallDrive {
    fn take() -> Self {
        let turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
        let path = env::var_os("QUINTRAY_SMALL_DRIVE").expect("start scripts/admin-checks.ps1");
        let drive = SmallDrive {
            path: path.into(),
            _turn: turn,
        };
        drive.make_room();
        let free = drive.free();
        assert!(
            free < NOT_OURS,
            "{free} bytes are free, so this is another drive"
        );
        drive
    }

    fn free(&self) -> u64 {
        match check_space(&self.path, u64::MAX) {
            Err(SaveError::NoSpace { free, .. }) => free,
            other => panic!("{other:?}"),
        }
    }

    /// Fills the drive until only `bytes` are free.
    fn leave(&self, bytes: u64) {
        let filler = File::create(self.path.join("filler")).unwrap();
        filler.set_len(self.free() - bytes).unwrap();
        let free = self.free();
        assert!(free <= bytes, "{free} bytes are free, not {bytes}");
    }

    fn make_room(&self) {
        let _ = std::fs::remove_file(self.path.join("filler"));
    }
}

impl Drop for SmallDrive {
    fn drop(&mut self) {
        self.make_room();
    }
}

#[test]
#[ignore = "needs the small drive of scripts/admin-checks.ps1"]
fn no_room_is_noticed_before_the_work() {
    let drive = SmallDrive::take();
    let work = Workplace::saving_in(&drive.path);
    drive.leave(0);
    for (name, to) in [("photo.jpg", Png), ("clip.mp4", Gif), ("tone.mp3", Ogg)] {
        let problem = work.convert(&fixture(name), to).unwrap_err();
        let no_room = matches!(
            problem,
            Problem::Save(SaveError::NoSpace { .. } | SaveError::Full)
        );
        assert!(no_room, "{name}: {problem:?}");
        assert_eq!(problem.next(), NextStep::OtherFolder);
        assert!(work.files().is_empty(), "{:?}", work.files());
    }
}

#[test]
#[ignore = "needs the small drive of scripts/admin-checks.ps1"]
fn a_drive_that_fills_up_during_the_work_is_named_and_nothing_stays() {
    let drive = SmallDrive::take();
    let work = Workplace::saving_in(&drive.path);
    let sound = work.input("long.flac", b"");
    // As WAV this is 11 MB, and as FLAC much less.
    let tone = "sine=f=440:d=60:r=48000,aformat=channel_layouts=stereo";
    ffmpeg(&["-f", "lavfi", "-i", tone, sound.to_str().unwrap()]);
    let film = work.input("noise.mp4", b"");
    let noise = "testsrc2=s=640x360:d=4:r=25,noise=alls=60:allf=t";
    ffmpeg(&["-f", "lavfi", "-i", noise, film.to_str().unwrap()]);

    for (input, to) in [(&sound, Wav), (&film, Gif)] {
        drive.leave(2_000_000);
        let problem = work.convert(input, to).unwrap_err();
        assert!(
            matches!(problem, Problem::Save(SaveError::Full)),
            "{to:?}: {problem:?}"
        );
        assert_eq!(problem.next(), NextStep::OtherFolder);
        assert!(work.files().is_empty(), "{:?}", work.files());

        drive.make_room();
        let made = work.convert(input, to).unwrap().path;
        assert!(work.files().iter().eq([&made]), "{:?}", work.files());
        std::fs::remove_file(made).unwrap();
    }
}

#[test]
#[ignore = "needs the small drive of scripts/admin-checks.ps1"]
fn a_full_drive_for_quintrays_own_data_does_not_stop_the_work() {
    let drive = SmallDrive::take();
    let data = tempfile::tempdir_in(&drive.path).unwrap();
    let folder = tempfile::tempdir().unwrap();
    let convert = |session: &Session, name: &str| {
        let engines = common::engines().with_scratch(session.scratch());
        let queue = Queue::new(engines, Limits::for_this_pc(), session.history(), |_| {});
        queue.add(vec![Request {
            input: fixture(name),
            to: Ogg,
            folder: folder.path().to_owned(),
            smallest: false,
        }]);
        queue.wait();
        let state = queue.jobs()[0].state.clone();
        assert!(matches!(state, State::Done(_)), "{name}: {state:?}");
    };

    // It fills up while Quintray is open.
    let session = Session::start(data.path()).unwrap();
    drive.leave(0);
    convert(&session, "tone.mp3");
    session.end();
    // It is full already when Quintray starts.
    let session = Session::start_somehow(data.path());
    convert(&session, "tone.wav");
    session.end();
}
