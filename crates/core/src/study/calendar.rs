//! Reads calendar files (RFC 5545): which dates there are, and which hour each of them means here.

use std::collections::{HashMap, HashSet};
use std::time::Instant;

use chrono::{DateTime, Duration, Local, LocalResult, NaiveDate, NaiveDateTime, TimeZone, Utc};
use icalendar::parser::{Component, Property, read_components, unfold};
use rrule::{RRule, Unvalidated};

use super::cards::clean;
use crate::sys;

/// From one date that repeats.
const MOST: usize = 500;
/// From one file. Nobody has so many, but a file with bad intentions can say "every second".
const MOST_DATES: usize = 20_000;
/// Dates that a rule leaves out.
const MOST_EXCEPT: usize = 5000;
/// An honest zone has a few hundred letters, and a long history of one some thousands.
const LARGEST_ZONE: usize = 100_000;
/// How often a zone may change its rules.
const MOST_CHANGES: usize = 20;
/// "Every 30 February" can be searched for a long time. No honest rule needs a hundredth of this.
const FOR_ONE_RULE: std::time::Duration = std::time::Duration::from_millis(300);
const FOR_ALL_RULES: std::time::Duration = std::time::Duration::from_secs(3);
/// A title or a place is one line, and a note can be longer.
const LINE: usize = 300;
const NOTE: usize = 4000;

/// The clock on the wall of whoever uses Quintray.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Home {
    ThisPc,
    Named(chrono_tz::Tz),
}

impl Home {
    /// Such as "Europe/Berlin".
    pub fn named(name: &str) -> Option<Home> {
        name.parse().ok().map(Home::Named)
    }

    /// What the clock on the wall shows at this moment.
    pub(super) fn on_the_wall(&self, at: DateTime<Utc>) -> NaiveDateTime {
        match self {
            Home::ThisPc => at.with_timezone(&Local).naive_local(),
            Home::Named(zone) => at.with_timezone(zone).naive_local(),
        }
    }

    fn moment(&self, wall: NaiveDateTime) -> Option<DateTime<Utc>> {
        match self {
            Home::ThisPc => moment(&Local, wall),
            Home::Named(zone) => moment(zone, wall),
        }
    }
}

/// The night when the clocks change has an hour that does not exist, or one that comes twice.
fn moment<Z: TimeZone>(zone: &Z, wall: NaiveDateTime) -> Option<DateTime<Utc>> {
    let found = match zone.from_local_datetime(&wall) {
        LocalResult::None => {
            let later = wall.checked_add_signed(Duration::hours(1))?;
            zone.from_local_datetime(&later).earliest()
        }
        found => found.earliest(),
    };
    found.map(|at| at.to_utc())
}

/// A date without an hour, or a moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(super) enum When {
    Day(NaiveDate),
    At(DateTime<Utc>),
}

/// One thing with all of its dates.
#[derive(Debug, Clone)]
pub(super) struct Entry {
    pub uid: String,
    pub text: Text,
    pub dates: Vec<Dated>,
    pub repeats: bool,
    /// The file knows only some of its dates, and nothing about the others.
    pub only_some: bool,
    /// Dates that are off. For a thing that is off altogether, `dates` is empty as well.
    pub cancelled: Vec<When>,
    pub is_off: bool,
    pub is_done: bool,
}

