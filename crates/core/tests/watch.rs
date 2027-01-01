//! The index follows the folders by itself, sleeps while nothing changes, and is never in the way.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::sleep;
use std::time::{Duration, Instant};

use common::{engines, fixture};
use quintray_core::find::folders::Folder;
use quintray_core::find::index::Place;
use quintray_core::find::keeper::{Doing, Keeper, Setup, Why};
use quintray_core::find::library::Library;
use tempfile::TempDir;

struct Desk {
    keeper: Keeper,
    library: Arc<Library>,
    said: Arc<Mutex<Vec<Doing>>>,
    battery: Arc<AtomicBool>,
    person: TempDir,
    data: TempDir,
}

impl Desk {
    /// Quintray runs already when a person comes with their folder.
    fn new() -> Self {
        let data = tempfile::tempdir().unwrap();
        let library = Arc::new(Library::open(data.path()).unwrap());
        let said = Arc::new(Mutex::new(Vec::new()));
        let battery = Arc::new(AtomicBool::new(false));
        let (ear, plug) = (Arc::clone(&said), Arc::clone(&battery));
        let keeper = Keeper::start(Setup {
            on_battery: Box::new(move || plug.load(Ordering::Relaxed)),
            on_news: Box::new(move |doing| ear.lock().unwrap().push(doing)),
            settle: Duration::from_millis(200),
            look_at_plug: Duration::from_millis(100),
            ..Setup::new(Arc::clone(&library), engines(), None)
        })
        .unwrap();
        Desk {
            keeper,
            library,
            said,
            battery,
            person: tempfile::tempdir().unwrap(),
            data,
        }
    }

    fn file(&self, name: &str, bytes: impl AsRef<[u8]>) -> PathBuf {
        let path = self.person.path().join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, bytes).unwrap();
        path
    }

    fn add(&self, name: &str) -> Folder {
        let folder = self.library.add(&self.person.path().join(name)).unwrap();
        self.keeper.look();
        folder
    }

    /// In how many files these words are.
    fn count(&self, asked: &str) -> usize {
        let hits = self.library.search(asked, 5_000).unwrap().hits;
        hits.iter().filter(|hit| hit.place != Place::Name).count()
    }

    fn until(&self, what: &str, is_so: impl Fn(&Desk) -> bool) {
        let start = Instant::now();
        while !is_so(self) {
            let said = self.said.lock().unwrap();
            assert!(
                start.elapsed() < Duration::from_secs(40),
                "{what}: {:?}",
                said.last()
            );
            drop(said);
            sleep(Duration::from_millis(20));
        }
    }

    fn last(&self) -> Option<Doing> {
        self.said.lock().unwrap().last().cloned()
    }

    fn rests(&self) -> bool {
        matches!(self.last(), Some(Doing::Nothing(_)))
    }

    fn times_it_worked(&self) -> usize {
        let said = self.said.lock().unwrap();
        said.iter()
            .filter(|doing| matches!(doing, Doing::Working { done: 0, .. }))
            .count()
    }
}

#[test]
fn a_change_is_found_without_asking() {
    let desk = Desk::new();
    desk.file("notes/a.txt", "anchor");
    desk.add("notes");
    desk.until("the first look", |desk| desk.count("anchor") == 1);
    desk.file("notes/deep/b.txt", "anchor harbour");
    desk.until("a new file", |desk| desk.count("anchor") == 2);
    desk.file("notes/a.txt", "lighthouse");
    desk.until("a change", |desk| desk.count("lighthouse") == 1);
    fs::remove_dir_all(desk.person.path().join("notes/deep")).unwrap();
    desk.until("a deleted folder", |desk| desk.count("harbour") == 0);
    // Another folder later on, and a chat alone.
    let chat = desk.file("downloads/chat.txt", "12/03/2026, 14:05 - Nadia: anchor\n");
    desk.add("downloads/chat.txt");
    desk.until("the chat", |desk| desk.count("anchor") == 1);
    fs::write(&chat, "12/03/2026, 14:05 - Nadia: harbour\n").unwrap();
    desk.until("a newer chat", |desk| desk.count("harbour") == 1);
}

#[test]
fn many_changes_at_once_are_one_piece_of_work() {
    let desk = Desk::new();
    desk.file("notes/0.txt", "anchor");
    let id = desk.add("notes").id;
    desk.until("the first look", |desk| {
        desk.rests() && desk.count("anchor") == 1
    });
    let before = desk.times_it_worked();
    // Longer than all the names that Windows keeps.
    let long = "n".repeat(150);
    for i in 1..=1000 {
        desk.file(&format!("notes/{long}{i}.txt"), "anchor");
    }
    desk.until("a thousand files", |desk| {
        desk.library.count(id).unwrap().files == 1001
    });
    let times = desk.times_it_worked() - before;
    assert!(times <= 6, "{times}");
}

