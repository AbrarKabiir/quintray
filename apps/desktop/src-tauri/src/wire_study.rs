//! The same as `wire.rs`, for the attic.

use std::path::Path;

use quintray_core::find::source::Source;
use quintray_core::study::cards;
use quintray_core::study::cards::Notice;
use quintray_core::study::deadlines;
use quintray_core::study::practice;
use quintray_core::study::practice::Missed;
use quintray_core::study::schedule;
use quintray_core::study::{anki, cards::Study, day::Now};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::wire::text;
use crate::wire_find::{Spot, last_part};

/// How it stands with the cards of today. Days are written as "2027-01-31".
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct StudyDay {
    /// It begins at four in the morning.
    today: String,
    /// So many cards are left for today, and so many of them are new.
    open: u32,
    new: u32,
    /// New ones that wait for another day.
    later: u32,
    answered: u32,
    /// How many cards there are.
    all: u32,
    /// The next day with cards after this one.
    next: Option<String>,
    /// Somebody has answered a card later than now, so the clock of the PC is wrong, or it was.
    clock_is_behind: bool,
    /// The file with the cards was damaged. This says what is used instead.
    notice: Option<String>,
    asks: Option<Asked>,
    aim: Aim,
}

/// The card that is asked now.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Asked {
    card: Card,
    is_new: bool,
    /// After how many days it comes back: again, hard, good, easy. 0 is today.
    days: [i64; 4],
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Aim {
    /// Of 100 cards that come back, so many should still be known.
    known: u8,
    new_a_day: u32,
}

