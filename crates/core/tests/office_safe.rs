//! What happens when something goes wrong while Office works. These tests need Microsoft Office.
//!
//! They look at which programs are running and at Office's own notes about broken starts, so nobody
//! should use Office meanwhile.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;
#[path = "common/macros.rs"]
mod macros;

use std::collections::BTreeSet;
use std::io::{BufRead, BufReader, Cursor, Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};
use std::{env, fs};

use common::{Workplace, fixture};
use quintray_core::convert::{Done, Problem, Stage};
use quintray_core::office::driver::Line;
use quintray_core::office::to_pdf::OfficePdf;
use quintray_core::office::{App, notes};
use quintray_core::process::Cancel;
use winreg::RegKey;
use winreg::enums::HKEY_CURRENT_USER;
use zip::write::SimpleFileOptions;

const PROGRAMS: [&str; 3] = ["WINWORD.EXE", "EXCEL.EXE", "POWERPNT.EXE"];
const JOBS: [(App, &str, &str, &str); 3] = [
    (App::Word, "word", "letter.docx", PROGRAMS[0]),
    (App::Excel, "excel", "marks.xlsx", PROGRAMS[1]),
    (App::PowerPoint, "powerpoint", "slides.pptx", PROGRAMS[2]),
];

/// Only one of these tests may run at a time.
fn alone() -> MutexGuard<'static, ()> {
    static ALONE: Mutex<()> = Mutex::new(());
    ALONE.lock().unwrap_or_else(PoisonError::into_inner)
}

fn running(program: &str) -> Vec<u32> {
    let filter = format!("IMAGENAME eq {program}");
    let said = Command::new("tasklist")
        .args(["/fi", &filter, "/fo", "csv", "/nh"])
        .output();
    let text = String::from_utf8_lossy(&said.unwrap().stdout).into_owned();
    let numbers = text
        .lines()
        .filter_map(|line| line.split("\",\"").nth(1)?.parse().ok());
    numbers.collect()
}

/// Everything that a killed Office could leave for its next start: notes in the registry and links to
/// recent files.
fn traces() -> BTreeSet<String> {
    let mut all = BTreeSet::new();
    let root = RegKey::predef(HKEY_CURRENT_USER);
    for (app, ..) in JOBS {
        let key = format!(r"Software\Microsoft\Office\16.0\{}\Resiliency", app.name());
        for part in ["StartupItems", "DisabledItems", "DocumentRecovery"] {
            let Ok(key) = root.open_subkey(format!(r"{key}\{part}")) else {
                continue;
            };
            let values = key.enum_values_os_string().flatten();
            all.extend(values.map(|(name, _)| format!("{app:?} {part} {name:?}")));
            all.extend(key.enum_keys().flatten().map(|name| {
                let notes = key.open_subkey(&name).map(|k| k.enum_values().count());
                format!("{app:?} {part} {name} with {} notes", notes.unwrap_or(0))
            }));
        }
    }
    let data = PathBuf::from(env::var_os("APPDATA").unwrap());
    for folder in [r"Microsoft\Office\Recent", r"Microsoft\Windows\Recent"] {
        let links = fs::read_dir(data.join(folder))
            .into_iter()
            .flatten()
            .flatten();
        let links = links.map(|link| link.file_name().to_string_lossy().into_owned());
        all.extend(links.filter(|name| name.starts_with(notes::NAME)));
    }
    all
}

fn wait_until(what: &str, seconds: u64, mut is_so: impl FnMut() -> bool) {
    let start = Instant::now();
    while !is_so() {
        assert!(
            start.elapsed() < Duration::from_secs(seconds),
            "waited too long: {what}"
        );
        thread::sleep(Duration::from_millis(100));
    }
}

fn task(work: &Workplace, input: &Path) -> OfficePdf {
    OfficePdf {
        input: input.to_owned(),
        microsoft: true,
        folder: work.folder().to_owned(),
    }
}

fn to_pdf(work: &Workplace, input: &Path) -> Result<Done, Problem> {
    work.run(&task(work, input))
}

/// The small program, started directly, with the Office that belongs to it. Whoever drops `child`'s
/// standard input stops it.
struct Started {
    child: Child,
    said: BufReader<Box<dyn Read>>,
    office: u32,
}