/// A date that may have words of its own.
#[derive(Debug, Clone)]
pub(super) struct Dated {
    pub when: When,
    pub text: Option<Text>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Text {
    pub title: String,
    pub note: String,
    pub place: String,
    pub subject: String,
}

#[derive(Debug, Default)]
pub(super) struct Calendar {
    pub entries: Vec<Entry>,
    /// Entries that could not be understood, or only in part.
    pub unclear: u32,
    /// Entries with a time zone that nobody knows.
    pub unknown_zone: u32,
}

/// What is read of the file: the dates between these two moments.
#[derive(Debug, Clone, Copy)]
pub(super) struct Window {
    pub from: DateTime<Utc>,
    pub to: DateTime<Utc>,
}

/// `None` when there is no date in the text at all.
pub(super) fn read(text: &str, home: Home, window: Window) -> Option<Calendar> {
    let text = unfold(text.trim_start_matches('\u{feff}'));
    let (blocks, broken, all_off) = blocks(&text);
    if blocks.is_empty() && broken == 0 {
        return None;
    }
    let mut calendar = Calendar {
        unclear: broken,
        ..Calendar::default()
    };
    let mut zones = Zones {
        home,
        names: HashMap::new(),
        own: HashMap::new(),
        met_unknown: false,
        patience: FOR_ALL_RULES,
        room: MOST_DATES,
    };
    let blocks: Vec<_> = blocks
        .iter()
        .map(|block| read_components(block).ok()?.into_iter().next())
        .collect();
    for block in blocks.iter().flatten().filter(|b| b.name == "VTIMEZONE") {
        zones.learn(block);
    }
    let mut order = Vec::new();
    let mut groups: HashMap<String, Vec<Raw>> = HashMap::new();
    for block in blocks {
        match block {
            Some(block) if block.name == "VTIMEZONE" => {}
            Some(block) => {
                zones.met_unknown = false;
                let Some(mut raw) = Raw::read(&block, &mut zones) else {
                    calendar.unclear += 1;
                    continue;
                };
                raw.is_off |= all_off;
                calendar.unknown_zone += u32::from(zones.met_unknown);
                let group = groups.entry(raw.uid.clone()).or_default();
                if group.is_empty() {
                    order.push(raw.uid.clone());
                }
                group.push(raw);
            }
            None => calendar.unclear += 1,
        }
    }
    for uid in order {
        let group = groups.remove(&uid).unwrap_or_default();
        let (entry, is_clear) = together(uid, group, &mut zones, window);
        calendar.unclear += u32::from(!is_clear);
        calendar.entries.extend(entry);
    }
    Some(calendar)
}

/// Cuts the file into its entries, so that a damaged one does not spoil the others. Says too how
/// many had no end, and whether the whole file cancels what is in it.
fn blocks(text: &str) -> (Vec<String>, u32, bool) {
    let mut blocks = Vec::new();
    let mut broken = 0;
    let mut all_off = false;
    // Its name, its lines, and the parts inside it that are open.
    let mut open: Option<(String, String, Vec<String>)> = None;
    for line in text.lines() {
        let line = line.trim_end_matches('\r');
        let Some((name, rest)) = split_name(line) else {
            continue;
        };
        match name.as_str() {
            "BEGIN" => {
                let part = rest.trim_start_matches(':').trim().to_ascii_uppercase();
                let is_entry = matches!(part.as_str(), "VEVENT" | "VTODO" | "VTIMEZONE");
                match &mut open {
                    Some(_) if is_entry => {
                        broken += 1;
                        open = Some((part.clone(), format!("BEGIN:{part}\n"), Vec::new()));
                    }
                    Some((name, lines, inside)) => {
                        // An alarm has a description too, which is not the one of the entry.
                        if name == "VTIMEZONE" && inside.is_empty() {
                            *lines += &format!("BEGIN:{part}\n");
                        }
                        // Nobody needs more, and thousands would only be there to do harm.
                        if inside.len() < 100 {
                            inside.push(part);
                        }
                    }
                    None if is_entry => {
                        open = Some((part.clone(), format!("BEGIN:{part}\n"), Vec::new()));
                    }
                    None => {}
                }
            }
            "END" => {
                let part = rest.trim_start_matches(':').trim().to_ascii_uppercase();
                if let Some((name, mut lines, mut inside)) = open.take() {
                    if let Some(at) = inside.iter().rposition(|open| *open == part) {
                        inside.truncate(at);
                        if name == "VTIMEZONE" && inside.is_empty() {
                            lines += &format!("END:{part}\n");
                        }
                        open = Some((name, lines, inside));
                    } else if part == "VTIMEZONE" && lines.len() > LARGEST_ZONE {
                        broken += 1;
                    } else if name == part && inside.is_empty() {
                        blocks.push(format!("{lines}END:{part}\n"));
                    } else if name == part || part == "VCALENDAR" {
                        broken += 1;
                    } else {
                        open = Some((name, lines, inside));
                    }
                }
            }
            _ => match &mut open {
                Some((kind, lines, inside)) => {
                    if inside.is_empty() || (kind == "VTIMEZONE" && inside.len() == 1) {
                        *lines += &format!("{name}{rest}\n");
                    }
                }
                None => all_off |= name == "METHOD" && rest.trim().eq_ignore_ascii_case(":cancel"),
            },
        }
    }
    (blocks, broken + u32::from(open.is_some()), all_off)
}

/// "DTSTART;TZID=X:1" becomes "DTSTART" and ";TZID=X:1". `None` for a line that is no property.
fn split_name(line: &str) -> Option<(String, &str)> {
    let end = line.find([':', ';'])?;
    let (name, rest) = line.split_at(end);
    let is_name = !name.is_empty()
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-');
    is_name.then(|| (name.to_ascii_uppercase(), rest))
}

/// A date as it stands in the file.
#[derive(Debug, Clone, PartialEq)]
enum Time {
    Day(NaiveDate),
    World(NaiveDateTime),
    /// The clock on a wall, in this zone or at home.
    Wall(NaiveDateTime, Option<String>),
}

impl Time {
    fn read(text: &str, zone: Option<&str>) -> Option<Time> {
        let text = text.trim();
        if let Ok(day) = NaiveDate::parse_from_str(text, "%Y%m%d") {
            // chrono also takes years with fewer or more digits.
            return (text.len() == 8).then_some(Time::Day(day));
        }
        let (time, is_world) = match text.strip_suffix(['Z', 'z']) {
            Some(time) => (time, true),
            None => (text, false),
        };
        let time = ["%Y%m%dT%H%M%S", "%Y%m%dT%H%M"]
            .iter()
            .find_map(|form| NaiveDateTime::parse_from_str(time, form).ok())?;
        Some(if is_world {
            Time::World(time)
        } else {
            Time::Wall(time, zone.map(str::to_owned))
        })
    }

