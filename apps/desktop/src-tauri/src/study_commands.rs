//! What the page can ask of the attic: cards, practice and deadlines. The same rules as in
//! `commands.rs`.

use std::path::{Path, PathBuf};

use quintray_core::find::source::Whereabouts;
use quintray_core::study::answer::is_right;
use quintray_core::study::cards::{self, Study};
use quintray_core::study::day::now;
use quintray_core::study::deadlines::Home;
use quintray_core::study::practice::{any_seed, exercise};
use quintray_core::study::schedule::Grade;
use tauri::State;

use crate::desk::Desk;
use crate::wire::text;
use crate::wire_study::{
    Aim, Card, CardPage, CardPlace, CardWords, Cards, Checked, Deadline, Exercise, NewCards,
    NewDates, PageIs, StudyDay, Topic,
};

/// So many cards the page may ask for at once.
const MOST: u32 = 200;
const HERE: Home = Home::ThisPc;

fn with<T>(desk: &Desk, work: impl FnOnce(&Study) -> cards::Result<T>) -> Result<T, String> {
    work(desk.study()?).map_err(|error| error.to_string())
}

#[tauri::command(async)]
pub fn study_day(desk: State<Desk>) -> Result<StudyDay, String> {
    with(&desk, |study| StudyDay::of(study, now()))
}

/// `grade` is 1 for again, 2 for hard, 3 for good and 4 for easy.
#[tauri::command(async)]
pub fn answer_card(desk: State<Desk>, id: i64, grade: u8) -> Result<StudyDay, String> {
    let grade = Grade::from_number(grade).ok_or("There is no such answer.")?;
    with(&desk, |study| {
        study.answer(id, grade, now())?;
        StudyDay::of(study, now())
    })
}

/// Undoes the last answer of today.
#[tauri::command(async)]
pub fn take_back(desk: State<Desk>) -> Result<StudyDay, String> {
    with(&desk, |study| {
        study.take_back(now())?;
        StudyDay::of(study, now())
    })
}

/// Whether that is the answer of this card.
#[tauri::command(async)]
pub fn compare(desk: State<Desk>, id: i64, said: &str) -> Result<bool, String> {
    with(&desk, |study| {
        let card = study.card(id)?.ok_or(cards::Error::Gone)?;
        let how = card.words.typed.unwrap_or(cards::Typed::Text);
        Ok(is_right(how, &card.words.back, said))
    })
}

/// The cards of today that were answered, in the same order.
#[tauri::command(async)]
pub fn answered_today(desk: State<Desk>) -> Result<Vec<Card>, String> {
    let all = with(&desk, |study| study.answered_today(now()))?;
    Ok(all.into_iter().map(Card::from).collect())
}

#[tauri::command(async)]
pub fn set_aim(desk: State<Desk>, aim: Aim) -> Result<StudyDay, String> {
    with(&desk, |study| {
        study.set_aim(aim.into())?;
        StudyDay::of(study, now())
    })
}

#[tauri::command(async)]
pub fn cards(desk: State<Desk>, asked: &str, skip: u32, most: u32) -> Result<Cards, String> {
    with(&desk, |study| study.list(asked, skip, most.min(MOST))).map(Cards::from)
}

/// Makes a card, and says which one it is.
#[tauri::command(async)]
pub fn add_card(
    desk: State<Desk>,
    words: CardWords,
    place: Option<CardPlace>,
) -> Result<i64, String> {
    let source = place.and_then(|place| {
        let path = PathBuf::from(place.path);
        let spot = serde_json::from_str(&place.spot).ok()?;
        let library = desk.shelves.library().ok()?;
        // Without it the card is as good, it only has no way back.
        desk.shelves
            .holds(&path)
            .then(|| library.source(&path, &spot, &place.asked).ok())?
    });
    with(&desk, |study| {
        study.add(&words.into(), source.as_ref(), now())
    })
}

#[tauri::command(async)]
pub fn change_card(desk: State<Desk>, id: i64, words: CardWords) -> Result<(), String> {
    with(&desk, |study| study.change(id, &words.into()))
}

#[tauri::command(async)]
pub fn delete_card(desk: State<Desk>, id: i64) -> Result<(), String> {
    with(&desk, |study| study.delete(id, now()))
}

#[tauri::command(async)]
pub fn bring_back_card(desk: State<Desk>, id: i64) -> Result<(), String> {
    with(&desk, |study| study.bring_back(id))
}

/// The page that a card came from, also when the file has moved. `null` for a card without one.
#[tauri::command(async)]
pub fn card_page(desk: State<Desk>, id: i64) -> Result<Option<CardPage>, String> {
    let card = with(&desk, |study| study.card(id))?;
    let Some(source) = card.and_then(|card| card.source) else {
        return Ok(None);
    };
    let found = desk.shelves.library()?.look_for(&source);
    let (is, path) = match found.map_err(|problem| problem.to_string())? {
        Whereabouts::Here => (PageIs::Here, source.path.clone()),
        Whereabouts::Changed => (PageIs::Changed, source.path.clone()),
        Whereabouts::Gone => (PageIs::Gone, source.path.clone()),
        Whereabouts::Moved(path) => {
            // If that cannot be written down, it is looked for again the next time.
            let _ = with(&desk, |study| study.follow(id, &path));
            (PageIs::Here, path)
        }
    };
    let is_outside = is != PageIs::Gone && !desk.shelves.holds(&path);
    let is = if is_outside { PageIs::Outside } else { is };
    Ok(Some(CardPage::new(is, &path, &source)))
}

#[tauri::command(async)]
pub fn import_cards(desk: State<Desk>, path: &Path) -> Result<NewCards, String> {
    with(&desk, |study| study.import(path, now())).map(NewCards::from)
}

/// Gives back where the new file is.
#[tauri::command(async)]
pub fn export_cards(desk: State<Desk>, folder: &Path) -> Result<String, String> {
    with(&desk, |study| study.export(folder)).map(|path| text(&path))
}

#[tauri::command(async)]
pub fn make_exercise(topic: Topic) -> Exercise {
    Exercise::new(topic, any_seed())
}

/// Compares the answer. A wrong one becomes a card.
#[tauri::command(async)]
pub fn check_exercise(
    desk: State<Desk>,
    topic: Topic,
    seed: &str,
    said: &str,
) -> Result<Checked, String> {
    let seed = seed.parse().map_err(|_| "There is no such question.")?;
    let exercise = exercise(topic.into(), seed);
    if is_right(exercise.typed, &exercise.answer, said) {
        return Ok(Checked::right(exercise));
    }
    let missed = with(&desk, |study| study.missed(&exercise, now()))?;
    Ok(Checked::wrong(exercise, missed))
}

#[tauri::command(async)]
pub fn deadlines(desk: State<Desk>) -> Result<Vec<Deadline>, String> {
    let all = with(&desk, |study| study.deadlines(&HERE, now()))?;
    Ok(all.into_iter().map(Deadline::from).collect())
}

#[tauri::command(async)]
pub fn import_deadlines(desk: State<Desk>, path: &Path) -> Result<NewDates, String> {
    with(&desk, |study| study.import_deadlines(path, &HERE, now())).map(NewDates::from)
}

#[tauri::command(async)]
pub fn finish_deadline(desk: State<Desk>, id: i64, yes: bool) -> Result<(), String> {
    with(&desk, |study| study.finish(id, yes))
}

/// Does not show it any more, nor the ones that repeat with it.
#[tauri::command(async)]
pub fn leave_out_deadline(desk: State<Desk>, id: i64, yes: bool) -> Result<(), String> {
    with(&desk, |study| study.leave_out(id, yes))
}