impl From<Aim> for schedule::Aim {
    fn from(aim: Aim) -> Self {
        schedule::Aim {
            known: aim.known,
            new_a_day: aim.new_a_day,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct Card {
    id: i64,
    words: CardWords,
    /// The page that it was made from.
    from: Option<CardFrom>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct CardWords {
    front: String,
    back: String,
    /// How to get to the answer. Often empty.
    working: String,
    tags: Vec<String>,
    /// `null` when the card is only turned over.
    typed: Option<Typed>,
}

/// How an answer is compared that somebody types.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum Typed {
    Text,
    Number,
    Digits,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct CardFrom {
    name: String,
    /// "page 18"
    place: String,
}

/// The place that was found, for a new card.
#[derive(Debug, Clone, PartialEq, Deserialize, TS)]
pub struct CardPlace {
    pub path: String,
    pub spot: String,
    pub asked: String,
}

/// Some of the cards.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct Cards {
    cards: Vec<Card>,
    /// How many fit the question, and how many there are.
    count: u32,
    all: u32,
}

/// What came of a text file with cards.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct NewCards {
    added: u32,
    already: u32,
    not_cards: u32,
    /// They had a picture or a sound, which is left out.
    with_media: u32,
}

/// The page that a card came from, as it is now.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct CardPage {
    pub is: PageIs,
    path: String,
    name: String,
    spot: Spot,
    asked: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum PageIs {
    Here,
    /// Its words are not the same any more.
    Changed,
    Gone,
    /// It is there, but its folder is not searched any more, so it cannot be shown.
    Outside,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum Topic {
    Numbers,
    Floats,
    Subnets,
    TruthTables,
}

/// A question that was made up on the spot.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct Exercise {
    topic: Topic,
    /// The page gives it back with the answer. It has too many digits for a number there.
    seed: String,
    question: String,
    /// How the answer is written, such as "8 digits".
    form: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct Checked {
    right: bool,
    answer: String,
    /// The steps that a person would write.
    working: Vec<String>,
    /// What was wrong is a card now. False when there was one already.
    kept: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct Deadline {
    id: i64,
    title: String,
    note: String,
    place: String,
    /// Mostly the name of the course.
    subject: String,
    day: String,
    /// "23:59", on the clock of this PC. `null` for the whole day.
    time: Option<String>,
    repeats: bool,
    done: bool,
    over: bool,
}

/// What came of a calendar file.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct NewDates {
    added: u32,
    changed: u32,
    already: u32,
    cancelled: u32,
    over: u32,
    unclear: u32,
    unknown_zone: u32,
}

impl StudyDay {
    pub fn of(study: &Study, now: Now) -> cards::Result<StudyDay> {
        let today = study.today(now)?;
        let aim = study.aim()?;
        Ok(StudyDay {
            today: today.day.to_string(),
            open: today.due + today.new,
            new: today.new,
            later: today.new_later,
            answered: today.answered,
            all: study.count()?,
            next: today.next.map(|day| day.to_string()),
            clock_is_behind: today.clock_is_behind,
            notice: study.notice().map(in_words),
            asks: study.next(now)?.map(|next| Asked {
                card: next.card.into(),
                is_new: next.is_new,
                days: next.days,
            }),
            aim: Aim {
                known: aim.known,
                new_a_day: aim.new_a_day,
            },
        })
    }
}

fn in_words(notice: &Notice) -> String {
    let (instead, broken) = match notice {
        Notice::FromCopy { broken } => ("These are the ones of an earlier day.", broken),
        Notice::Empty { broken } => ("There was no copy of it.", broken),
    };
    format!(
        "The file with your cards was damaged. {instead} The damaged one is kept: {}",
        text(broken)
    )
}

impl From<cards::Card> for Card {
    fn from(card: cards::Card) -> Self {
        let words = card.words;
        Card {
            id: card.id,
            from: card.source.map(|source| CardFrom {
                name: last_part(&source.path),
                place: source.place.in_words(),
            }),
            words: CardWords {
                front: words.front,
                back: words.back,
                working: words.working,
                tags: words.tags,
                typed: words.typed.map(|typed| match typed {
                    cards::Typed::Text => Typed::Text,
                    cards::Typed::Number => Typed::Number,
                    cards::Typed::Digits => Typed::Digits,
                }),
            },
        }
    }
}

impl From<CardWords> for cards::Words {
    fn from(words: CardWords) -> Self {
        cards::Words {
            front: words.front,
            back: words.back,
            working: words.working,
            tags: words.tags,
            typed: words.typed.map(|typed| match typed {
                Typed::Text => cards::Typed::Text,
                Typed::Number => cards::Typed::Number,
                Typed::Digits => cards::Typed::Digits,
            }),
        }
    }
}

impl From<cards::List> for Cards {
    fn from(list: cards::List) -> Self {
        Cards {
            cards: list.cards.into_iter().map(Card::from).collect(),
            count: list.count,
            all: list.all,
        }
    }
}

impl From<anki::Imported> for NewCards {
    fn from(news: anki::Imported) -> Self {
        NewCards {
            added: news.added,
            already: news.already,
            not_cards: news.not_cards,
            with_media: news.with_media,
        }
    }
}

impl CardPage {
    /// `path` is where the file is now.
    pub fn new(is: PageIs, path: &Path, source: &Source) -> Self {
        CardPage {
            is,
            path: text(path),
            name: last_part(path),
            spot: (&source.place).into(),
            asked: source.asked.clone(),
        }
    }
}

impl From<Topic> for practice::Topic {
    fn from(topic: Topic) -> Self {
        match topic {
            Topic::Numbers => practice::Topic::Numbers,
            Topic::Floats => practice::Topic::Float,
            Topic::Subnets => practice::Topic::Subnet,
            Topic::TruthTables => practice::Topic::Truth,
        }
    }
}

impl Exercise {
    pub fn new(topic: Topic, seed: u64) -> Self {
        let exercise = practice::exercise(topic.into(), seed);
        Exercise {
            topic,
            seed: seed.to_string(),
            question: exercise.question,
            form: exercise.form,
        }
    }
}

impl Checked {
    pub fn right(exercise: practice::Exercise) -> Self {
        Checked {
            right: true,
            answer: exercise.answer,
            working: exercise.working,
            kept: None,
        }
    }

    pub fn wrong(exercise: practice::Exercise, missed: Missed) -> Self {
        Checked {
            right: false,
            kept: Some(matches!(missed, Missed::NewCard(_))),
            ..Checked::right(exercise)
        }
    }
}

impl From<deadlines::Deadline> for Deadline {
    fn from(deadline: deadlines::Deadline) -> Self {
        Deadline {
            id: deadline.id,
            title: deadline.title,
            note: deadline.note,
            place: deadline.place,
            subject: deadline.subject,
            day: deadline.day.to_string(),
            time: deadline.time.map(|time| time.format("%H:%M").to_string()),
            repeats: deadline.repeats,
            done: deadline.is_done,
            over: deadline.is_over,
        }
    }
}

impl From<deadlines::NewDates> for NewDates {
    fn from(news: deadlines::NewDates) -> Self {
        NewDates {
            added: news.added,
            changed: news.changed,
            already: news.already,
            cancelled: news.cancelled,
            over: news.over,
            unclear: news.unclear,
            unknown_zone: news.unknown_zone,
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use quintray_core::study::day::now;

    fn words(front: &str) -> CardWords {
        CardWords {
            front: front.into(),
            back: "b".into(),
            working: String::new(),
            tags: vec!["os".into()],
            typed: Some(Typed::Digits),
        }
    }

    #[test]
    fn a_card_goes_through_the_program_and_comes_back_the_same() {
        let data = tempfile::tempdir().unwrap();
        let study = Study::open(data.path(), now()).unwrap();
        let empty = StudyDay::of(&study, now()).unwrap();
        assert_eq!((empty.all, empty.asks), (0, None));
        study.add(&words("a").into(), None, now()).unwrap();
        let day = StudyDay::of(&study, now()).unwrap();
        assert_eq!((day.open, day.new, day.all), (1, 1, 1));
        assert_eq!(day.asks.unwrap().card.words, words("a"));
        assert_eq!(day.today.len(), "2027-01-31".len());
    }

    /// The page and the core have their own names for these.
    #[test]
    fn every_topic_makes_its_own_question() {
        for topic in [
            Topic::Numbers,
            Topic::Floats,
            Topic::Subnets,
            Topic::TruthTables,
        ] {
            let name = serde_json::to_string(&topic).unwrap();
            assert_eq!(name.trim_matches('"'), practice::Topic::from(topic).name());
            assert!(!Exercise::new(topic, u64::MAX).question.is_empty());
        }
        assert_eq!(Exercise::new(Topic::Subnets, 7).seed, "7");
    }
}