    /// One property can hold several dates.
    fn all(property: &Property) -> Vec<Time> {
        let zone = zone_of(property);
        let dates = property.val.as_str().split(',');
        dates
            .filter_map(|text| {
                // "from/to" is a stretch of time, and its beginning is what counts.
                let from = text.split('/').next().unwrap_or(text);
                Time::read(from, zone.as_deref())
            })
            .collect()
    }

    fn wall(&self) -> NaiveDateTime {
        match self {
            Time::Day(day) => day.and_time(chrono::NaiveTime::MIN),
            Time::World(time) | Time::Wall(time, _) => *time,
        }
    }

    /// Another time of the same kind and in the same zone.
    fn like(&self, wall: NaiveDateTime) -> Time {
        match self {
            Time::Day(_) => Time::Day(wall.date()),
            Time::World(_) => Time::World(wall),
            Time::Wall(_, zone) => Time::Wall(wall, zone.clone()),
        }
    }
}

fn zone_of(property: &Property) -> Option<String> {
    let of = property
        .params
        .iter()
        .find(|param| param.key.as_str().eq_ignore_ascii_case("TZID"))?;
    Some(
        of.val
            .as_ref()?
            .as_str()
            .trim_matches('"')
            .trim()
            .to_owned(),
    )
}

/// From when on a zone has which difference to the world's time, in seconds.
#[derive(Debug)]
struct Own {
    before: i32,
    changes: Vec<(NaiveDateTime, i32)>,
}

struct Zones {
    home: Home,
    /// What a name means. Windows has to be asked for some, and that takes time.
    names: HashMap<String, Option<chrono_tz::Tz>>,
    /// Zones that the file explains itself.
    own: HashMap<String, Own>,
    met_unknown: bool,
    /// So long may the rules of this file still take, and so many dates may still come.
    patience: std::time::Duration,
    room: usize,
}

impl Zones {
    /// Reads a VTIMEZONE: two rules, one for the winter and one for the summer.
    fn learn(&mut self, block: &Component) {
        let Some(name) = block.find_prop("TZID") else {
            return;
        };
        let mut own = Own {
            before: 0,
            changes: Vec::new(),
        };
        for part in block.components.iter().take(MOST_CHANGES) {
            let get = |name: &str| part.find_prop(name).map(|property| property.val.as_str());
            let (Some(to), Some(start)) = (
                get("TZOFFSETTO").and_then(seconds),
                get("DTSTART").and_then(|text| Time::read(text, None)),
            ) else {
                continue;
            };
            let start = start.wall();
            own.before = get("TZOFFSETFROM").and_then(seconds).unwrap_or(to);
            own.changes.push((start, to));
            if let Some(rule) = get("RRULE") {
                let far = start + Duration::days(366 * 600);
                let more = self.repeat(rule, start, None, (start, far), MOST);
                let more = more.unwrap_or_default();
                own.changes.extend(more.into_iter().map(|at| (at, to)));
            }
        }
        own.changes.sort_unstable();
        if let Some((_, first)) = own.changes.first() {
            if own.changes.len() == 1 {
                own.before = *first;
            }
            let name = name.val.as_str().trim_matches('"').trim().to_owned();
            self.own.insert(name, own);
        }
    }