/// Gives a folder a new time.
fn touch(folder: &std::path::Path) {
    use std::os::windows::fs::OpenOptionsExt as _;
    const WRITE_ATTRIBUTES: u32 = 0x100;
    const FOLDERS_TOO: u32 = 0x0200_0000;
    let open = fs::OpenOptions::new()
        .access_mode(WRITE_ATTRIBUTES)
        .custom_flags(FOLDERS_TOO)
        .open(folder);
    open.unwrap()
        .set_modified(std::time::SystemTime::now())
        .unwrap();
}

#[test]
fn what_is_not_searched_wakes_nobody() {
    let desk = Desk::new();
    desk.file("notes/a.txt", "anchor");
    let hidden = desk.file("notes/hidden/b.txt", "anchor");
    let hide = std::process::Command::new("attrib")
        .arg("+h")
        .arg(hidden.parent().unwrap())
        .status();
    assert!(hide.unwrap().success());
    desk.add("notes");
    desk.until("the first look", |desk| {
        desk.rests() && desk.count("anchor") == 1
    });
    let said = desk.said.lock().unwrap().len();
    for i in 0..20 {
        desk.file(&format!("notes/node_modules/{i}.js"), "x");
        desk.file(&format!("notes/target/debug/{i}.o"), "x");
        desk.file(&format!("notes/.git/{i}"), "x");
        desk.file(&format!("notes/hidden/{i}.txt"), "x");
        desk.file(&format!("notes/film {i}.mp4.partial"), "x");
        // Windows tells about the folder itself as well, sometimes much later.
        touch(hidden.parent().unwrap());
        sleep(Duration::from_millis(50));
    }
    // After its work it rests, and only then it would look.
    sleep(Duration::from_secs(3));
    assert_eq!(desk.said.lock().unwrap()[said..], []);
    // Somebody shows the folder again, and then it is searched.
    let show = std::process::Command::new("attrib")
        .arg("-h")
        .arg(hidden.parent().unwrap())
        .status();
    assert!(show.unwrap().success());
    desk.until("the folder is shown", |desk| desk.count("anchor") == 2);
}

#[test]
fn it_waits_for_the_plug_unless_it_may_go_on() {
    let desk = Desk::new();
    desk.until("the start", Desk::rests);
    desk.battery.store(true, Ordering::Relaxed);
    desk.file("notes/a.txt", "anchor");
    desk.add("notes");
    desk.until("it waits", |desk| {
        desk.last() == Some(Doing::Waiting(Why::Battery))
    });
    sleep(Duration::from_millis(500));
    assert_eq!(desk.count("anchor"), 0);
    desk.battery.store(false, Ordering::Relaxed);
    desk.until("the plug is in", |desk| desk.count("anchor") == 1);

    desk.battery.store(true, Ordering::Relaxed);
    desk.file("notes/b.txt", "anchor");
    desk.until("it waits again", |desk| {
        desk.last() == Some(Doing::Waiting(Why::Battery))
    });
    desk.keeper.also_on_battery(true);
    desk.until("it may", |desk| desk.count("anchor") == 2);
}

#[test]
fn a_job_comes_first_and_the_work_goes_on_after_it() {
    let desk = Desk::new();
    for i in 0..400 {
        desk.file(&format!("notes/{i}.txt"), format!("anchor {i}"));
    }
    desk.add("notes");
    desk.until("the work", |desk| {
        matches!(desk.last(), Some(Doing::Working { done: 1.., .. }))
    });
    desk.keeper.busy(true);
    desk.until("it waits", |desk| {
        desk.last() == Some(Doing::Waiting(Why::Busy))
    });
    let so_far = desk.count("anchor");
    assert!(so_far < 400);
    sleep(Duration::from_millis(500));
    assert_eq!(desk.count("anchor"), so_far);
    desk.keeper.pause(true);
    desk.keeper.busy(false);
    desk.until("somebody has paused it", |desk| {
        desk.last() == Some(Doing::Waiting(Why::Paused))
    });
    desk.keeper.pause(false);
    desk.until("the rest", |desk| desk.count("anchor") == 400);
    // It went on, and did not begin again.
    let said = desk.said.lock().unwrap();
    let Some(Doing::Working { total, .. }) = said
        .iter()
        .rfind(|doing| matches!(doing, Doing::Working { .. }))
    else {
        panic!("{said:?}");
    };
    assert_eq!(*total, 400 - so_far);
}

#[test]
fn it_ends_at_once_in_the_middle_of_a_photo() {
    let desk = Desk::new();
    let photo = fs::read(fixture("page-photo.jpg")).unwrap();
    desk.file("photos/page.jpg", &photo);
    let folder = desk
        .library
        .add(&desk.person.path().join("photos"))
        .unwrap();
    desk.library.read_photos(folder.id, true).unwrap();
    desk.keeper.look();
    desk.until("a photo", |desk| {
        matches!(
            desk.last(),
            Some(Doing::Working {
                with_eyes: true,
                ..
            })
        )
    });
    let start = Instant::now();
    drop(desk.keeper);
    assert!(
        start.elapsed() < Duration::from_secs(3),
        "{:?}",
        start.elapsed()
    );
}