fn start(order: &str, input: &Path, output: &Path) -> Started {
    let mut child = Command::new(env!("CARGO_BIN_EXE_quintray-office"))
        .args(["to-pdf", order])
        .args([input, output])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let out: Box<dyn Read> = Box::new(child.stdout.take().unwrap());
    let mut said = BufReader::new(out);
    let mut line = String::new();
    said.read_line(&mut line).unwrap();
    let Ok(Line::Process(office)) = serde_json::from_str(&line) else {
        panic!("{line:?}");
    };
    Started {
        child,
        said,
        office,
    }
}

/// A copy with a name like the ones that Quintray uses.
fn copy_of(work: &Workplace, file: &str) -> PathBuf {
    let number = work.folder().file_name().unwrap().to_string_lossy();
    let name = format!("{}{}-{file}", notes::NAME, number.trim_start_matches('.'));
    work.input(&name, &fs::read(fixture(file)).unwrap())
}

fn powershell(script: &str) -> String {
    let said = Command::new("powershell")
        .args(["-NoProfile", "-Command", script])
        .output()
        .unwrap();
    let wrong = String::from_utf8_lossy(&said.stderr);
    assert!(said.status.success() && wrong.is_empty(), "{wrong}");
    String::from_utf8_lossy(&said.stdout).trim().to_owned()
}

/// A Word file in which some parts are changed and others are added.
fn letter_with(
    work: &Workplace,
    name: &str,
    changes: &[(&str, &dyn Fn(String) -> String)],
    added: &[(&str, Vec<u8>)],
) -> PathBuf {
    let letter = fs::File::open(fixture("letter.docx")).unwrap();
    let mut old = zip::ZipArchive::new(letter).unwrap();
    let mut new = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..old.len() {
        let mut file = old.by_index(i).unwrap();
        let name = file.name().unwrap().into_owned();
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        if let Some((_, change)) = changes.iter().find(|(part, _)| *part == name) {
            bytes = change(String::from_utf8(bytes).unwrap()).into_bytes();
        }
        new.start_file(name, SimpleFileOptions::default()).unwrap();
        new.write_all(&bytes).unwrap();
    }
    for (name, bytes) in added {
        new.start_file(*name, SimpleFileOptions::default()).unwrap();
        new.write_all(bytes).unwrap();
    }
    work.input(name, &new.finish().unwrap().into_inner())
}

/// The worst case: the small program itself is killed and can tidy up nothing.
#[test]
fn office_ends_with_the_program_that_uses_it() {
    let _alone = alone();
    let work = Workplace::new();
    let traces_before = traces();
    for (app, order, file, program) in JOBS {
        let before = running(program);
        let input = copy_of(&work, file);
        let mut it = start(order, &input, &work.folder().join("never.pdf"));
        assert!(running(program).contains(&it.office) && !before.contains(&it.office));
        it.child.kill().unwrap();
        it.child.wait().unwrap();
        wait_until(program, 10, || !running(program).contains(&it.office));
        assert_eq!(running(program), before);
        // What Quintray would have done. The traces must not stay on this PC either.
        notes::remove(app, it.office, &input);
        assert_eq!(traces(), traces_before, "{order}");
    }
}

/// Office is stopped at every moment: before it has a process, while it starts, and at work.
#[test]
fn a_cancel_leaves_no_office_and_no_question_for_its_next_start() {
    let _alone = alone();
    let work = Workplace::new();
    let traces_before = traces();
    for (_, order, file, program) in JOBS {
        let before = running(program);
        for wait in [0, 400, 900, 1500, 2500] {
            let cancel = Cancel::default();
            let result = work.run_until(&task(&work, &fixture(file)), &cancel, &mut |stage| {
                if matches!(stage, Stage::Converting(_)) && !cancel.is_cancelled() {
                    let cancel = cancel.clone();
                    thread::spawn(move || {
                        thread::sleep(Duration::from_millis(wait));
                        cancel.cancel();
                    });
                }
            });
            assert!(
                matches!(result, Err(Problem::Cancelled) | Ok(_)),
                "{order} {wait}: {result:?}"
            );
            assert_eq!(running(program), before, "{order} after {wait} ms");
            assert_eq!(traces(), traces_before, "{order} after {wait} ms");
        }
    }
}