    fn known(&mut self, name: &str) -> Option<chrono_tz::Tz> {
        if let Some(zone) = self.names.get(name) {
            return *zone;
        }
        let zone = known(name);
        self.names.insert(name.to_owned(), zone);
        zone
    }

    fn moment(&mut self, wall: NaiveDateTime, zone: Option<&str>) -> Option<DateTime<Utc>> {
        let Some(name) = zone else {
            return self.home.moment(wall);
        };
        if let Some(zone) = self.known(name) {
            return moment(&zone, wall);
        }
        if let Some(own) = self.own.get(name) {
            let later = own.changes.partition_point(|(from, _)| *from <= wall);
            let now = later.checked_sub(1).and_then(|at| own.changes.get(at));
            let ahead = now.map_or(own.before, |(_, ahead)| *ahead);
            let at = wall.checked_sub_signed(Duration::seconds(ahead.into()))?;
            return Some(at.and_utc());
        }
        self.met_unknown = true;
        self.home.moment(wall)
    }

    fn when(&mut self, time: &Time) -> Option<When> {
        Some(match time {
            Time::Day(day) => When::Day(*day),
            Time::World(time) => When::At(time.and_utc()),
            Time::Wall(time, zone) => When::At(self.moment(*time, zone.as_deref())?),
        })
    }

    /// What the clock on the wall shows in the zone of `like`.
    fn wall(&mut self, at: NaiveDateTime, like: &Time) -> NaiveDateTime {
        let Time::Wall(_, zone) = like else {
            return at;
        };
        let world = at.and_utc();
        match zone.as_deref() {
            Some(name) => match (self.known(name), self.own.get(name)) {
                (Some(zone), _) => world.with_timezone(&zone).naive_local(),
                (None, Some(own)) => {
                    let ahead = |by: i32| at + Duration::seconds(by.into());
                    // No place on earth is a day ahead, so only a few are left to look at.
                    let later = at + Duration::days(1);
                    let end = own.changes.partition_point(|(from, _)| *from <= later);
                    let mut before = own.changes.iter().take(end).rev();
                    let now = before.find(|(from, by)| *from <= ahead(*by));
                    ahead(now.map_or(own.before, |(_, by)| *by))
                }
                (None, None) => self.home.on_the_wall(world),
            },
            None => self.home.on_the_wall(world),
        }
    }