#[test]
fn a_file_that_always_changes_does_not_keep_the_pc_busy() {
    let desk = Desk::new();
    let log = desk.file("notes/log.txt", "anchor");
    desk.add("notes");
    desk.until("the first look", |desk| {
        desk.rests() && desk.count("anchor") == 1
    });
    let before = desk.times_it_worked();
    let writes = AtomicUsize::new(0);
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(6) {
        let i = writes.fetch_add(1, Ordering::Relaxed);
        fs::write(&log, format!("anchor {i}")).unwrap();
        sleep(Duration::from_millis(50));
    }
    let times = desk.times_it_worked() - before;
    assert!((1..=6).contains(&times), "{times} times in 6 seconds");
}

#[test]
fn a_watched_folder_can_be_renamed_and_deleted() {
    let desk = Desk::new();
    desk.file("notes/a.txt", "anchor");
    let id = desk.add("notes").id;
    desk.until("the first look", |desk| {
        desk.rests() && desk.count("anchor") == 1
    });
    let (old, new) = (
        desk.person.path().join("notes"),
        desk.person.path().join("other"),
    );
    fs::rename(&old, &new).unwrap();
    fs::rename(&new, &old).unwrap();
    fs::remove_dir_all(&old).unwrap();
    // It may be a stick, so its words stay.
    desk.until(
        "it is missing",
        |desk| matches!(desk.last(), Some(Doing::Nothing(caught)) if caught.missing == [id]),
    );
    assert_eq!(desk.count("anchor"), 1);
    desk.file("notes/a.txt", "harbour");
    desk.keeper.look();
    desk.until("it is back", |desk| desk.count("harbour") == 1);
    desk.file("notes/b.txt", "harbour");
    desk.until("and watched again", |desk| desk.count("harbour") == 2);
}

#[test]
fn what_nobody_told_is_seen_when_a_person_comes_back() {
    let desk = Desk::new();
    let one = desk.file("notes/a.txt", "anchor").with_file_name("");
    desk.add("notes");
    desk.until("the first look", |desk| {
        desk.rests() && desk.count("anchor") == 1
    });
    // Nothing is different, so nothing is read.
    let before = desk.said.lock().unwrap().len();
    desk.keeper.check();
    sleep(Duration::from_millis(500));
    assert_eq!(desk.said.lock().unwrap().len(), before);

    // Windows does not say that the folder itself has another name.
    let other = desk.person.path().join("elsewhere");
    fs::rename(&one, &other).unwrap();
    desk.keeper.check();
    desk.until(
        "a folder that is gone",
        |desk| matches!(desk.last(), Some(Doing::Nothing(caught)) if caught.missing.len() == 1),
    );
    assert_eq!(desk.count("anchor"), 1, "what was read stays");
    fs::write(other.join("b.txt"), "harbour").unwrap();
    fs::rename(&other, &one).unwrap();
    desk.keeper.check();
    desk.until("a folder that is back", |desk| desk.count("harbour") == 1);
    // It is watched again as well.
    desk.file("notes/c.txt", "lighthouse");
    desk.until("a change in it", |desk| desk.count("lighthouse") == 1);

    // The command line has added a folder.
    desk.file("more/d.txt", "harbour");
    let outside = Library::open(desk.data.path()).unwrap();
    outside.add(&desk.person.path().join("more")).unwrap();
    desk.keeper.check();
    desk.until("a folder of the command line", |desk| {
        desk.count("harbour") == 2
    });
}

/// What it costs to watch 10,000 files for a minute while nothing changes. By hand, on a quiet PC:
/// `cargo test --release -p quintray-core --test watch -- --ignored --nocapture`
#[test]
#[ignore = "takes a minute, and only a quiet PC gives a true number"]
fn watching_costs_nothing() {
    let worked = || {
        let said = std::process::Command::new("powershell")
            .args(["-NoProfile", "-Command"])
            .arg(format!(
                "(Get-Process -Id {}).TotalProcessorTime.TotalMilliseconds",
                std::process::id()
            ))
            .output()
            .unwrap();
        String::from_utf8(said.stdout)
            .unwrap()
            .trim()
            .parse::<f64>()
            .unwrap()
    };
    let desk = Desk::new();
    for i in 0..10_000 {
        desk.file(&format!("notes/{}/{i}.txt", i / 100), "anchor");
    }
    let id = desk.add("notes").id;
    let start = Instant::now();
    desk.until("the first look", |desk| {
        desk.rests() && desk.library.count(id).unwrap().files == 10_000
    });
    println!("10,000 small files read in {:.1?}", start.elapsed());
    sleep(Duration::from_secs(2));
    let before = worked();
    sleep(Duration::from_secs(60));
    println!(
        "processor time in a minute of rest: {} ms",
        worked() - before
    );
    let before = worked();
    desk.keeper.look();
    let start = Instant::now();
    sleep(Duration::from_millis(50));
    desk.until("another look", Desk::rests);
    println!(
        "a look at 10,000 files: {:.1?}, processor {} ms",
        start.elapsed(),
        worked() - before
    );
}
