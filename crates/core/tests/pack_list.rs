//! Which files belong into an assignment.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::made::{self, made_up_key};
use quintray_core::convert::Problem;
use quintray_core::pack_list::{PackList, Reason, list};
use quintray_core::process::Cancel;

fn look(root: &Path) -> PackList {
    list(root, &BTreeSet::new(), &Cancel::default()).unwrap()
}

fn packed(list: &PackList) -> Vec<String> {
    let names = list
        .packed()
        .map(|entry| entry.path.to_string_lossy().replace('\\', "/"));
    names.collect()
}

fn reason<'a>(list: &'a PackList, path: &str) -> Option<&'a Reason> {
    let path: PathBuf = path.split('/').collect();
    let entry = list.entries.iter().find(|entry| entry.path == path);
    entry
        .unwrap_or_else(|| panic!("{path:?} is not listed"))
        .left_out
        .as_ref()
}

#[test]
fn a_project_is_packed_without_what_programs_make_again() {
    let place = tempfile::tempdir().unwrap();
    let list = look(&made::project(place.path()));
    let mut hoped = [
        ".env.example",
        "empty.txt",
        "report.pdf",
        "src/Main.java",
        "src/deep/er/Käse.java",
        "আমার নোট.md",
    ];
    hoped.sort_unstable();
    let mut packed = packed(&list);
    packed.sort_unstable();
    assert_eq!(packed, hoped);
    for folder in ["bin", "obj", "target", ".git", "web/node_modules"] {
        assert_eq!(reason(&list, folder), Some(&Reason::MadeAgain), "{folder}");
    }
}

#[test]
fn secrets_are_named() {
    let place = tempfile::tempdir().unwrap();
    let list = look(&made::project(place.path()));
    for (file, what) in [
        (".env", "passwords"),
        ("keys/server.pem", "a private key"),
        ("src/config.js", "a key for Amazon's cloud"),
    ] {
        let said = reason(&list, file).unwrap().in_words();
        assert!(said.contains(what), "{file}: {said}");
    }
}

#[test]
fn a_person_can_put_something_back() {
    let place = tempfile::tempdir().unwrap();
    let root = made::project(place.path());
    let back = BTreeSet::from([PathBuf::from("bin"), Path::new("src").join("config.js")]);
    let list = list(&root, &back, &Cancel::default()).unwrap();
    let packed = packed(&list);
    assert!(packed.contains(&"bin/Main.class".to_owned()), "{packed:?}");
    assert!(packed.contains(&"src/config.js".to_owned()), "{packed:?}");
    assert!(!packed.contains(&".env".to_owned()));
}

/// Made-up projects full of words that look a little like secrets, and none is one.
#[test]
fn ordinary_work_raises_no_alarm() {
    let place = tempfile::tempdir().unwrap();
    let texts = [
        (
            "Main.java",
            "// The key idea: AKIA is how such a key begins, and sk- too.\n".to_owned(),
        ),
        (
            "notes.md",
            "Write `ghp_xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx` and never your own.\n".to_owned(),
        ),
        (
            "mask-image.css",
            ".task-list-of-all-the-things-that-are-left-to-do-today { mask-image: none }\n"
                .to_owned(),
        ),
        ("cert.pem", "-----BEGIN CERTIFICATE-----\nMIIB\n".to_owned()),
        (
            "lock.json",
            format!("\"integrity\": \"sha512-{}\"\n", made_up_key("AbAKIA", 80)),
        ),
        ("password.py", "password = input('Password: ')\n".to_owned()),
        ("environment.yml", "name: lab\n".to_owned()),
        (
            "lock-of-the-disk-sk-and-more.txt",
            "risk-averse-and-other-words-that-have-sk-in-the-middle-of-them".to_owned(),
        ),
    ];
    for (name, text) in &texts {
        fs::write(place.path().join(name), text).unwrap();
    }
    let list = look(place.path());
    let alarms: Vec<_> = list
        .entries
        .iter()
        .filter(|entry| entry.left_out.is_some())
        .collect();
    assert!(alarms.is_empty(), "{alarms:?}");
}

