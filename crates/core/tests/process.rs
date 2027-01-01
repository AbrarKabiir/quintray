//! How Quintray starts, watches and stops an engine.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::fs;
use std::io::{BufRead, BufReader};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use quintray_core::process::{Cancel, Run, RunError};
use windows::Win32::System::Threading::CREATE_DEFAULT_ERROR_MODE;

fn fake() -> Run {
    Run::new(env!("CARGO_BIN_EXE_fake-engine"))
}

fn lines(run: &Run) -> Vec<String> {
    let mut lines = Vec::new();
    run.lines(&Cancel::default(), |line| lines.push(line.to_owned()))
        .unwrap();
    lines
}

fn is_running(pid: &str) -> bool {
    let list = Command::new("tasklist")
        .args(["/FI", &format!("PID eq {pid}"), "/NH"])
        .output()
        .unwrap();
    String::from_utf8_lossy(&list.stdout).contains("fake-engine")
}

fn wait_until_gone(pid: &str) {
    let start = Instant::now();
    while is_running(pid) {
        assert!(start.elapsed() < Duration::from_secs(5), "{pid} still runs");
    }
}

#[test]
fn an_engine_gets_no_more_memory_than_it_may_have() {
    let eats = fake().args(["eat", "300"]);
    assert_eq!(lines(&eats).last().unwrap(), "full after 300");
    let mut eaten = 0;
    let result = eats
        .most_memory(100 << 20)
        .lines(&Cancel::default(), |_| eaten += 1);
    assert!(matches!(result, Err(RunError::Failed { .. })), "{result:?}");
    assert!((50..100).contains(&eaten), "{eaten}");
}

#[test]
fn arguments_arrive_exactly_as_they_were_given() {
    let odd = [
        "two words",
        r#"a "quote""#,
        r"ends with \",
        r#"\" & calc"#,
        "100%PATH%",
        "$(calc)",
        "ছবি 🏖️",
        "-i",
        "*.jpg",
        "",
        "a'b`c^d|e>f",
    ];
    assert_eq!(lines(&fake().args(["say-args"]).args(odd)), odd);
}

#[test]
fn the_input_can_be_read_but_not_changed() {
    let folder = tempfile::tempdir().unwrap();
    let input = folder.path().join("ছবি %d.bin");
    fs::write(&input, vec![7; 100_000]).unwrap();
    let said = lines(&fake().args(["read-input"]).input(&input));
    assert_eq!(said, ["100000", "refused"]);
    assert_eq!(fs::read(&input).unwrap(), vec![7; 100_000]);
}

#[test]
fn the_output_can_go_straight_into_a_file() {
    let folder = tempfile::tempdir().unwrap();
    let (input, output) = (folder.path().join("in"), folder.path().join("out.partial"));
    let bytes: Vec<u8> = (0..300_000_u32).map(|n| n.to_le_bytes()[0]).collect();
    fs::write(&input, &bytes).unwrap();
    fs::write(&output, "").unwrap();
    let run = fake().args(["copy"]).input(&input).save_to(&output);
    run.finish(&Cancel::default()).unwrap();
    assert_eq!(fs::read(&output).unwrap(), bytes);
}

#[test]
fn progress_arrives_while_the_engine_works() {
    let start = Instant::now();
    let mut first = None;
    fake()
        .args(["tick", "5", "100"])
        .lines(&Cancel::default(), |_| {
            first.get_or_insert_with(|| start.elapsed());
        })
        .unwrap();
    let total = start.elapsed();
    assert!(first.unwrap() + Duration::from_millis(350) < total);
}

#[test]
fn a_talkative_engine_does_not_block() {
    let output = fake().args(["noise"]).read(&Cancel::default()).unwrap();
    assert_eq!(output.stdout.len(), 3_000_000);
    assert!(output.log.starts_with("xxx") && output.log.len() < 100_000);
}

