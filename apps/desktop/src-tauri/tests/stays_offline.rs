//! The page may only talk to Quintray itself. These tests read the shipped configuration, so a
//! later change that opens a door to the internet fails here.

// Clippy excuses `#[test]` functions from this rule, but not the helper they share.
#![allow(clippy::expect_used)]

use serde_json::Value;

fn read(path: &str) -> Value {
    let text = std::fs::read_to_string(path).expect("the file is there");
    serde_json::from_str(&text).expect("the file is valid JSON")
}

#[test]
fn the_page_can_only_reach_quintray() {
    let conf = read("tauri.conf.json");
    let policy = conf["app"]["security"]["csp"]
        .as_object()
        .expect("there is a content security policy");
    assert_eq!(policy["default-src"], "'none'");

    let allowed = [
        "'self'",
        "'none'",
        "data:",
        "blob:",
        "ipc:",
        "http://ipc.localhost",
    ];
    for (rule, sources) in policy {
        for source in sources.as_str().expect("a rule is text").split(' ') {
            assert!(allowed.contains(&source), "{rule} allows {source}");
        }
    }
}

#[test]
fn the_page_gets_no_file_or_program_access() {
    let conf = read("tauri.conf.json");
    let named = conf["app"]["security"]["capabilities"]
        .as_array()
        .expect("capabilities are listed by name");
    assert_eq!(named.len(), 1);

    let main = read("capabilities/main.json");
    assert!(main.get("remote").is_none());
    for permission in main["permissions"].as_array().expect("a list") {
        let name = permission.as_str().expect("a plain name");
        assert!(name.starts_with("core:event:"), "{name} is not needed");
    }
}