#[test]
fn nothing_is_left_when_quintray_is_killed() {
    let _alone = alone();
    let traces_before = traces();
    for (_, order, file, program) in JOBS {
        let before = running(program);
        for wait in [0, 1500] {
            let work = Workplace::new();
            let data = tempfile::tempdir().unwrap();
            let mut quintray = Command::new(env!("CARGO_BIN_EXE_fake-engine"))
                .arg("use-office")
                .args([data.path(), &fixture(file), work.folder()])
                .stdout(Stdio::piped())
                .spawn()
                .unwrap();
            let mut line = String::new();
            let mut says = BufReader::new(quintray.stdout.take().unwrap());
            says.read_line(&mut line).unwrap();
            assert_eq!(line.trim(), "running");
            thread::sleep(Duration::from_millis(wait));
            quintray.kill().unwrap();
            quintray.wait().unwrap();
            wait_until("quintray-office", 15, || {
                running("quintray-office.exe").is_empty()
            });
            assert_eq!(running(program), before, "{order} after {wait} ms");
            assert_eq!(traces(), traces_before, "{order} after {wait} ms");
        }
    }
}

#[test]
fn after_a_job_nothing_is_left_running() {
    let _alone = alone();
    let work = Workplace::new();
    let traces_before = traces();
    let before = PROGRAMS.map(running);
    for (_, _, file, _) in JOBS {
        to_pdf(&work, &fixture(file)).unwrap();
    }
    assert_eq!(PROGRAMS.map(running), before);
    assert_eq!(traces(), traces_before);
}

/// Stands for a question that Office asks nobody: it does not go on, and does no work. That can happen
/// while it starts, when nobody knows its process yet, and later at work.
#[test]
fn an_office_that_waits_for_ever_is_ended() {
    let _alone = alone();
    let work = Workplace::new();
    let letter = many_letters(&work);
    let traces_before = traces();
    for wait in [100, 1500] {
        let before = running(PROGRAMS[0]);
        let halt = thread::spawn(move || {
            let mut office = 0;
            // After a Word that never started, Windows starts no other one until 90 seconds have
            // passed. Quintray gives up after 60, so the next job waits for the other 30.
            wait_until("Word", 50, || {
                let new = running(PROGRAMS[0])
                    .into_iter()
                    .find(|p| !before.contains(p));
                office = new.unwrap_or(0);
                office != 0
            });
            thread::sleep(Duration::from_millis(wait));
            powershell(&format!(
                "Add-Type -Namespace Q -Name N -MemberDefinition '[DllImport(\"ntdll.dll\")] public static extern int NtSuspendProcess(System.IntPtr p);'; \
                 [void][Q.N]::NtSuspendProcess((Get-Process -Id {office}).Handle)"
            ));
            office
        });
        let result = to_pdf(&work, &letter);
        let halted = halt.join();
        let office =
            halted.unwrap_or_else(|_| panic!("{wait}: Word was not there, and then: {result:?}"));
        assert_eq!(
            result.unwrap_err().to_string(),
            "Word stopped working.",
            "{wait}"
        );
        assert!(!running(PROGRAMS[0]).contains(&office), "{wait}");
        assert_eq!(traces(), traces_before, "{wait}");
    }
}

/// The letter so many times that Word needs a few seconds for it.
fn many_letters(work: &Workplace) -> PathBuf {
    let long = |text: String| {
        let start = text.find("<w:body>").unwrap() + "<w:body>".len();
        let line = "<w:p><w:r><w:t>One more line of a very long letter.</w:t></w:r></w:p>";
        format!(
            "{}{}{}",
            &text[..start],
            line.repeat(60_000),
            &text[start..]
        )
    };
    let changes: [(&str, &dyn Fn(String) -> String); 1] = [("word/document.xml", &long)];
    letter_with(work, &format!("{}long.docx", notes::NAME), &changes, &[])
}

