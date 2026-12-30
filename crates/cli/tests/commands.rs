//! Runs the real program, as a person at a command line does.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::fs;
use std::io::{BufRead, BufReader};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use tempfile::TempDir;
use windows::Win32::System::Console::{CTRL_BREAK_EVENT, GenerateConsoleCtrlEvent};
use windows::Win32::System::Threading::CREATE_NEW_PROCESS_GROUP;

/// A folder with copies of some fixtures. The history of these runs is kept in it too.
struct Desk {
    folder: TempDir,
    data: TempDir,
}

struct Said {
    code: Option<i32>,
    out: String,
    err: String,
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name)
}

impl Desk {
    fn with(files: &[&str]) -> Self {
        let desk = Desk {
            folder: tempfile::tempdir().unwrap(),
            data: tempfile::tempdir().unwrap(),
        };
        for name in files {
            fs::copy(fixture(name), desk.path(name)).unwrap();
        }
        desk
    }

    fn path(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    fn files(&self) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(self.folder.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    fn quintray(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_quintray"));
        command
            .args(args)
            .current_dir(self.folder.path())
            .env("QUINTRAY_DATA_DIR", self.data.path());
        command
    }

    fn run(&self, args: &[&str]) -> Said {
        said(self.quintray(args))
    }
}

fn said(mut command: Command) -> Said {
    let output = command.output().unwrap();
    Said {
        code: output.status.code(),
        out: String::from_utf8(output.stdout).unwrap(),
        err: String::from_utf8(output.stderr).unwrap(),
    }
}

#[test]
fn it_says_which_version_it_is() {
    let said = Desk::with(&[]).run(&["--version"]);
    assert_eq!((said.code, said.out.trim()), (Some(0), "quintray 0.1.0"));
}

#[test]
fn new_files_are_saved_next_to_the_originals_and_named_on_the_output() {
    let desk = Desk::with(&["photo.heic", "photo.png"]);
    let said = desk.run(&["convert", "photo.heic", "photo.png", "--to", "JPG"]);
    assert_eq!(said.code, Some(0), "{}", said.err);
    let made = ["photo (2).jpg", "photo.jpg"];
    let all = ["photo (2).jpg", "photo.heic", "photo.jpg", "photo.png"];
    assert_eq!(desk.files(), all);
    // Only the names of the new files, one on each line, so another program can read them.
    let mut lines: Vec<_> = said.out.lines().map(PathBuf::from).collect();
    lines.sort();
    let mut names = Vec::new();
    for line in &lines {
        assert!(line.is_file() && line.is_absolute(), "{line:?}");
        names.push(line.file_name().unwrap().to_str().unwrap());
    }
    assert_eq!(names, made);
    assert!(said.err.contains("2 of 2 are ready."), "{}", said.err);
}

/// FFmpeg works in another folder, so a name that is relative to this one would mislead it.
#[test]
fn a_video_is_saved_where_the_person_is() {
    let desk = Desk::with(&["clip.avi"]);
    fs::create_dir(desk.path("new")).unwrap();
    for folder in [&[][..], &["--folder", "new"]] {
        let said = desk.run(&[&["convert", "clip.avi", "--to", "mp4"], folder].concat());
        assert_eq!(said.code, Some(0), "{}", said.err);
    }
    assert!(desk.path("clip.mp4").is_file() && desk.path("new/clip.mp4").is_file());

    let said = desk.run(&["convert", "clip.avi", "--to", "avi"]);
    assert_eq!(said.code, Some(1));
    let reason = "clip.avi: This file is AVI already.";
    assert!(said.err.contains(reason), "{}", said.err);
}

#[test]
fn another_folder_can_be_chosen() {
    let desk = Desk::with(&["photo.jpg"]);
    fs::create_dir(desk.path("new")).unwrap();
    let said = desk.run(&["convert", "photo.jpg", "--to", "webp", "--folder", "new"]);
    assert_eq!(said.code, Some(0), "{}", said.err);
    assert!(desk.path("new/photo.webp").is_file());
    assert_eq!(said.err, "Your file is ready.\n");

    let said = desk.run(&[
        "convert",
        "photo.jpg",
        "--to",
        "webp",
        "--folder",
        "nowhere",
    ]);
    assert_eq!((said.code, said.out.as_str()), (Some(1), ""));
    assert!(said.err.contains("photo.jpg: "), "{}", said.err);
    assert!(
        said.err.ends_with("Your file is not ready.\n"),
        "{}",
        said.err
    );
}

#[test]
fn one_bad_file_does_not_stop_the_others() {
    let desk = Desk::with(&["photo.jpg"]);
    fs::write(desk.path("letter.jpg"), "Dear Sami").unwrap();
    fs::create_dir(desk.path("album")).unwrap();
    let said = desk.run(&["convert", "letter.jpg", "album", "photo.jpg", "--to", "png"]);
    assert_eq!(said.code, Some(1));
    assert_eq!(said.out.lines().count(), 1);
    for line in [
        "letter.jpg: Quintray does not know this kind of file.",
        "album: This is a folder. Choose the files inside it.",
        "1 of 3 are ready.",
    ] {
        assert!(said.err.contains(line), "{line} in {}", said.err);
    }
    assert_eq!(
        desk.files(),
        ["album", "letter.jpg", "photo.jpg", "photo.png"]
    );
}

/// The command lines of Windows leave `*` and `?` to the program.
#[test]
fn a_star_stands_for_many_files() {
    let desk = Desk::with(&["photo.jpg", "photo.png", "tone.wav"]);
    fs::copy(fixture("photo.jpg"), desk.path("Beach [1].JPG")).unwrap();
    let said = desk.run(&["convert", "*.jpg", "--to", "bmp"]);
    assert_eq!(said.code, Some(0), "{}", said.err);
    assert_eq!(said.out.lines().count(), 2);
    assert!(desk.path("Beach [1].bmp").is_file() && desk.path("photo.bmp").is_file());

    let said = desk.run(&["convert", "ph?to.png", "--to", "tiff"]);
    assert_eq!((said.code, said.out.lines().count()), (Some(0), 1));

    let said = desk.run(&["convert", "*.gif", "--to", "png"]);
    assert_eq!(said.code, Some(1));
    assert!(said.err.contains("No file matches *.gif"), "{}", said.err);
}

#[test]
fn a_name_is_never_taken_for_a_command() {
    let desk = Desk::with(&[]);
    let odd = "-y & del $(x) `y` %PATH% ভ্রমণ.jpg";
    fs::copy(fixture("photo.jpg"), desk.path(odd)).unwrap();
    let said = desk.run(&["convert", "--to", "png", "--", odd]);
    assert_eq!(said.code, Some(0), "{}", said.err);
    assert_eq!(desk.files().len(), 2);
    assert!(desk.path(&odd.replace(".jpg", ".png")).is_file());
}

#[test]
fn an_unknown_format_is_a_mistake_in_the_command() {
    let desk = Desk::with(&["photo.jpg"]);
    let said = desk.run(&["convert", "photo.jpg", "--to", "docx"]);
    assert_eq!(said.code, Some(2));
    assert!(
        said.err.contains("Quintray does not know docx"),
        "{}",
        said.err
    );
    assert_eq!(desk.files(), ["photo.jpg"]);
}

#[test]
fn pdfs_are_joined_cut_and_put_in_order() {
    let desk = Desk::with(&["notes.pdf", "bangla.pdf"]);
    let done = |args: &[&str], made: &str| {
        let said = desk.run(args);
        assert_eq!(said.code, Some(0), "{args:?}: {}", said.err);
        assert_eq!(said.out.trim(), desk.path(made).to_str().unwrap());
    };
    done(&["join", "notes.pdf", "bangla.pdf"], "notes and 1 more.pdf");
    done(
        &["arrange", "notes.pdf", "--keep", "3,1-2", "--turn", "1:90"],
        "notes edited.pdf",
    );
    done(&["split", "notes.pdf"], "notes in parts");
    done(
        &["split", "notes.pdf", "--at", "1,2-3"],
        "notes in parts (2)",
    );
    let parts = |folder: &str| fs::read_dir(desk.path(folder)).unwrap().count();
    assert_eq!(
        (parts("notes in parts"), parts("notes in parts (2)")),
        (3, 2)
    );

    // Two files become one, so a missing one is a reason to stop.
    let said = desk.run(&["join", "notes.pdf", "more*.pdf"]);
    assert_eq!((said.code, said.out.as_str()), (Some(1), ""));
    assert!(
        said.err.contains("No file matches more*.pdf"),
        "{}",
        said.err
    );
}

#[test]
fn a_page_that_is_not_there_is_named_or_refused() {
    let desk = Desk::with(&["notes.pdf"]);
    let said = desk.run(&["arrange", "notes.pdf", "--keep", "1-9"]);
    assert_eq!(said.code, Some(1));
    let reason = "notes.pdf: This PDF does not have that page.";
    assert!(said.err.contains(reason), "{}", said.err);
    for wrong in ["0", "1-999999999999", "x"] {
        let said = desk.run(&["arrange", "notes.pdf", "--keep", wrong]);
        assert_eq!(said.code, Some(2), "{wrong}");
    }
    let said = desk.run(&["split", "notes.pdf", "--every", "0"]);
    assert_eq!(said.code, Some(2));
    assert_eq!(desk.files(), ["notes.pdf"]);
}

#[test]
fn pages_become_pictures_and_pictures_become_pages() {
    let desk = Desk::with(&["notes.pdf", "photo.jpg", "photo.png"]);
    let args = [
        "pictures",
        "notes.pdf",
        "--to",
        "jpg",
        "--dpi",
        "72",
        "--pages",
        "1,3",
    ];
    let said = desk.run(&args);
    assert_eq!(said.code, Some(0), "{}", said.err);
    assert_eq!(
        fs::read_dir(desk.path("notes as pictures"))
            .unwrap()
            .count(),
        2
    );

    let said = desk.run(&["to-pdf", "photo.jpg", "photo.png"]);
    assert_eq!(said.code, Some(0), "{}", said.err);
    assert_eq!(said.out.lines().count(), 1);
    assert!(desk.path("photo and 1 more.pdf").is_file());
}

#[test]
fn a_scan_is_read() {
    let desk = Desk::with(&["scan.pdf"]);
    let said = desk.run(&["read", "scan.pdf", "--language", "eng,ben"]);
    assert_eq!(said.code, Some(0), "{}", said.err);
    assert!(
        fs::read_to_string(desk.path("scan.txt"))
            .unwrap()
            .contains("[page 2]")
    );

    let said = desk.run(&["read", "scan.pdf", "--language", "xyz"]);
    assert_eq!(said.code, Some(1));
    let reason = "The file for reading xyz is missing.";
    assert!(said.err.contains(reason), "{}", said.err);

    let said = desk.run(&["languages"]);
    assert_eq!(said.code, Some(0));
    assert!(said.out.contains("ben      Bangla") && said.out.contains("eng      English"));
    // A person can add more.
    fs::create_dir(desk.data.path().join("languages")).unwrap();
    fs::write(desk.data.path().join("languages/tur.traineddata"), "x").unwrap();
    assert!(desk.run(&["languages"]).out.contains("tur      Turkish"));
}

#[test]
fn a_smaller_pdf_or_an_honest_no() {
    let desk = Desk::with(&["scan.pdf"]);
    let engines = PathBuf::from(std::env::var_os("QUINTRAY_ENGINES").unwrap());
    let made = Command::new(engines.join("ffmpeg/ffmpeg.exe"))
        .args(["-v", "error", "-f", "lavfi", "-i", "mandelbrot=s=1600x1200"])
        .args(["-frames:v", "1"])
        .arg(desk.path("photo.png"))
        .status();
    assert!(made.unwrap().success());
    let made = desk.run(&["to-pdf", "photo.png"]);
    assert_eq!(made.code, Some(0), "{}", made.err);
    let said = desk.run(&["shrink", "photo.pdf", "scan.pdf", "--smallest"]);
    assert_eq!(said.code, Some(1), "{}", said.err);
    let no = "scan.pdf: This PDF is already as small as Quintray can make it.";
    assert!(said.err.contains(no), "{}", said.err);
    let size = |name: &str| fs::metadata(desk.path(name)).unwrap().len();
    assert!(size("photo small.pdf") < size("photo.pdf"));
}

#[test]
fn every_pair_is_listed() {
    let said = Desk::with(&[]).run(&["formats"]);
    assert_eq!(said.code, Some(0));
    let line = |from: &str| {
        let mut lines = said.out.lines();
        let line = lines.find(|l| l.starts_with(&format!("{from} "))).unwrap();
        line[from.len()..].trim().to_owned()
    };
    assert_eq!(line("HEIC"), "JPG, PNG, WebP, AVIF, TIFF, BMP");
    assert_eq!(
        line("AVI"),
        "MP4, MKV, WebM, MOV, MP3, M4A, WAV, FLAC, OGG, GIF"
    );
    assert_eq!(line("OGG"), "MP3, M4A, WAV, FLAC");
    // Nothing is made from a GIF.
    assert_eq!(said.out.lines().count(), 17);
}

#[test]
fn it_says_which_engines_it_has() {
    let desk = Desk::with(&[]);
    let said = desk.run(&["engines"]);
    assert_eq!(said.code, Some(0), "{}", said.err);
    for (name, version) in [
        ("FFmpeg", "9.1"),
        ("ffprobe", "9.1"),
        ("ImageMagick", "7.1.2"),
        ("qpdf", "12.4.4"),
        ("PDFium", "162.0.8244"),
        ("Tesseract", "5.5.6"),
    ] {
        let mut lines = said.out.lines();
        let line = lines.find(|l| l.starts_with(name)).unwrap();
        assert!(line.contains(version), "{line}");
    }
    assert!(said.out.contains("Graphics chip"));

    let mut command = desk.quintray(&["engines"]);
    command.env("QUINTRAY_ENGINES", desk.folder.path());
    let bare = self::said(command);
    assert_eq!(bare.code, Some(1));
    assert_eq!(bare.out.matches("missing or does not start").count(), 6);

    let mut command = desk.quintray(&["convert", "a.jpg", "--to", "png"]);
    fs::copy(fixture("photo.jpg"), desk.path("a.jpg")).unwrap();
    command.env("QUINTRAY_ENGINES", desk.folder.path());
    let bare = self::said(command);
    assert_eq!(bare.code, Some(1));
    let reason = "a.jpg: ImageMagick is missing or does not start.";
    assert!(bare.err.contains(reason), "{}", bare.err);
}

#[test]
fn the_history_can_be_read_and_cleared() {
    let desk = Desk::with(&["photo.jpg"]);
    assert_eq!(desk.run(&["history"]).out.trim(), "Nothing yet.");
    fs::write(desk.path("letter.jpg"), "Dear Sami").unwrap();
    desk.run(&["convert", "photo.jpg", "--to", "png"]);
    desk.run(&["convert", "letter.jpg", "--to", "png"]);
    let said = desk.run(&["history"]);
    let lines: Vec<_> = said.out.lines().collect();
    assert_eq!(lines.len(), 2, "{lines:?}");
    // The newest comes first.
    assert!(lines[0].contains("letter.jpg") && lines[0].contains("does not know"));
    // With the whole path, because the next command may be given in another folder.
    let made = desk.path("photo.png").display().to_string();
    assert!(lines[1].starts_with("just now") && lines[1].ends_with(&made));
    assert_eq!(desk.run(&["history", "--last", "1"]).out.lines().count(), 1);

    assert_eq!(desk.run(&["history", "--clear"]).code, Some(0));
    assert_eq!(desk.run(&["history"]).out.trim(), "Nothing yet.");
    assert!(desk.path("photo.png").is_file(), "no file is deleted");
}

#[test]
fn ctrl_c_stops_the_job_and_leaves_nothing() {
    let desk = Desk::with(&[]);
    let engines = PathBuf::from(std::env::var_os("QUINTRAY_ENGINES").unwrap());
    let made = Command::new(engines.join("ffmpeg/ffmpeg.exe"))
        .args(["-v", "error", "-f", "lavfi", "-i"])
        .args(["testsrc2=s=1280x720:r=30:d=30", "-preset", "ultrafast"])
        .arg(desk.path("long.mp4"))
        .status();
    assert!(made.unwrap().success());

    let mut quintray = desk
        .quintray(&["convert", "long.mp4", "--to", "webm"])
        .creation_flags(CREATE_NEW_PROCESS_GROUP.0)
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    while desk.files().len() < 2 {
        assert_eq!(quintray.try_wait().unwrap(), None);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    // Windows lets a program send Ctrl+Break to one other program, but Ctrl+C only to all.
    #[allow(unsafe_code)]
    // SAFETY: the call takes two numbers and touches no memory of this program.
    unsafe { GenerateConsoleCtrlEvent(CTRL_BREAK_EVENT, quintray.id()) }.unwrap();
    let says = BufReader::new(quintray.stderr.take().unwrap());
    let lines: Vec<_> = says.lines().map(Result::unwrap).collect();
    assert_eq!(quintray.wait().unwrap().code(), Some(130), "{lines:?}");
    assert!(
        lines.contains(&"long.mp4: Cancelled.".to_owned()),
        "{lines:?}"
    );
    assert_eq!(desk.files(), ["long.mp4"]);
    assert!(desk.run(&["history"]).out.contains("Cancelled"));
}
