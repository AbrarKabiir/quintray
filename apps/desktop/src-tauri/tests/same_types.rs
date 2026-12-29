//! The page and the program agree on every message. The types are written in Rust only.
#![allow(clippy::unwrap_used)]

use std::path::Path;
use std::{env, fs};

use quintray_core::formats::{Format, Kind};
use quintray_desktop::wire;
use serde::Serialize;

/// After a change in `wire.rs`, run this once with `QUINTRAY_UPDATE=1`.
#[test]
fn the_page_knows_the_types_of_the_program() {
    let union =
        |name: &str, words: Vec<String>| format!("export type {name} = {};\n", words.join(" | "));
    fn word(value: impl Serialize) -> String {
        serde_json::to_string(&value).unwrap()
    }
    let mut ours =
        "// Written by src-tauri/tests/same_types.rs. Do not edit it here.\n\n".to_owned();
    let kinds = [Kind::Picture, Kind::Video, Kind::Sound];
    ours += &union("Kind", kinds.map(word).to_vec());
    ours += "\n";
    ours += &union("Format", Format::ALL.map(word).to_vec());
    for declaration in wire::declarations() {
        ours += "\n";
        ours += &declaration;
    }

    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../src/core/types/rust.ts");
    if env::var_os("QUINTRAY_UPDATE").is_some() {
        fs::write(&path, &ours).unwrap();
    }
    let theirs = fs::read_to_string(path).unwrap();
    assert_eq!(theirs.replace("\r\n", "\n"), ours);
}