/// The other side: every kind of key, in the places where people forget them.
#[test]
fn no_kind_of_key_is_missed() {
    let place = tempfile::tempdir().unwrap();
    let block = |kind: &str| format!("{} {kind}{}\nMII\n", "-----BEGIN", "PRIVATE KEY-----");
    let texts = [
        ("a.py", format!("KEY = \"{}\"", made_up_key("AKIA", 16))),
        (
            "b.js",
            format!("fetch(url + '?key={}')", made_up_key("AIza", 35)),
        ),
        ("c.yml", format!("token: {}", made_up_key("ghp_", 36))),
        (
            "d.sh",
            format!("export T={}", made_up_key("github_pat_", 60)),
        ),
        (
            "e.ipynb",
            format!("{{\"source\": \"k='{}'\"}}", made_up_key("sk-proj-", 48)),
        ),
        (
            "f.java",
            format!("String s = \"{}\";", made_up_key("sk_live_", 24)),
        ),
        ("g.txt", format!("{}\n", made_up_key("xoxb-", 40))),
        ("h.cfg", format!("gitlab={}", made_up_key("glpat-", 20))),
        ("id_rsa", block("RSA ")),
        ("id_ed25519", block("OPENSSH ")),
        ("server.key", block("")),
        ("store.p12", "anything".to_owned()),
        (".env.local", "A=1".to_owned()),
        (".netrc", "machine x".to_owned()),
    ];
    for (name, text) in &texts {
        fs::write(place.path().join(name), text).unwrap();
    }
    let key = format!("KEY={}", made_up_key("AKIA", 16));
    let wide: Vec<u8> = key.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let wide = [&[0xff, 0xfe][..], &wide].concat();
    fs::write(place.path().join("from powershell.txt"), wide).unwrap();
    let list = look(place.path());
    assert_eq!(packed(&list), Vec::<String>::new());
}

#[test]
fn a_link_is_never_followed() {
    let place = tempfile::tempdir().unwrap();
    let outside = place.path().join("private");
    fs::create_dir(&outside).unwrap();
    fs::write(outside.join("diary.txt"), "mine").unwrap();
    let root = place.path().join("lab");
    fs::create_dir(&root).unwrap();
    fs::write(root.join("a.txt"), "a").unwrap();
    // A junction. Everybody may make one, without being an administrator.
    let made = Command::new("cmd")
        .args(["/d", "/c", "mklink", "/J"])
        .args([root.join("shortcut"), outside.clone()])
        .output()
        .unwrap();
    assert!(made.status.success(), "{made:?}");
    for back in [BTreeSet::new(), BTreeSet::from([PathBuf::from("shortcut")])] {
        let list = list(&root, &back, &Cancel::default()).unwrap();
        assert_eq!(packed(&list), ["a.txt"]);
        assert_eq!(reason(&list, "shortcut"), Some(&Reason::Link));
    }
    // One that leads back into its own folder would never end.
    let made = Command::new("cmd")
        .args(["/d", "/c", "mklink", "/J"])
        .args([root.join("again"), root.clone()])
        .output()
        .unwrap();
    assert!(made.status.success(), "{made:?}");
    assert_eq!(packed(&look(&root)), ["a.txt"]);
}

#[test]
fn a_folder_that_is_gone_says_so() {
    let place = tempfile::tempdir().unwrap();
    let gone = list(
        &place.path().join("gone"),
        &BTreeSet::new(),
        &Cancel::default(),
    );
    assert!(matches!(gone, Err(Problem::NoFolder)), "{gone:?}");
    let cancel = Cancel::default();
    cancel.cancel();
    let stopped = list(place.path(), &BTreeSet::new(), &cancel);
    assert!(matches!(stopped, Err(Problem::Cancelled)), "{stopped:?}");
}
