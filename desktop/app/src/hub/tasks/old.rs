// The tasks that kept sliding from day to day and wait for your answer: which they are and what each answer does. The phone
// has the same in OldTasks.kt.
use hubstore::sync::{Row, text};
use serde_json::{Value, json};

use super::actions::{Deed, Shift, reschedule};
use super::moves::{first_due, moved_words};
use crate::hub::rows::{deleted, key, slid};
use crate::hub::undo::Change;
use crate::time::{at_clock, at_time, day_start};

const NO_YEAR: i64 = 300 * 24 * 3_600_000;

// It waits for your answer.
pub fn waits(r: &Row) -> bool {
    !deleted(r) && text(r, "status") == "suggested" && slid(r)
}

// The first day it was due.
pub fn since(r: &Row) -> i64 {
    first_due(r)
        .or_else(|| at_time(r.get("rolled_from")))
        .or_else(|| at_time(r.get("at")))
        .unwrap_or(0)
}

// The day its date is read on: within a year of it the date needs no year.
pub fn read_on(at: i64, now: i64) -> i64 {
    if now - at < NO_YEAR { at } else { now }
}

// Those that wait, the oldest first.
pub fn waiting<'a>(items: impl IntoIterator<Item = &'a Row>) -> Vec<Row> {
    let mut out: Vec<Row> = items.into_iter().filter(|r| waits(r)).cloned().collect();
    out.sort_by_cached_key(|r| (since(r), key(r)));
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Drop,
    Today,
    Another(Shift),
}

// The days of Another day.
pub const DAYS: [(&str, Shift); 3] = [
    ("Tomorrow", Shift::Tomorrow),
    ("Next week", Shift::NextWeek),
    ("In a month", Shift::Month),
];

impl Answer {
    // "tomorrow", "next week" or "13 February".
    fn day(shift: Shift, now: i64) -> String {
        if shift == Shift::NextWeek {
            return "next week".into();
        }
        moved_words(shift.at(now), now).replacen("Moved to ", "", 1)
    }

    pub fn said(self, n: usize, now: i64) -> String {
        let day = |shift| Self::day(shift, now);
        match (self, n) {
            (Self::Drop, 1) => "Dropped".into(),
            (Self::Today, 1) => "It is on today’s list".into(),
            (Self::Another(shift), 1) => format!("Moved to {}", day(shift)),
            (Self::Drop, _) => format!("{n} tasks dropped"),
            (Self::Today, _) => format!("{n} tasks moved to today"),
            (Self::Another(shift), _) => format!("{n} tasks moved to {}", day(shift)),
        }
    }

    // One change for each task. Every answer but Drop clears the earlier moves, so it is a normal task again. A dropped
    // one keeps them, which is how Finished knows it.
    pub fn deed(self, rows: &[Row], now: i64) -> Deed {
        let today = |r: &Row| at_time(r.get("at")).map_or(day_start(now), |at| at_clock(day_start(now), at));
        let each = |patch: &dyn Fn(&Row) -> Value| rows.iter().map(|r| Change::new("items", r, patch(r))).collect();
        Deed {
            said: self.said(rows.len(), now),
            changes: match self {
                Self::Drop => each(&|_| json!({ "status": "dismissed" })),
                Self::Today => {
                    each(&|r| json!({ "status": "open", "at": today(r), "rolls": null, "rolled_from": null }))
                }
                Self::Another(shift) => reschedule(rows, shift.at(now), now).changes,
            },
        }
    }
}
