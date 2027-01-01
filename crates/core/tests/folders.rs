//! The index says what the folders say: after new, changed, moved and deleted files, after a stick
//! was pulled out, and after somebody has changed their mind.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::{engines, fixture};
use quintray_core::convert::Problem;
use quintray_core::engines::Engines;
use quintray_core::find::folders::{FolderError, Folders};
use quintray_core::find::index::Place;
use quintray_core::find::library::{CaughtUp, Library};
use quintray_core::find::photo::Eyes;
use quintray_core::find::read::Skip;
use quintray_core::process::Cancel;
use tempfile::TempDir;

/// A person's folder, and Quintray's.
struct Desk {
    person: TempDir,
    data: TempDir,
    engines: Engines,
    library: Library,
}

impl Desk {
    fn new() -> Self {
        let data = tempfile::tempdir().unwrap();
        Desk {
            person: tempfile::tempdir().unwrap(),
            library: Library::open(data.path()).unwrap(),
            engines: engines(),
            data,
        }
    }

    fn path(&self, name: &str) -> PathBuf {
        name.split('/')
            .fold(self.person.path().to_owned(), |path, part| path.join(part))
    }

    fn file(&self, name: &str, bytes: impl AsRef<[u8]>) -> PathBuf {
        let path = self.path(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, bytes).unwrap();
        path
    }

    fn catch_up_until(
        &self,
        cancel: &Cancel,
        on_news: &mut dyn FnMut(usize),
    ) -> Result<CaughtUp, Problem> {
        let eyes = Eyes {
            languages: self.library.folders().languages,
            own_languages: None,
        };
        let mut last = 0;
        let caught = self
            .library
            .catch_up(&self.engines, &eyes, cancel, &mut |news| {
                assert!(news.done <= news.total && news.done >= last, "{news:?}");
                last = news.done;
                on_news(news.done);
            });
        if let Ok(caught) = &caught {
            // Opening a file does not count as "changed" for anybody.
            assert!(last >= caught.with_eyes);
        }
        caught
    }

    /// How many files were read, photos looked at, and files gone.
    fn catch_up(&self) -> (usize, usize, usize) {
        let caught = self
            .catch_up_until(&Cancel::default(), &mut |_| {})
            .unwrap();
        (caught.read, caught.with_eyes, caught.gone)
    }

    /// The names of the files with these words in them.
    fn find(&self, asked: &str) -> Vec<String> {
        let hits = self.library.search(asked, 100).unwrap().hits;
        let mut names: Vec<_> = hits
            .iter()
            .filter(|hit| hit.place != Place::Name)
            .map(|hit| hit.path.strip_prefix(self.person.path()).unwrap())
            .map(|path| path.to_string_lossy().replace('\\', "/"))
            .collect();
        names.sort();
        names
    }

    fn add(&self, name: &str) -> i64 {
        self.library.add(&self.path(name)).unwrap().id
    }

    /// Does any file of the index still have these letters in it?
    fn is_on_the_drive(&self, text: &str) -> bool {
        fs::read_dir(self.data.path()).unwrap().any(|file| {
            let bytes = fs::read(file.unwrap().path()).unwrap_or_default();
            bytes
                .windows(text.len())
                .any(|part| part == text.as_bytes())
        })
    }
}

#[test]
fn new_changed_moved_and_deleted_files_are_noticed() {
    let desk = Desk::new();
    desk.file("notes/one.md", "first anchor");
    desk.file("notes/deep/er/two.txt", "second anchor");
    let three = desk.file("notes/three.c", "// third anchor");
    desk.add("notes");
    assert_eq!(desk.catch_up(), (3, 0, 0));
    assert_eq!(desk.find("anchor").len(), 3);
    // Nothing has changed, so nothing is opened.
    assert_eq!(desk.catch_up(), (0, 0, 0));

    desk.file("notes/four.txt", "fourth anchor");
    fs::write(&three, "// changed harbour").unwrap();
    fs::rename(desk.path("notes/one.md"), desk.path("notes/deep/eins.md")).unwrap();
    fs::remove_file(desk.path("notes/deep/er/two.txt")).unwrap();
    assert_eq!(desk.catch_up(), (3, 0, 2));
    assert_eq!(
        desk.find("anchor"),
        ["notes/deep/eins.md", "notes/four.txt"]
    );
    assert_eq!(desk.find("harbour"), ["notes/three.c"]);
    assert!(desk.find("third").is_empty() && desk.find("second").is_empty());

    // Saved again without a change: only looked at.
    let text = fs::read(&three).unwrap();
    fs::write(&three, text).unwrap();
    assert_eq!(desk.catch_up(), (0, 0, 0));

    fs::remove_dir_all(desk.path("notes/deep")).unwrap();
    assert_eq!(desk.catch_up(), (0, 0, 1));
}