/// Somebody opens a document by hand, and Windows gives it to the Word that we have started. From
/// then on that Word belongs to the person.
#[test]
fn a_document_that_a_person_opens_is_never_closed() {
    let _alone = alone();
    let work = Workplace::new();
    let input = many_letters(&work);
    let mut it = start("word", &input, &work.folder().join("letter.pdf"));
    let office = it.office;
    // The same as a window that a person has opened: it can be seen.
    let shown = powershell(&format!(
        "Add-Type -TypeDefinition 'using System; using System.Text; using System.Runtime.InteropServices; public class W {{ \
         delegate bool Each(IntPtr h, IntPtr l); \
         [DllImport(\"user32.dll\")] static extern bool EnumWindows(Each e, IntPtr l); \
         [DllImport(\"user32.dll\")] static extern int GetWindowThreadProcessId(IntPtr h, out int p); \
         [DllImport(\"user32.dll\")] static extern bool ShowWindow(IntPtr h, int n); \
         [DllImport(\"user32.dll\", CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n); \
         public static string Show(int of) {{ string r=\"none\"; EnumWindows((h,l)=>{{ int p; GetWindowThreadProcessId(h, out p); \
         var s=new StringBuilder(99); GetClassName(h,s,99); if(p==of && s.ToString()==\"OpusApp\") {{ ShowWindow(h,4); r=\"shown\"; }} \
         return true; }}, IntPtr.Zero); return r; }} }}'; [W]::Show({office})"
    ));
    assert_eq!(shown, "shown");
    // Both ways to end: the polite one, and then the other.
    drop(it.child.stdin.take());
    thread::sleep(Duration::from_secs(1));
    let _ = it.child.kill();
    it.child.wait().unwrap();
    thread::sleep(Duration::from_secs(1));
    let survived = running(PROGRAMS[0]).contains(&office);
    // This Word was started by the test, so the test may end it.
    let _ = Command::new("taskkill")
        .args(["/f", "/pid", &office.to_string()])
        .output();
    wait_until("the end", 10, || !running(PROGRAMS[0]).contains(&office));
    notes::remove(App::Word, office, &input);
    assert!(survived, "Word was closed although somebody could see it");
}

/// The person writes in Word while Quintray uses another one.
#[test]
fn an_open_word_goes_on_undisturbed() {
    let _alone = alone();
    let work = Workplace::new();
    let at_first = running(PROGRAMS[0]);
    let mut theirs = Command::new("powershell")
        .args(["-NoProfile", "-Command"])
        .arg(
            "$w=New-Object -ComObject Word.Application; $w.Visible=$true; $w.WindowState=2; \
             $d=$w.Documents.Add(); $d.Range().Text='not saved yet'; 'open'; [void][Console]::In.ReadLine(); \
             $d.Range().Text.Trim(); $w.Documents.Count; $no=0; $d.Close([ref]$no); $w.Quit([ref]$no)",
        )
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut says = BufReader::new(theirs.stdout.take().unwrap()).lines();
    assert_eq!(says.next().unwrap().unwrap(), "open");
    let before = running(PROGRAMS[0]);
    let done = to_pdf(&work, &fixture("letter.docx"));
    let after = running(PROGRAMS[0]);
    theirs.stdin.take().unwrap().write_all(b"\n").unwrap();
    let said: Vec<String> = says.map_while(Result::ok).collect();
    theirs.wait().unwrap();
    // Word takes its time to leave, and the next test wants to be alone.
    wait_until("their Word", 60, || running(PROGRAMS[0]) == at_first);
    assert!(done.is_ok(), "{done:?}");
    assert_eq!(after, before);
    assert_eq!(said, ["not saved yet", "1"]);
}

#[test]
fn an_open_powerpoint_is_not_touched() {
    let _alone = alone();
    let work = Workplace::new();
    let input = copy_of(&work, "slides.pptx");
    // Stands for the person's own PowerPoint.
    let mut theirs = start("powerpoint", &input, &work.folder().join("theirs.pdf"));
    let problem = to_pdf(&work, &fixture("slides.pptx")).unwrap_err();
    assert_eq!(
        problem.to_string(),
        "PowerPoint is open. Close it first, so that Quintray does not touch your work."
    );
    // The other one goes on and finishes.
    let mut rest = String::new();
    theirs.said.read_to_string(&mut rest).unwrap();
    assert!(rest.contains("saved"), "{rest}");
    assert!(theirs.child.wait().unwrap().success());
}