    /// Works out a rule on the clock on the wall, so that ten o'clock stays ten o'clock in summer.
    fn repeat(
        &mut self,
        rule: &str,
        start: NaiveDateTime,
        until: Option<NaiveDateTime>,
        (from, to): (NaiveDateTime, NaiveDateTime),
        most: usize,
    ) -> Option<Vec<NaiveDateTime>> {
        let began = Instant::now();
        let patience = self.patience.min(FOR_ONE_RULE);
        if patience.is_zero() {
            return None;
        }
        let utc = |wall: NaiveDateTime| wall.and_utc().with_timezone(&rrule::Tz::UTC);
        let parts: Vec<String> = rule
            .trim()
            .split(';')
            .filter(|part| !part.is_empty())
            .filter_map(|part| {
                if !part.to_ascii_uppercase().starts_with("UNTIL=") {
                    return Some(part.to_owned());
                }
                until.map(|until| format!("UNTIL={}", until.format("%Y%m%dT%H%M%SZ")))
            })
            .collect();
        let rule: RRule<Unvalidated> = parts.join(";").parse().ok()?;
        let rule = rule.build(utc(start)).ok()?.limit();
        let mut dates = Vec::new();
        let mut is_clear = true;
        for date in &rule {
            let date = date.naive_utc();
            if date > to || dates.len() >= most {
                break;
            }
            if date >= from {
                dates.push(date);
            }
            if began.elapsed() > patience {
                is_clear = false;
                break;
            }
        }
        self.patience = self.patience.saturating_sub(began.elapsed());
        is_clear.then_some(dates)
    }
}

/// "Europe/Berlin", the same with something in front, or "W. Europe Standard Time".
fn known(name: &str) -> Option<chrono_tz::Tz> {
    if let Ok(zone) = name.parse() {
        return Some(zone);
    }
    let mut rest = name;
    while let Some((_, end)) = rest.split_once('/') {
        if let Ok(zone) = end.parse() {
            return Some(zone);
        }
        rest = end;
    }
    sys::zone_of_windows(name)?.parse().ok()
}

/// "+0530" or "-080000" in seconds.
fn seconds(text: &str) -> Option<i32> {
    let text = text.trim();
    let (sign, digits) = match text.strip_prefix('-') {
        Some(digits) => (-1, digits),
        None => (1, text.strip_prefix('+').unwrap_or(text)),
    };
    let two = |at: usize| digits.get(at..at + 2)?.parse::<i32>().ok();
    let more = two(4).unwrap_or(0);
    Some(sign * (two(0)? * 3600 + two(2)? * 60 + more))
}

/// An entry as it stands in the file.
struct Raw {
    uid: String,
    sequence: i64,
    /// It speaks only about the date that was here before.
    instead_of: Option<When>,
    text: Text,
    start: Time,
    rule: Option<String>,
    more: Vec<Time>,
    except: Vec<Time>,
    is_off: bool,
    is_done: bool,
}

impl Raw {
    fn read(block: &Component, zones: &mut Zones) -> Option<Raw> {
        let get = |name: &str| block.find_prop(name).map(|property| property.val.as_str());
        let words = |name: &str, most: usize| {
            let property = block.find_prop(name).cloned();
            let text = property.map(|property| property.val.unescape_text());
            let text = clean(text.as_ref().map_or("", |text| text.as_str()));
            text.chars().take(most).collect::<String>()
        };
        let line = |name: &str| words(name, LINE).replace('\n', " ");
        let time = |name: &str| Time::all(block.find_prop(name)?).into_iter().next();
        let all = |name: &str| -> Vec<Time> {
            let of_name = block.properties.iter().filter(|p| p.name == name);
            of_name.flat_map(Time::all).collect()
        };
        // For something to do, the day it is due counts and not the day to begin.
        let start = if block.name == "VTODO" {
            time("DUE")?
        } else {
            time("DTSTART")?
        };
        zones.when(&start)?;
        let mut text = Text {
            title: line("SUMMARY"),
            note: words("DESCRIPTION", NOTE),
            place: line("LOCATION"),
            subject: line("CATEGORIES"),
        };
        if text.title.is_empty() {
            text.title = "A date without a name".into();
        }
        let uid = get("UID").unwrap_or_default().trim();
        let uid = if uid.is_empty() {
            format!("{start:?} {}", text.title)
        } else {
            uid.chars().take(LINE).collect()
        };
        let status = get("STATUS")
            .unwrap_or_default()
            .trim()
            .to_ascii_uppercase();
        let instead_of = time("RECURRENCE-ID").and_then(|time| zones.when(&time));
        Some(Raw {
            uid,
            sequence: get("SEQUENCE")
                .and_then(|n| n.trim().parse().ok())
                .unwrap_or(0),
            instead_of,
            text,
            start,
            rule: get("RRULE").map(str::to_owned),
            more: all("RDATE"),
            except: all("EXDATE"),
            is_off: status == "CANCELLED",
            is_done: status == "COMPLETED",
        })
    }