#[test]
fn a_failure_comes_with_the_reason_the_engine_gave() {
    match fake().args(["fail"]).finish(&Cancel::default()) {
        Err(RunError::Failed { code, log }) => {
            assert_eq!(code, Some(3));
            assert_eq!(log.trim(), "moov atom not found");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_missing_engine_says_so() {
    let run = Run::new(r"D:\nowhere\ffmpeg.exe");
    let result = run.finish(&Cancel::default());
    assert!(matches!(result, Err(RunError::Missing(_))), "{result:?}");
}

#[test]
fn a_missing_input_is_not_a_missing_engine() {
    let result = fake()
        .input(r"D:\nowhere\photo.jpg")
        .finish(&Cancel::default());
    assert!(matches!(result, Err(RunError::Input(_))), "{result:?}");
}

#[test]
fn cancel_stops_the_engine_at_once() {
    let cancel = Cancel::default();
    let mut pid = String::new();
    let mut asked = None;
    let result = fake().args(["hang"]).lines(&cancel, |line| {
        line.clone_into(&mut pid);
        asked = Some(Instant::now());
        cancel.cancel();
    });
    assert!(matches!(result, Err(RunError::Cancelled)), "{result:?}");
    assert!(asked.unwrap().elapsed() < Duration::from_millis(500));
    assert!(!is_running(&pid));
}

#[test]
fn a_cancelled_job_starts_no_engine() {
    let cancel = Cancel::default();
    cancel.cancel();
    let mut said = 0;
    let result = fake()
        .args(["tick", "1", "0"])
        .lines(&cancel, |_| said += 1);
    assert!(matches!(result, Err(RunError::Cancelled)), "{result:?}");
    assert_eq!(said, 0);
}

#[test]
fn an_engine_that_does_nothing_is_stopped() {
    let run = fake().args(["hang"]).patience(Duration::from_secs(1));
    let result = run.finish(&Cancel::default());
    assert!(matches!(result, Err(RunError::Stuck)), "{result:?}");
}

#[test]
fn an_engine_that_works_in_silence_is_left_alone() {
    let run = fake()
        .args(["work-silently", "2500"])
        .patience(Duration::from_secs(1));
    run.finish(&Cancel::default()).unwrap();
}

/// FFmpeg goes on printing its progress four times a second while the graphics chip hangs.
#[test]
fn an_engine_that_only_talks_is_stopped() {
    let run = fake()
        .args(["hang-and-talk", "4000"])
        .patience(Duration::from_secs(1));
    let result = run.lines(&Cancel::default(), |_| {});
    assert!(matches!(result, Err(RunError::Stuck)), "{result:?}");
}

#[test]
fn an_engine_that_waits_for_a_slow_drive_is_left_alone() {
    let run = fake()
        .args(["read-slowly", "2500"])
        .patience(Duration::from_secs(1));
    run.finish(&Cancel::default()).unwrap();
}

#[test]
fn engines_run_at_low_priority_in_their_own_folder() {
    let own: PathBuf = env!("CARGO_BIN_EXE_fake-engine").into();
    let folder = lines(&fake().args(["folder"]));
    assert_eq!(PathBuf::from(&folder[0]), own.parent().unwrap());

    let cancel = Cancel::default();
    let mut priority = String::new();
    let _ = fake().args(["hang"]).lines(&cancel, |pid| {
        let ask = format!("(Get-Process -Id {pid}).PriorityClass");
        let said = Command::new("powershell")
            .args(["-NoProfile", "-Command", &ask])
            .output()
            .unwrap();
        priority = String::from_utf8_lossy(&said.stdout).trim().to_owned();
        cancel.cancel();
    });
    assert_eq!(priority, "BelowNormal");
}

#[test]
fn no_engine_is_left_when_quintray_is_killed() {
    let mut quintray = Command::new(env!("CARGO_BIN_EXE_fake-engine"))
        .arg("be-quintray")
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut pid = String::new();
    BufReader::new(quintray.stdout.take().unwrap())
        .read_line(&mut pid)
        .unwrap();
    let pid = pid.trim();
    assert!(is_running(pid));
    // The same as "End task": Quintray gets no chance to clean up.
    quintray.kill().unwrap();
    quintray.wait().unwrap();
    wait_until_gone(pid);
}

#[test]
fn a_panic_leaves_no_engine() {
    let (send, pid) = std::sync::mpsc::channel();
    let job = thread::spawn(move || {
        let _ = fake().args(["hang"]).lines(&Cancel::default(), |line| {
            send.send(line.to_owned()).unwrap();
            panic!("a bug");
        });
    });
    let pid = pid.recv().unwrap();
    assert!(job.join().is_err());
    wait_until_gone(&pid);
}

/// Windows sends a part of a crashed program's memory to Microsoft, and a document may be in it.
#[test]
fn no_crash_of_an_engine_is_reported_to_microsoft() {
    let says = |how: &str| {
        let said = Command::new(env!("CARGO_BIN_EXE_fake-engine"))
            .arg(how)
            // Else the program would take over what this test was started with.
            .creation_flags(CREATE_DEFAULT_ERROR_MODE.0)
            .output()
            .unwrap();
        String::from_utf8(said.stdout).unwrap().trim().to_owned()
    };
    assert_eq!(says("reports-crashes"), "true", "the usual way of Windows");
    assert_eq!(says("crash-in-private"), "false");
}

#[test]
fn every_program_of_quintray_crashes_in_private() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for main in [
        "crates/core/pages/main.rs",
        "crates/core/office/main.rs",
        "crates/cli/src/main.rs",
        "apps/desktop/src-tauri/src/main.rs",
    ] {
        let code = fs::read_to_string(root.join(main)).unwrap();
        let (_, body) = code.split_once("\nfn main() -> ExitCode {\n").unwrap();
        let first = body.lines().next().unwrap().trim();
        assert!(first.ends_with("crash_in_private();"), "{main}: {first}");
    }
}