#[test]
fn a_macro_does_not_run() {
    let _alone = alone();
    let work = Workplace::new();
    let mark = work.folder().join("macro-was-here.txt");
    let body = format!(
        "Open \"{}\" For Output As #1\r\nClose #1\r\nEnd Sub\r\n",
        mark.display()
    );
    let project = macros::vba_project(&format!("Private Sub Document_Open()\r\n{body}"));
    let types = |text: String| {
        text.replace(
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml",
            "application/vnd.ms-word.document.macroEnabled.main+xml",
        )
        .replacen(
            "<Default ",
            "<Default Extension=\"bin\" ContentType=\"application/vnd.ms-office.vbaProject\"/><Override PartName=\"/word/vbaData.xml\" ContentType=\"application/vnd.ms-word.vbaData+xml\"/><Default ",
            1,
        )
    };
    let links = |text: String| {
        let link = "<Relationship Id=\"rIdMacro\" Type=\"http://schemas.microsoft.com/office/2006/relationships/vbaProject\" Target=\"vbaProject.bin\"/></Relationships>";
        text.replace("</Relationships>", link)
    };
    let changes: [(&str, &dyn Fn(String) -> String); 2] = [
        ("[Content_Types].xml", &types),
        ("word/_rels/document.xml.rels", &links),
    ];
    let name = format!("{}macro.docm", notes::NAME);
    // Word only looks for `Document_Open` when this part says that there is one.
    let events = "<wne:vbaSuppData xmlns:wne=\"http://schemas.microsoft.com/office/word/2006/wordml\"><wne:docEvents><wne:eventDocOpen/></wne:docEvents></wne:vbaSuppData>";
    let to_events = "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.microsoft.com/office/2006/relationships/wordVbaData\" Target=\"vbaData.xml\"/></Relationships>";
    let parts = [
        ("word/vbaProject.bin", project),
        ("word/vbaData.xml", events.into()),
        ("word/_rels/vbaProject.bin.rels", to_events.into()),
    ];
    let letter = letter_with(&work, &name, &changes, &parts);

    // First the proof that it runs when a program does not forbid it.
    let before = running(PROGRAMS[0]);
    powershell(&format!(
        "$w=New-Object -ComObject Word.Application; $w.AutomationSecurity=1; \
         $d=$w.Documents.Open('{}',$false,$true,$false); $no=0; $d.Close([ref]$no); $w.Quit([ref]$no)",
        letter.display()
    ));
    let runs = mark.exists();
    let _ = fs::remove_file(&mark);
    wait_until("Word", 60, || running(PROGRAMS[0]) == before);
    assert!(runs, "this file is no test: its macro does not run");

    let done = to_pdf(&work, &letter).unwrap();
    assert!(!mark.exists(), "the macro ran");
    assert!(done.proof.starts_with("2 pages"), "{}", done.proof);
}

/// A picture on a server. Office would fetch it without asking.
#[test]
fn nothing_in_a_file_makes_office_connect() {
    let _alone = alone();
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    server.set_nonblocking(true).unwrap();
    let address = format!("http://{}/picture.png", server.local_addr().unwrap());
    let work = Workplace::new();
    let outside = |links: String| {
        let kind = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image";
        let link = format!(
            "<Relationship Id=\"rIdOutside\" Type=\"{kind}\" Target=\"{address}\" TargetMode=\"External\"/></Relationships>"
        );
        links.replace("</Relationships>", &link)
    };
    let shown = |text: String| {
        let picture = "<w:p><w:r><w:drawing><wp:inline xmlns:wp=\"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing\"><wp:extent cx=\"952500\" cy=\"952500\"/><wp:docPr id=\"99\" name=\"outside\"/><a:graphic xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\"><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><pic:pic xmlns:pic=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><pic:nvPicPr><pic:cNvPr id=\"99\" name=\"outside\"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:link=\"rIdOutside\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"952500\" cy=\"952500\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>";
        text.replacen("<w:p>", &format!("{picture}<w:p>"), 1)
    };
    let changes: [(&str, &dyn Fn(String) -> String); 2] = [
        ("word/_rels/document.xml.rels", &outside),
        ("word/document.xml", &shown),
    ];
    let name = format!("{}linked.docx", notes::NAME);
    let letter = letter_with(&work, &name, &changes, &[]);

    // First the proof that this file does it, when it is opened as it is.
    let output = work.folder().join("naive.pdf");
    let mut naive = start("word", &letter, &output);
    let mut called = false;
    wait_until("Word without our copy", 60, || {
        called |= server.accept().is_ok();
        called || naive.child.try_wait().unwrap().is_some()
    });
    drop(naive.child.stdin.take());
    naive.child.wait().unwrap();
    assert!(
        called,
        "this file is no test: Word did not ask for the picture"
    );
    while server.accept().is_ok() {}
    let _ = fs::remove_file(output);

    let done = to_pdf(&work, &letter).unwrap();
    assert!(server.accept().is_err(), "Word asked for the picture");
    let note = "1 part from the internet or another place was left out.".to_owned();
    assert!(done.notes.contains(&note), "{:?}", done.notes);
}