#[test]
fn a_change_of_the_same_length_in_the_same_second_is_noticed() {
    let desk = Desk::new();
    let note = desk.file("notes/a.txt", "red");
    desk.add("notes");
    desk.catch_up();
    for word in ["tan", "sky", "red"] {
        fs::write(&note, word).unwrap();
        desk.catch_up();
        assert_eq!(desk.find(word), ["notes/a.txt"]);
    }
}

#[test]
fn what_nobody_wrote_is_not_searched_and_links_are_not_followed() {
    let desk = Desk::new();
    desk.file("work/main.c", "anchor");
    for name in [
        "node_modules/a.js",
        "target/b.txt",
        ".git/c.txt",
        ".venv/d.txt",
        ".env",
        "e.txt.partial",
    ] {
        desk.file(&format!("work/{name}"), "anchor");
    }
    desk.file("elsewhere/private.txt", "anchor");
    let hidden = desk.file("work/hidden/f.txt", "anchor");
    let hide = |path: &Path| {
        assert!(
            Command::new("attrib")
                .arg("+h")
                .arg(path)
                .status()
                .unwrap()
                .success()
        );
    };
    hide(hidden.parent().unwrap());
    // One leads out, and the other one in a circle.
    for (link, to) in [("work/out", "elsewhere"), ("work/circle", "work")] {
        let made = Command::new("cmd")
            .args(["/d", "/c", "mklink", "/J"])
            .args([desk.path(link), desk.path(to)])
            .output()
            .unwrap();
        assert!(made.status.success());
    }
    desk.add("work");
    assert_eq!(desk.catch_up(), (1, 0, 0));
    assert_eq!(desk.find("anchor"), ["work/main.c"]);
}

#[test]
fn a_stick_that_was_pulled_out_is_not_forgotten() {
    let desk = Desk::new();
    desk.file("stick/a.txt", "anchor");
    desk.file("notes/b.txt", "anchor");
    let stick = desk.add("stick");
    desk.add("notes");
    desk.catch_up();
    fs::rename(desk.path("stick"), desk.path("pulled out")).unwrap();
    let caught = desk
        .catch_up_until(&Cancel::default(), &mut |_| {})
        .unwrap();
    assert_eq!(
        caught,
        CaughtUp {
            missing: vec![stick],
            ..CaughtUp::default()
        }
    );
    assert_eq!(desk.find("anchor"), ["notes/b.txt", "stick/a.txt"]);
    // It is back, and nothing has to be read again.
    fs::rename(desk.path("pulled out"), desk.path("stick")).unwrap();
    assert_eq!(desk.catch_up(), (0, 0, 0));
}

#[test]
fn a_folder_that_does_not_open_loses_nothing() {
    let desk = Desk::new();
    desk.file("notes/private/a.txt", "anchor");
    desk.file("notes/b.txt", "anchor");
    desk.add("notes");
    desk.catch_up();
    let rights = |args: &[&str]| {
        let done = Command::new("icacls")
            .arg(desk.path("notes/private"))
            .args(args)
            .output()
            .unwrap();
        assert!(done.status.success());
    };
    let me = std::env::var("USERNAME").unwrap();
    rights(&["/deny", &format!("{me}:(RD)")]);
    let caught = desk.catch_up_until(&Cancel::default(), &mut |_| {});
    rights(&["/remove:d", &me]);
    assert_eq!(caught.unwrap().gone, 0);
    assert_eq!(desk.find("anchor").len(), 2);
}

