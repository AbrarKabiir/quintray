//! Questions that are made up on the spot, each with the steps that lead to its answer. The tests
//! work out every answer once more in another way (ADR 33).

mod float;
mod numbers;
mod subnet;
mod truth;

use super::cards::{Result, Study, Typed, Words, insert, one};
use super::day::{Now, day_of, number};
use rusqlite::OptionalExtension;
use std::hash::{BuildHasher, RandomState};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Topic {
    Numbers,
    Float,
    Subnet,
    Truth,
}

impl Topic {
    pub const ALL: [Topic; 4] = [Topic::Numbers, Topic::Float, Topic::Subnet, Topic::Truth];

    /// One word, for the command line and as a tag.
    pub fn name(self) -> &'static str {
        match self {
            Topic::Numbers => "numbers",
            Topic::Float => "floats",
            Topic::Subnet => "subnets",
            Topic::Truth => "truth-tables",
        }
    }

    pub fn from_name(name: &str) -> Option<Topic> {
        Topic::ALL.into_iter().find(|topic| topic.name() == name)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Exercise {
    pub topic: Topic,
    pub question: String,
    /// How the answer is written, such as "8 digits".
    pub form: String,
    pub answer: String,
    pub typed: Typed,
    /// The steps that a person would write.
    pub working: Vec<String>,
}

/// Another number each time. Rust gives every map a random start, which is all the chance needed here.
pub fn any_seed() -> u64 {
    RandomState::new().hash_one(())
}

/// The same number always gives the same question.
pub fn exercise(topic: Topic, seed: u64) -> Exercise {
    let mut dice = Dice(seed);
    match topic {
        Topic::Numbers => numbers::exercise(&mut dice),
        Topic::Float => float::exercise(&mut dice),
        Topic::Subnet => subnet::exercise(&mut dice),
        Topic::Truth => truth::exercise(&mut dice),
    }
}

/// What has become of a question that was answered wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Missed {
    NewCard(i64),
    /// There was a card for it already. It comes back today.
    OldCard(i64),
}

impl Study {
    /// Makes a card of a question that was answered wrong. The same question makes one card only.
    pub fn missed(&self, exercise: &Exercise, now: Now) -> Result<Missed> {
        let words = Words {
            front: exercise.question.clone(),
            back: exercise.answer.clone(),
            working: exercise.working.join("\n"),
            tags: vec!["practice".into(), exercise.topic.name().into()],
            typed: Some(exercise.typed),
        }
        .checked()?;
        self.change_db(|db| {
            let there: Option<i64> = db
                .query_row(
                    "SELECT id FROM cards WHERE exercise = ?1",
                    [&exercise.question],
                    |row| row.get(0),
                )
                .optional()?;
            if let Some(id) = there {
                // A new card has no day yet, and stays new.
                one(db.execute(
                    "UPDATE cards SET deleted = NULL, due = min(due, ?2) WHERE id = ?1",
                    [id, number(day_of(now))],
                ))?;
                return Ok(Missed::OldCard(id));
            }
            let id = insert(db, &words, None, now)?;
            one(db.execute(
                "UPDATE cards SET exercise = ?2 WHERE id = ?1",
                rusqlite::params![id, exercise.question],
            ))?;
            Ok(Missed::NewCard(id))
        })
    }
}

/// Chance that is always the same for the same number. The method is SplitMix64, which its author,
/// Sebastiano Vigna, has put into the public domain.
struct Dice(u64);

impl Dice {
    fn roll(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// One of the numbers from `first` to `last`, both included.
    fn from(&mut self, first: u32, last: u32) -> u32 {
        let count = u64::from(last.saturating_sub(first)) + 1;
        // Smaller than `count`, so it always fits.
        first + u32::try_from(self.roll() % count).unwrap_or(0)
    }
}
