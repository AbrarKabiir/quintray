//! How long it takes to read a folder and to search in it. Run by hand, because it measures the PC:
//! `cargo test --release -p quintray-core --test speed -- --ignored --nocapture`
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::BTreeMap;
use std::time::Instant;

use common::library;
use quintray_core::find::index::{Index, Known, Note};
use quintray_core::find::read::{Answer, Order, read};
use quintray_core::process::Cancel;

#[test]
#[ignore = "it measures the PC and proves nothing"]
fn each_kind_of_file() {
    let folder = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    let index = Index::open(data.path()).unwrap();
    let mut kinds: BTreeMap<String, Vec<_>> = BTreeMap::new();
    let mut words = Vec::new();
    for file in library::fill(folder.path(), 1000) {
        let kind = file
            .path
            .extension()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        kinds.entry(kind).or_default().push(Order::new(&file.path));
        words.extend(file.word.map(|(word, _)| word));
    }
    println!("kind   files  bytes each  to read  to index  pieces  skipped");
    let all = Instant::now();
    for (kind, orders) in &kinds {
        let start = Instant::now();
        let mut answers = Vec::new();
        read(
            &common::engines(),
            orders,
            &Cancel::default(),
            &mut |_, a| answers.push(a),
        )
        .unwrap();
        let reading = start.elapsed() / orders.len() as u32;
        let start = Instant::now();
        let (mut pieces, mut skipped) = (0, 0);
        let mut bytes = 0;
        for (order, answer) in orders.iter().zip(&answers) {
            bytes += std::fs::metadata(&order.path).unwrap().len();
            let Answer::Read(found) = answer else {
                skipped += 1;
                continue;
            };
            pieces += found.pieces.len();
            let known = Known {
                root: 1,
                path: order.path.clone(),
                bytes: 1,
                changed: 1,
                hash: Some(found.hash),
                note: Note::default(),
            };
            index.put(&known, &found.pieces).unwrap();
        }
        let count = orders.len();
        let indexing = start.elapsed() / count as u32;
        let each = bytes / count as u64;
        println!(
            "{kind:5} {count:6} {each:11} {reading:8.1?} {indexing:9.1?} {pieces:7} {skipped:8}"
        );
    }
    println!("all together: {:.1?}", all.elapsed());
    let size = std::fs::metadata(index.path()).unwrap().len();
    println!("the index: {} MB", size / 1_000_000);

    let mut slowest = std::time::Duration::ZERO;
    let mut found = 0;
    let common = [
        "the",
        "deadlock banker",
        "মেমোরি",
        "\"of the\"",
        "pro",
        "sch mem",
        "bankre",
    ];
    for asked in words.iter().map(String::as_str).chain(common) {
        let start = Instant::now();
        found += usize::from(!index.search(asked, 50).unwrap().hits.is_empty());
        let took = start.elapsed();
        if took > slowest || common.contains(&asked) {
            println!("{took:8.1?}  {asked}");
            slowest = slowest.max(took);
        }
    }
    println!("{found} of {} words found", words.len() + common.len() - 1);
}

/// For `npm run measure -- find`, which has no way to make such files itself.
#[test]
#[ignore = "it only fills a folder"]
fn a_folder_for_the_window() {
    let folder = std::path::PathBuf::from(std::env::var_os("QUINTRAY_FILL").unwrap());
    library::fill(&folder, 1000);
}