#[test]
fn a_folder_inside_another_one_is_searched_once() {
    let desk = Desk::new();
    desk.file("all/a.txt", "anchor");
    desk.file("all/lab/b.txt", "anchor");
    desk.add("all");
    assert_eq!(desk.catch_up(), (2, 0, 0));
    let lab = desk.add("all/lab");
    // It belongs to the other one now. Nothing is read for that.
    assert_eq!(desk.catch_up(), (0, 0, 0));
    assert_eq!(desk.library.count(lab).unwrap().files, 1);
    assert_eq!(desk.find("anchor").len(), 2);
    // And back again.
    desk.library.remove(lab).unwrap();
    assert_eq!(desk.find("anchor"), ["all/a.txt"]);
    assert_eq!(desk.catch_up(), (1, 0, 0));
    assert_eq!(desk.find("anchor").len(), 2);
}

#[test]
fn a_folder_that_is_removed_leaves_no_word_behind() {
    let desk = Desk::new();
    desk.file("diary/a.txt", "the secret zebrafish and the xylophone");
    desk.file("notes/b.txt", "the plain umbrella");
    let diary = desk.add("diary");
    desk.add("notes");
    desk.catch_up();
    assert!(desk.is_on_the_drive("zebrafish") && desk.is_on_the_drive("umbrella"));
    desk.library.remove(diary).unwrap();
    assert!(!desk.is_on_the_drive("zebrafish") && !desk.is_on_the_drive("xylophone"));
    assert!(!desk.is_on_the_drive("diary"));
    assert!(desk.find("zebrafish").is_empty());
    assert_eq!(desk.find("umbrella"), ["notes/b.txt"]);
    assert!(desk.path("diary/a.txt").is_file());

    desk.library.forget().unwrap();
    assert!(!desk.is_on_the_drive("umbrella") && !desk.is_on_the_drive("notes"));
    assert!(desk.library.folders().all.is_empty());
    assert!(
        Library::open(desk.data.path())
            .unwrap()
            .folders()
            .all
            .is_empty()
    );
    assert_eq!(desk.catch_up(), (0, 0, 0));
    assert_eq!(
        fs::read(desk.path("notes/b.txt")).unwrap(),
        b"the plain umbrella"
    );
}

#[test]
fn whoever_points_at_one_photo_wants_its_words() {
    let desk = Desk::new();
    desk.file("board.jpg", fs::read(fixture("page-photo.jpg")).unwrap());
    desk.add("board.jpg");
    desk.catch_up();
    assert_eq!(desk.find("\"shortest path\""), ["board.jpg"]);
}

/// The window and the command line may both be open.
#[test]
fn two_programs_share_one_library() {
    let desk = Desk::new();
    desk.file("notes/a.txt", "the umbrella in the hall");
    let window = Library::open(desk.data.path()).unwrap();
    desk.add("notes");
    assert_eq!(window.folders().all.len(), 1);
    assert_eq!(desk.catch_up(), (1, 0, 0));
    assert_eq!(window.search("umbrella", 9).unwrap().hits.len(), 1);

    // The other one has the index open, so Windows does not let anybody delete it.
    desk.library.forget().unwrap();
    assert!(!desk.is_on_the_drive("umbrella") && !desk.is_on_the_drive("notes"));
    assert!(window.folders().all.is_empty());
    assert!(window.search("umbrella", 9).unwrap().hits.is_empty());

    // And both go on from there.
    desk.file("diary/b.txt", "a zebrafish");
    window.add(&desk.path("diary")).unwrap();
    assert_eq!(desk.catch_up(), (1, 0, 0));
    assert_eq!(window.search("zebrafish", 9).unwrap().hits.len(), 1);
}

