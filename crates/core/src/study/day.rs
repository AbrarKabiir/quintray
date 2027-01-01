//! Days as a person counts them. Nothing here asks for the time: whoever calls says when it is.

use chrono::{DateTime, Duration, FixedOffset, NaiveDate};

/// Now, on the clock of this PC.
pub type Now = DateTime<FixedOffset>;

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
