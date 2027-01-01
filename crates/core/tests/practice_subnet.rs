//! Subnets. The other solver knows no blocks and no powers of two. It goes through the addresses
//! one after the other and counts.
#![allow(clippy::unwrap_used, clippy::panic, reason = "test code")]

mod common;

use std::net::Ipv4Addr;

use common::steps::check_steps;
use proptest::prelude::*;
use quintray_core::study::answer::is_right;
use quintray_core::study::practice::{Exercise, Topic, exercise};

fn between<'a>(text: &'a str, before: &str, after: &str) -> Option<&'a str> {
    text.strip_prefix(before)?.strip_suffix(after)
}

/// "10.0.0.7/26" as an address and a prefix.
fn read(text: &str) -> (Ipv4Addr, u32) {
    let (address, prefix) = text.split_once('/').unwrap();
    (address.parse().unwrap(), prefix.parse().unwrap())
}

/// Two addresses are in one subnet when their first bits are the same.
fn is_same(a: Ipv4Addr, b: Ipv4Addr, prefix: u32) -> bool {
    let differs = a.to_bits() ^ b.to_bits();
    (0..prefix).all(|bit| differs & (1 << (31 - bit)) == 0)
}

/// Every address of the subnet, found by walking away from one of them in both directions.
fn all_of(address: Ipv4Addr, prefix: u32) -> Vec<Ipv4Addr> {
    let step = |by: i64| {
        let mut n = i64::from(address.to_bits());
        std::iter::from_fn(move || {
            n += by;
            let next = Ipv4Addr::from_bits(u32::try_from(n).ok()?);
            is_same(address, next, prefix).then_some(next)
        })
    };
    let mut all: Vec<_> = step(-1).collect();
    all.reverse();
    all.push(address);
    all.extend(step(1));
    all
}

/// Any address will do to count how large a subnet is.
fn size(prefix: u32) -> usize {
    all_of(Ipv4Addr::new(10, 0, 0, 0), prefix).len()
}

fn answer(question: &str) -> String {
    if let Some(host) = between(
        question,
        "A host has the address ",
        ". Which subnet is it in?",
    ) {
        let (host, prefix) = read(host);
        format!("{}/{prefix}", all_of(host, prefix)[0])
    } else if let Some(host) = between(
        question,
        "What is the broadcast address of the subnet with ",
        "?",
    ) {
        let (host, prefix) = read(host);
        all_of(host, prefix).last().unwrap().to_string()
    } else if let Some(host) = between(
        question,
        "What is the first address for a host in the subnet with ",
        "?",
    ) {
        let (host, prefix) = read(host);
        all_of(host, prefix)[1].to_string()
    } else if let Some(host) = between(
        question,
        "What is the last address for a host in the subnet with ",
        "?",
    ) {
        let (host, prefix) = read(host);
        all_of(host, prefix)
            .iter()
            .rev()
            .nth(1)
            .unwrap()
            .to_string()
    } else if let Some(prefix) = between(question, "How many hosts can a /", " subnet have?") {
        (size(prefix.parse().unwrap()) - 2).to_string()
    } else if let Some(prefix) = between(question, "Write the subnet mask of /", " with points.") {
        // Those bits that never change inside a subnet.
        let all = all_of(Ipv4Addr::new(10, 0, 0, 0), prefix.parse().unwrap());
        let changes = all.iter().fold(0, |bits, address| {
            bits | (address.to_bits() ^ all[0].to_bits())
        });
        Ipv4Addr::from_bits(!changes).to_string()
    } else if let Some(rest) = between(question, "You cut ", " one?") {
        let (net, rest) = rest.split_once(" into ").unwrap();
        let (count, name) = rest
            .split_once(" subnets of the same size. What is the ")
            .unwrap();
        let count: usize = count.parse().unwrap();
        let which = [
            "first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth",
        ]
        .iter()
        .position(|n| *n == name)
        .unwrap();
        let (net, prefix) = read(net);
        let all = all_of(net, prefix);
        assert_eq!(all[0], net, "the question names a subnet that is none");
        let part = all.chunks(all.len() / count).nth(which).unwrap();
        let new = (prefix..=32).find(|new| size(*new) == part.len());
        format!("{}/{}", part[0], new.unwrap())
    } else if let Some(rest) = between(question, "Are ", " subnet?") {
        let (hosts, prefix) = rest.split_once(" in the same /").unwrap();
        let (a, b) = hosts.split_once(" and ").unwrap();
        let (a, b): (Ipv4Addr, Ipv4Addr) = (a.parse().unwrap(), b.parse().unwrap());
        assert_ne!(a, b);
        let is_same = all_of(a, prefix.parse().unwrap()).contains(&b);
        if is_same { "yes" } else { "no" }.into()
    } else if let Some(hosts) = between(
        question,
        "Which prefix has the smallest subnet with room for ",
        " hosts?",
    ) {
        let hosts: usize = hosts.parse().unwrap();
        let fits = |prefix: &u32| size(*prefix) - 2 >= hosts;
        (16..=30).rev().find(fits).unwrap().to_string()
    } else {
        panic!("a new kind of question: {question}")
    }
}

fn is_correct(exercise: &Exercise) {
    let again = answer(&exercise.question);
    assert_eq!(exercise.answer, again, "{exercise:?}");
    assert!(is_right(exercise.typed, &exercise.answer, &again));
    // Nobody is asked about an address that belongs to somebody.
    for word in exercise.question.split([' ', '/', '?']) {
        if let Ok(address) = word.trim_end_matches('.').parse::<Ipv4Addr>() {
            assert!(address.is_private(), "{exercise:?}");
        }
    }
    check_steps(exercise);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1_500))]
    #[test]
    fn counting_gives_the_same_answer(seed: u64) {
        is_correct(&exercise(Topic::Subnet, seed));
    }
}

#[test]
fn every_kind_comes_and_the_steps_are_those_of_a_person() {
    let all: Vec<_> = (0..4000)
        .map(|seed| exercise(Topic::Subnet, seed))
        .collect();
    for part in [
        "Which subnet",
        "broadcast",
        "first address",
        "last address",
        "How many",
        "mask",
        "You cut",
        "Are ",
        "smallest",
    ] {
        assert!(all.iter().any(|e| e.question.contains(part)), "{part}");
    }
    for answer in ["yes", "no"] {
        let count = all.iter().filter(|e| e.answer == answer).count();
        assert!(count > 50, "{answer} only {count} times");
    }
    let one = (0..).map(|seed| exercise(Topic::Subnet, seed)).find(|e| {
        e.question.starts_with("A host has the address 192.168.") && e.question.contains(".77/26.")
    });
    let one = one.unwrap();
    assert!(one.answer.ends_with(".64/26"), "{one:?}");
    assert_eq!(
        one.working[..2],
        [
            "/26 takes 2 bits of the last number, so the blocks there have a size of 64.",
            "77 falls into the block from 64 to 127."
        ]
    );
}
