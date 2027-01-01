//! The commands for studying: cards, practice and deadlines.

use std::io::{self, IsTerminal, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use clap::Subcommand;
use quintray_core::session::data_folder;
use quintray_core::study::answer::is_right;
use quintray_core::study::cards::{Notice, Study, Typed, Words};
use quintray_core::study::day::{Now, now};
use quintray_core::study::deadlines::Home;
use quintray_core::study::practice::{Exercise, Missed, Topic, any_seed, exercise};
use quintray_core::study::schedule::{Grade, Next, Today};

use crate::said::{Said, end, one_line, said};
use crate::{Place, absolute};

#[derive(Debug, Subcommand)]
pub enum Cards {
    /// Answer the cards of today. Enter shows the answer, q stops
    Study,
    /// Make a card
    Add {
        question: String,
        answer: String,
        /// How to get to the answer
        #[arg(long, default_value = "")]
        working: String,
        /// Words to find it by, such as the course: os,exam
        #[arg(long, value_delimiter = ',')]
        tag: Vec<String>,
        /// Type the answer, and let Quintray compare it: text, number or digits
        #[arg(long, value_parser = typed)]
        typed: Option<Typed>,
    },
    /// List the cards with all of these words. Without words, every card
    List { words: Vec<String> },
    /// Delete a card. The number is the first thing in the list
    Delete { card: i64 },
    /// Bring a deleted card back. That works for 30 days
    BringBack { card: i64 },
    /// Read cards from a text file, such as one from Anki
    Import { file: PathBuf },
    /// Write every card to a text file that Anki can read
    Export {
        #[command(flatten)]
        place: Place,
    },
}

#[derive(Debug, Subcommand)]
pub enum Deadlines {
    /// Read the dates of a calendar file (.ics). The same file again brings them up to date
    Import { file: PathBuf },
    /// Mark one as done. The number is the first thing in the list
    Done {
        deadline: i64,
        /// It is not done after all
        #[arg(long)]
        not_yet: bool,
    },
    /// Do not show this one any more, nor the others that repeat with it
    LeaveOut {
        deadline: i64,
        /// Show it again
        #[arg(long)]
        undo: bool,
    },
}

fn typed(name: &str) -> Result<Typed, String> {
    Typed::from_name(name).ok_or_else(|| "say text, number or digits".into())
}

pub fn topic(name: &str) -> Result<Topic, String> {
    Topic::from_name(name).ok_or_else(|| {
        let [first, second, third, last] = Topic::ALL.map(Topic::name);
        format!("say {first}, {second}, {third} or {last}")
    })
}

fn open() -> Said<Study> {
    let study = Study::open(&data_folder(), now()).map_err(said)?;
    if let Some(notice) = study.notice() {
        let (broken, instead) = match notice {
            Notice::FromCopy { broken } => (broken, "A copy of an earlier day is used."),
            Notice::Empty { broken } => (broken, "There was no copy, so you begin without cards."),
        };
        eprintln!(
            "The file with your cards was damaged. {instead} The damaged one is kept: {}",
            broken.display()
        );
    }
    Ok(study)
}

fn count(number: u32, one: &str, more: &str) -> String {
    format!("{number} {}", if number == 1 { one } else { more })
}

pub fn cards(what: Option<Cards>) -> io::Result<ExitCode> {
    end(open().and_then(|study| try_cards(&study, what)))
}

fn try_cards(study: &Study, what: Option<Cards>) -> Said<ExitCode> {
    match what {
        None => overview(study)?,
        Some(Cards::Study) => answer_all(study)?,
        Some(Cards::Add {
            question,
            answer,
            working,
            tag,
            typed,
        }) => {
            let words = Words {
                front: question,
                back: answer,
                working,
                tags: tag,
                typed,
            };
            let id = study.add(&words, None, now()).map_err(said)?;
            println!("{id}");
        }
        Some(Cards::List { words }) => {
            let list = study.list(&words.join(" "), 0, u32::MAX).map_err(said)?;
            let mut out = io::stdout().lock();
            for card in list.cards {
                writeln!(
                    out,
                    "{}\t{}\t{}\t{}",
                    card.id,
                    one_line(&card.words.front),
                    one_line(&card.words.back),
                    one_line(&card.words.tags.join(", "))
                )
                .map_err(said)?;
            }
        }
        Some(Cards::Delete { card }) => {
            study.delete(card, now()).map_err(said)?;
            eprintln!("Deleted. \"quintray cards bring-back {card}\" undoes it.");
        }
        Some(Cards::BringBack { card }) => study.bring_back(card).map_err(said)?,
        Some(Cards::Import { file }) => {
            let news = study.import(&absolute(&file), now()).map_err(said)?;
            let mut about = vec![format!("{} added", count(news.added, "card", "cards"))];
            if news.already > 0 {
                let were = count(news.already, "was", "were");
                about.push(format!("{were} there already"));
            }
            if news.not_cards > 0 {
                let lines = count(news.not_cards, "line is", "lines are");
                about.push(format!("{lines} without a question or an answer"));
            }
            if news.with_media > 0 {
                let lost = count(news.with_media, "card has", "cards have");
                about.push(format!("{lost} lost a picture or a sound"));
            }
            eprintln!("{}.", about.join(", "));
        }
        Some(Cards::Export { place }) => {
            // There is no original here to put it beside.
            let file = study.export(&place.or_here()).map_err(said)?;
            println!("{}", file.display());
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn overview(study: &Study) -> Said<()> {
    let today = study.today(now()).map_err(said)?;
    if today.clock_is_behind {
        eprintln!("You answered cards at a later time than now. Is the clock of this PC right?");
    }
    let open = today.due + today.new;
    if open > 0 {
        eprintln!(
            "{} today, {} of them new. \"quintray cards study\" asks them.",
            count(open, "card", "cards"),
            today.new
        );
        return Ok(());
    }
    if study.count().map_err(said)? == 0 {
        eprintln!("No cards yet. \"quintray cards add\" makes one.");
    } else {
        eprintln!("{}", done(&today));
    }
    Ok(())
}

fn done(today: &Today) -> String {
    let mut text = format!("Done for today. {} answered.", today.answered);
    if let Some(next) = today.next {
        text += &format!(" The next ones come on {next}.");
    }
    text
}

/// What somebody typed. `None` when they want to stop, or when nobody is there any more.
fn ask() -> Said<Option<String>> {
    /// Nobody types more than that, and a file as input could be endless.
    const LONGEST: usize = 10_000;
    if io::stdin().is_terminal() {
        print!("> ");
    }
    io::stdout().flush().map_err(said)?;
    let mut line = String::new();
    let read = io::stdin().read_line(&mut line).map_err(said)?;
    let line = line.trim();
    let stops = read == 0 || line == "q" || line.len() > LONGEST;
    Ok((!stops).then(|| line.to_owned()))
}

/// Cards and exercises can hold letters that would steer the terminal.
fn show(text: &str) {
    for line in text.lines() {
        println!("{}", one_line(line));
    }
}

fn answer_all(study: &Study) -> Said<()> {
    let start = study.today(now()).map_err(said)?;
    if start.due + start.new == 0 {
        return overview(study);
    }
    while let Some(next) = study.next(now()).map_err(said)? {
        let Some(grade) = ask_card(&next)? else {
            break;
        };
        study.answer(next.card.id, grade, now()).map_err(said)?;
        println!();
    }
    let today = study.today(now()).map_err(said)?;
    match today.due + today.new {
        0 => eprintln!("{}", done(&today)),
        left => eprintln!("{} left for today.", count(left, "card is", "cards are")),
    }
    Ok(())
}

fn ask_card(next: &Next) -> Said<Option<Grade>> {
    let words = &next.card.words;
    show(&words.front);
    let Some(typed) = ask()? else {
        return Ok(None);
    };
    // Enter alone takes what the typed answer says.
    let mut suggested = None;
    if let Some(how) = words.typed {
        if is_right(how, &words.back, &typed) {
            println!("Right.");
            suggested = Some(Grade::Good);
        } else {
            if !typed.is_empty() {
                println!("Not {}.", one_line(&typed));
            }
            suggested = Some(Grade::Again);
        }
    }
    show(&words.back);
    show(&words.working);
    let names = ["again", "hard", "good", "easy"];
    let choices = names.iter().zip(next.days).zip(1..);
    let choices: Vec<String> = choices
        .map(|((name, days), number)| format!("{number} {name} ({})", when(days)))
        .collect();
    println!("{}", choices.join("   "));
    loop {
        let Some(said) = ask()? else {
            return Ok(None);
        };
        let chosen = match said.as_str() {
            "" => suggested,
            number => number.parse().ok().and_then(Grade::from_number),
        };
        if chosen.is_some() {
            return Ok(chosen);
        }
        println!("Type a number from 1 to 4, or q to stop.");
    }
}

fn when(days: i64) -> String {
    match days {
        0 => "today".into(),
        1 => "tomorrow".into(),
        days => format!("in {days} days"),
    }
}

/// Asks `most` questions about one topic, or about all of them.
pub fn practise(topic: Option<Topic>, most: u32, seed: Option<u64>) -> io::Result<ExitCode> {
    end(open().and_then(|study| try_to_practise(&study, topic, most, seed)))
}

fn try_to_practise(
    study: &Study,
    topic: Option<Topic>,
    most: u32,
    seed: Option<u64>,
) -> Said<ExitCode> {
    let seed = seed.unwrap_or_else(any_seed);
    let topics = topic.map_or(Topic::ALL.to_vec(), |topic| vec![topic]);
    let (mut asked, mut right, mut kept) = (0, 0, 0);
    for (number, topic) in (0..most).zip(topics.into_iter().cycle()) {
        let exercise = exercise(topic, seed.wrapping_add(number.into()));
        show(&exercise.question);
        show(&exercise.form);
        let Some(typed) = ask()? else {
            break;
        };
        asked += 1;
        if is_right(exercise.typed, &exercise.answer, &typed) {
            right += 1;
            println!("Right.");
        } else {
            explain(&exercise);
            let missed = study.missed(&exercise, now()).map_err(said)?;
            kept += u32::from(matches!(missed, Missed::NewCard(_)));
        }
        println!();
    }
    let mut end = format!("{right} of {asked} right.");
    if kept > 0 {
        end += &format!(" {} now.", count(kept, "is a card", "are cards"));
    }
    eprintln!("{end}");
    Ok(ExitCode::SUCCESS)
}

fn explain(exercise: &Exercise) {
    println!("It is {}.", one_line(&exercise.answer));
    for step in &exercise.working {
        show(step);
    }
}

pub fn deadlines(what: Option<Deadlines>) -> io::Result<ExitCode> {
    end(open().and_then(|study| try_deadlines(&study, what, now())))
}

fn try_deadlines(study: &Study, what: Option<Deadlines>, now: Now) -> Said<ExitCode> {
    let home = Home::ThisPc;
    match what {
        None => {
            let all = study.deadlines(&home, now).map_err(said)?;
            if all.is_empty() {
                eprintln!("No deadlines. \"quintray deadlines import\" reads a calendar file.");
            }
            let mut out = io::stdout().lock();
            for deadline in all {
                let time = deadline.time.map(|time| time.format(" %H:%M").to_string());
                let state = match (deadline.is_done, deadline.is_over) {
                    (true, _) => "done",
                    (false, true) => "over",
                    (false, false) => "",
                };
                writeln!(
                    out,
                    "{}\t{}{}\t{}\t{}\t{state}",
                    deadline.id,
                    deadline.day,
                    time.unwrap_or_default(),
                    one_line(&deadline.title),
                    one_line(&deadline.subject),
                )
                .map_err(said)?;
            }
        }
        Some(Deadlines::Import { file }) => {
            let news = study
                .import_deadlines(&absolute(&file), &home, now)
                .map_err(said)?;
            let mut about = vec![format!("{} added", news.added)];
            let others = [
                (news.changed, "changed"),
                (news.already, "there already"),
                (news.cancelled, "cancelled"),
                (news.over, "over for more than a week"),
                (news.unclear, "without a date that makes sense"),
                (
                    news.unknown_zone,
                    "in a time zone that Quintray does not know",
                ),
            ];
            let others = others.into_iter().filter(|(number, _)| *number > 0);
            about.extend(others.map(|(number, what)| format!("{number} {what}")));
            eprintln!("{}.", about.join(", "));
        }
        Some(Deadlines::Done { deadline, not_yet }) => {
            study.finish(deadline, !not_yet).map_err(said)?;
        }
        Some(Deadlines::LeaveOut { deadline, undo }) => {
            study.leave_out(deadline, !undo).map_err(said)?;
        }
    }
    Ok(ExitCode::SUCCESS)
}