#[test]
fn photos_are_read_only_where_somebody_wants_it() {
    let desk = Desk::new();
    let page = fs::read(fixture("page-photo.jpg")).unwrap();
    desk.file("photos/board.jpg", &page);
    desk.file("photos/copy/board again.jpg", &page);
    desk.file("photos/scan.pdf", fs::read(fixture("scan.pdf")).unwrap());
    desk.file("photos/a.txt", "deadlock");
    let id = desk.add("photos");
    assert_eq!(desk.catch_up(), (4, 0, 0));
    assert_eq!(desk.find("deadlock"), ["photos/a.txt"]);
    let count = desk.library.count(id).unwrap();
    assert_eq!((count.files, count.photos, count.skipped), (1, 3, 0));

    desk.library.read_photos(id, true).unwrap();
    // The copy costs nothing.
    assert_eq!(desk.catch_up(), (0, 2, 0));
    let count = desk.library.count(id).unwrap();
    assert_eq!((count.files, count.photos), (4, 0));
    let read = desk.find("\"shortest path\"");
    assert!(read.contains(&"photos/board.jpg".to_owned()), "{read:?}");
    assert!(read.contains(&"photos/copy/board again.jpg".to_owned()));
    assert_eq!(desk.catch_up(), (0, 0, 0));
    // A new photo in the same folder.
    desk.file("photos/new.jpg", [page.clone(), vec![0]].concat());
    assert_eq!(desk.catch_up(), (1, 1, 0));

    // In another language there may be other words on them.
    let both = ["eng".to_owned(), "ben".to_owned()];
    desk.library.photos_are_in(&both).unwrap();
    assert_eq!(desk.catch_up().1, 3);
    desk.library.photos_are_in(&both).unwrap();
    desk.library.photos_are_in(&[]).unwrap();
    assert_eq!(desk.library.folders().languages, both);
    assert_eq!(desk.catch_up(), (0, 0, 0));

    desk.library.read_photos(id, false).unwrap();
    desk.catch_up();
    let count = desk.library.count(id).unwrap();
    assert_eq!((count.files, count.photos), (1, 4));
    assert_eq!(desk.catch_up(), (0, 0, 0));
}

#[test]
fn what_is_left_out_is_named_with_its_reason() {
    let desk = Desk::new();
    desk.file("notes/a.txt", "anchor");
    desk.file("notes/locked.pdf", fs::read(fixture("locked.pdf")).unwrap());
    desk.file("notes/film.mp4", fs::read(fixture("clip.mp4")).unwrap());
    let half = fs::read(fixture("letter.docx")).unwrap();
    desk.file("notes/half.docx", &half[..half.len() / 2]);
    let id = desk.add("notes");
    desk.catch_up();
    let skipped = desk.library.skipped(id).unwrap();
    let named: Vec<_> = skipped
        .iter()
        .map(|(path, why)| (path.file_name().unwrap().to_str().unwrap(), why))
        .collect();
    assert!(
        matches!(
            named.as_slice(),
            [
                ("half.docx", Skip::Damaged(_)),
                ("locked.pdf", Skip::Password)
            ]
        ),
        "{named:?}"
    );
    let count = desk.library.count(id).unwrap();
    assert_eq!((count.files, count.skipped), (1, 2));
    // Its name is found all the same.
    let hits = desk.library.search("film", 5).unwrap().hits;
    assert_eq!(hits[0].place, Place::Name);
    assert!(hits[0].path.ends_with("film.mp4"));
}

#[test]
fn a_file_that_another_program_holds_is_read_later() {
    use std::os::windows::fs::OpenOptionsExt as _;
    let desk = Desk::new();
    let note = desk.file("notes/a.txt", "anchor");
    let id = desk.add("notes");
    let held = fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&note)
        .unwrap();
    desk.catch_up();
    assert!(matches!(
        desk.library.skipped(id).unwrap()[0].1,
        Skip::Unreadable(_)
    ));
    drop(held);
    assert_eq!(desk.catch_up(), (1, 0, 0));
    assert_eq!(desk.find("anchor"), ["notes/a.txt"]);
}

#[test]
fn a_file_in_the_cloud_is_not_fetched() {
    let desk = Desk::new();
    let note = desk.file("notes/a.txt", "anchor");
    let id = desk.add("notes");
    let mark = |sign: &str| {
        assert!(
            Command::new("attrib")
                .arg(sign)
                .arg(&note)
                .status()
                .unwrap()
                .success()
        );
    };
    mark("+o");
    desk.catch_up();
    assert_eq!(desk.library.skipped(id).unwrap()[0].1, Skip::InCloud);
    assert!(desk.find("anchor").is_empty());
    assert_eq!(desk.catch_up(), (0, 0, 0));
    // Somebody has opened it, and now it is here. Size and time are the same.
    mark("-o");
    assert_eq!(desk.catch_up(), (1, 0, 0));
    assert_eq!(desk.find("anchor"), ["notes/a.txt"]);
}

