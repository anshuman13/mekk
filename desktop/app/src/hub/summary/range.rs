// The dates the Slack summary's chats are read for.
use hubstore::sync::{Row, num, text};
use jiff::tz::TimeZone;

use crate::hub::rows::deleted;
use crate::time::{at_hour, day_start, local};

pub const RANGES: [(&str, &str); 4] = [
    ("today", "Today"),
    ("week", "This week"),
    ("last", "Last week"),
    ("month", "This month"),
];

// Monday of the week of `now`, at midnight.
fn week_start(now: i64) -> i64 {
    let back = i64::from(local(now).weekday().to_monday_zero_offset());
    at_hour(now, -back, 0)
}

fn month_start(now: i64, months: i32) -> i64 {
    let d = local(now).date().first_of_month();
    let d = d.checked_add(jiff::Span::new().months(months)).unwrap_or(d);
    d.to_zoned(TimeZone::system())
        .map_or(now, |z| z.timestamp().as_millisecond())
}

fn span(range: &str, now: i64) -> (i64, i64) {
    let week = week_start(now);
    match range {
        "today" => (day_start(now), at_hour(now, 1, 0)),
        "last" => (at_hour(week, -7, 0), week),
        "month" => (month_start(now, 0), month_start(now, 1)),
        _ => (week, at_hour(week, 7, 0)),
    }
}

// The Slack chats with a summary whose last message lies in the range, newest first.
pub fn chats_in(chats: &[Row], range: &str, now: i64) -> Vec<Row> {
    let (from, to) = span(range, now);
    let mut out: Vec<Row> = chats
        .iter()
        .filter(|c| !deleted(c) && !text(c, "summary").trim().is_empty() && (from..to).contains(&num(c, "last_at")))
        .cloned()
        .collect();
    out.sort_by_key(|c| -num(c, "last_at"));
    out
}
