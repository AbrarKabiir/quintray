//! The window shows the same formats that the core converts. There is one list, and it is in Rust.
#![allow(clippy::unwrap_used)]

use std::path::Path;
use std::{env, fs};

use quintray_core::formats::Format;
use serde_json::{Value, json};

/// After a change in `formats.rs`, run this once with `QUINTRAY_UPDATE=1`.
#[test]
fn the_window_knows_every_pair_and_no_other() {
    let facts = |f: Format| {
        json!({
            "id": f, "name": f.name(), "kind": f.kind(),
            "targets": f.targets(), "usual": f.usual_target(),
        })
    };
    let ours: Value = Format::ALL.into_iter().map(facts).collect();
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../src/core/formats.json");
    if env::var_os("QUINTRAY_UPDATE").is_some() {
        fs::write(&path, serde_json::to_string_pretty(&ours).unwrap() + "\n").unwrap();
    }
    let theirs: Value = serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
    assert_eq!(theirs, ours);
}