    /// All dates in the window, and whether the rule was understood.
    fn dates(&self, zones: &mut Zones, window: Window) -> (Vec<When>, bool) {
        let first = zones.when(&self.start);
        let mut is_clear = true;
        let mut walls = Vec::new();
        if let Some(rule) = &self.rule {
            // The rule may count the end in the world's time.
            let until = rule.split(';').find_map(|part| {
                let (name, value) = part.split_once('=')?;
                name.eq_ignore_ascii_case("UNTIL").then_some(value)
            });
            let until = until.and_then(|until| Time::read(until, None));
            let until = until.map(|until| match until {
                Time::World(at) => zones.wall(at, &self.start),
                Time::Wall(wall, _) => wall,
                // The last day is a day with dates.
                Time::Day(day) => day.and_time(chrono::NaiveTime::MIN) + Duration::seconds(86_399),
            });
            // A day more on both sides, because the zone comes later.
            let from = window.from.naive_utc() - Duration::days(1);
            let to = window.to.naive_utc() + Duration::days(1);
            let most = MOST.min(zones.room);
            match zones.repeat(rule, self.start.wall(), until, (from, to), most) {
                Some(dates) => {
                    zones.room -= dates.len();
                    walls = dates;
                }
                None => is_clear = false,
            }
        }
        let mut dates: Vec<When> = Vec::new();
        if self.rule.is_none() || !is_clear {
            dates.extend(first);
        }
        for wall in walls {
            dates.extend(zones.when(&self.start.like(wall)));
        }
        let more = self.more.iter().take(MOST);
        dates.extend(more.filter_map(|time| zones.when(time)));
        let except = self.except.iter().take(MOST_EXCEPT);
        let except: HashSet<When> = except.filter_map(|time| zones.when(time)).collect();
        dates.retain(|date| !except.contains(date));
        dates.sort_unstable();
        dates.dedup();
        (dates, is_clear)
    }
}

/// Puts together what the file says about one thing: its rule, and dates that were moved.
fn together(
    uid: String,
    group: Vec<Raw>,
    zones: &mut Zones,
    window: Window,
) -> (Option<Entry>, bool) {
    let (mut singles, mut whole): (Vec<Raw>, Vec<Raw>) =
        group.into_iter().partition(|raw| raw.instead_of.is_some());
    // The newest version counts, and of two that are as new the last one.
    whole.sort_by_key(|raw| raw.sequence);
    let whole = whole.pop();
    // Each of them is held against all the others.
    let too_many = singles.len().saturating_sub(MOST);
    singles.drain(..too_many);
    let mut is_clear = too_many == 0;
    let mut entry = match &whole {
        Some(raw) => {
            let (dates, clear) = raw.dates(zones, window);
            is_clear &= clear;
            let dated = |when| Dated { when, text: None };
            Entry {
                uid,
                text: raw.text.clone(),
                repeats: (raw.rule.is_some() && clear) || !raw.more.is_empty(),
                dates: dates.into_iter().map(dated).collect(),
                only_some: false,
                cancelled: Vec::new(),
                is_off: raw.is_off,
                is_done: raw.is_done,
            }
        }
        None => Entry {
            uid,
            text: singles
                .first()
                .map(|raw| raw.text.clone())
                .unwrap_or_default(),
            dates: Vec::new(),
            repeats: true,
            only_some: true,
            cancelled: Vec::new(),
            is_off: false,
            is_done: false,
        },
    };
    for raw in singles {
        let (Some(before), Some(when)) = (raw.instead_of, zones.when(&raw.start)) else {
            continue;
        };
        entry.dates.retain(|date| date.when != before);
        entry.cancelled.push(before);
        if !raw.is_off {
            entry.dates.push(Dated {
                when,
                text: (raw.text != entry.text).then_some(raw.text),
            });
        }
    }
    if entry.is_off {
        entry.dates.clear();
    }
    (Some(entry), is_clear)
}