#[test]
fn a_chat_alone_and_the_answer_about_its_days() {
    let desk = Desk::new();
    let chat = "03/04/2026, 14:05 - Nadia: anchor\n04/04/2026, 14:05 - Rafi: ok\n";
    desk.file("downloads/WhatsApp Chat with Nadia.txt", chat);
    desk.file("downloads/other.txt", "anchor");
    let id = desk.add("downloads/WhatsApp Chat with Nadia.txt");
    let day = || {
        desk.library.search("anchor", 5).unwrap().hits[0]
            .place
            .clone()
    };
    assert_eq!(desk.catch_up(), (1, 0, 0));
    assert_eq!(day(), Place::Day("2026-04-03".into()));
    assert_eq!(desk.library.count(id).unwrap().day_or_month, 1);
    desk.library.day_comes_first(false).unwrap();
    assert_eq!(desk.catch_up(), (1, 0, 0));
    assert_eq!(day(), Place::Day("2026-03-04".into()));
    assert_eq!(desk.catch_up(), (0, 0, 0));
    // The same answer again is no work.
    desk.library.day_comes_first(false).unwrap();
    assert_eq!(desk.catch_up(), (0, 0, 0));
    assert_eq!(desk.library.search("anchor", 5).unwrap().hits.len(), 1);
}

#[test]
fn it_goes_on_where_it_was_stopped() {
    let desk = Desk::new();
    for i in 0..150 {
        desk.file(&format!("notes/{i}.txt"), format!("anchor number{i}"));
    }
    desk.add("notes");
    let cancel = Cancel::default();
    let result = desk.catch_up_until(&cancel, &mut |done| {
        if done == 70 {
            cancel.cancel();
        }
    });
    assert!(matches!(result, Err(Problem::Cancelled)), "{result:?}");
    let so_far = desk.library.search("anchor", 200).unwrap().hits.len();
    assert!((70..140).contains(&so_far), "{so_far}");
    // Also after Quintray was closed.
    let again = Library::open(desk.data.path()).unwrap();
    let eyes = Eyes {
        languages: Vec::new(),
        own_languages: None,
    };
    let caught = again
        .catch_up(&desk.engines, &eyes, &Cancel::default(), &mut |_| {})
        .unwrap();
    assert_eq!(caught.read, 150 - so_far);
    assert_eq!(again.search("anchor", 200).unwrap().hits.len(), 150);
}

#[test]
fn the_list_of_folders_is_kept_and_checked() {
    let desk = Desk::new();
    desk.file("Notes/a.txt", "anchor");
    let id = desk.add("Notes");
    desk.library.read_photos(id, true).unwrap();
    for same in ["notes", "NOTES/"] {
        let again = desk.library.add(&desk.person.path().join(same));
        assert!(
            matches!(again, Err(FolderError::Already)),
            "{same}: {again:?}"
        );
    }
    assert!(matches!(
        desk.library.add(&desk.path("nothing")),
        Err(FolderError::NotThere)
    ));
    assert!(matches!(
        desk.library.read_photos(99, true),
        Err(FolderError::NotThere)
    ));

    let kept = Folders::load(desk.data.path());
    assert_eq!(kept, desk.library.folders());
    assert!(kept.all[0].photos);
    // A number is not used twice, or old words could come back under a new folder.
    desk.library.remove(id).unwrap();
    assert_ne!(desk.add("Notes"), id);

    // A list that nobody can read is an empty one, and what it held is not searched any more.
    desk.catch_up();
    fs::write(desk.data.path().join("folders.json"), "{ half").unwrap();
    let library = Library::open(desk.data.path()).unwrap();
    assert!(library.folders().all.is_empty());
    assert!(library.search("anchor", 5).unwrap().hits.is_empty());
}

#[test]
fn a_folder_that_is_removed_while_it_is_read_does_not_come_back() {
    let desk = Desk::new();
    for i in 0..100 {
        desk.file(&format!("notes/{i}.txt"), "anchor");
    }
    let id = desk.add("notes");
    for forget in [false, true] {
        desk.catch_up_until(&Cancel::default(), &mut |done| {
            if done == 30 && forget {
                desk.library.forget().unwrap();
            } else if done == 30 {
                desk.library.remove(id).unwrap();
            }
        })
        .unwrap();
        assert!(desk.find("anchor").is_empty(), "{forget}");
        assert!(!desk.is_on_the_drive("anchor"), "{forget}");
        if !forget {
            desk.add("notes");
        }
    }
}
