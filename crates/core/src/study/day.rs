//! Days as a person counts them. Only `now` asks for the time. Everything else is told when it is.

use chrono::{DateTime, Duration, FixedOffset, Local, NaiveDate};

/// Now, on the clock of this PC.
pub type Now = DateTime<FixedOffset>;

/// For the programs. A test makes up its own.
pub fn now() -> Now {
    Local::now().fixed_offset()
}

/// Whoever learns at one in the morning still means the evening before.
const STARTS: Duration = Duration::hours(4);

/// The day that a moment belongs to.
pub fn day_of(now: Now) -> NaiveDate {
    (now.naive_local() - STARTS).date()
}

/// Days since 1970, for the database.
pub(super) fn number(day: NaiveDate) -> i64 {
    (day - NaiveDate::default()).num_days()
}

/// The way back. A number that is not a day becomes the first day of 1970.
pub(super) fn day(number: i64) -> NaiveDate {
    let since = Duration::try_days(number).unwrap_or_default();
    let day = NaiveDate::default().checked_add_signed(since);
    day.unwrap_or_default()
}
