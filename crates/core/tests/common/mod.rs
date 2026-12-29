//! Shared by the tests that use real files and real engines.
#![allow(dead_code, clippy::expect_used)]

use std::path::{Path, PathBuf};

pub fn fixture(name: &str) -> PathBuf {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name);
    assert!(
        path.is_file(),
        "{name} is missing. Run scripts/make-fixtures.mjs"
    );
    path
}
