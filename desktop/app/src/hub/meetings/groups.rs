// The days of Coming up, and where to join a meeting. The day is in a group's label, so a row shows only its time.
use std::collections::HashSet;

use hubstore::sync::{Row, text};

use super::rules::{ends, is_all_day, is_call, is_event, links_of, starts};
use crate::hub::rows::{key, live, same_event};
use crate::time::{at_hour, day_end, whole_day};

// A meeting this close to its start can be joined, as on Home.
const SOON: i64 = 10 * 60_000;
// The list ends its coming days before this one, counted from today.
const DAYS_AHEAD: i64 = 8;
pub const TODAY: &str = "Today";

// The meetings with a time by their start, each event once.
fn dated(meetings: &[Row]) -> Vec<Row> {
    let mut rows: Vec<&Row> = live(meetings).filter(|m| starts(m).is_some()).collect();
    rows.sort_by_key(|m| starts(m));
    let mut ids = HashSet::new();
    let mut out: Vec<Row> = Vec::new();
    for m in rows {
        let at = starts(m);
        let mut beside = out.iter().rev().take_while(|k| starts(k) == at);
        if ids.insert(text(m, "id")) && !beside.any(|k| same_event(k, m)) {
            out.push(m.clone());
        }
    }
    out
}

// The days to come with their meetings, today with what still runs or begins.
pub fn coming(meetings: &[Row], now: i64) -> Vec<(String, Vec<Row>)> {
    let (tomorrow, limit) = (day_end(now), at_hour(now, DAYS_AHEAD, 0));
    let at = |m: &Row| starts(m).unwrap_or(0);
    let mut out: Vec<(String, Vec<Row>)> = Vec::new();
    let ahead = |m: &Row| at(m) < limit && ends(m).unwrap_or(at(m)).max(at(m) + 1) > now;
    for m in dated(meetings).into_iter().filter(ahead) {
        let s = at(&m);
        let label = if s < tomorrow {
            TODAY.to_string()
        } else if s < at_hour(now, 2, 0) {
            "Tomorrow".to_string()
        } else {
            whole_day(s, now)
        };
        match out.last_mut() {
            Some((l, rows)) if *l == label => rows.push(m),
            _ => out.push((label, vec![m])),
        }
    }
    out
}

// The row with the filled Join: the last that can be joined now, else the next one of today with a call.
pub fn next_call(days: &[(String, Vec<Row>)], now: i64) -> Option<String> {
    let today = days
        .iter()
        .filter(|(label, _)| label == TODAY)
        .flat_map(|(_, rows)| rows);
    let ready = today.clone().rfind(|m| join_url(m, now).is_some());
    let next = || {
        today
            .clone()
            .find(|m| starts(m).is_some_and(|s| s > now) && call_url(m, now).is_some())
    };
    ready.or_else(next).map(key)
}

// Where to join a meeting that runs or is about to: its call, else its page in the calendar.
pub fn join_url(m: &Row, now: i64) -> Option<String> {
    let s = starts(m)?;
    if s > now + SOON {
        return None;
    }
    call_url(m, now).or_else(|| calendar_url(m).filter(|_| can_join(m, now)))
}

fn can_join(m: &Row, now: i64) -> bool {
    !is_event(m) && !is_all_day(m) && ends(m).or_else(|| starts(m)).is_some_and(|end| end > now)
}

// The call of a meeting that is not over.
pub fn call_url(m: &Row, now: i64) -> Option<String> {
    let call = links_of(m).into_iter().map(|(_, url)| url).find(|url| is_call(url));
    call.filter(|_| can_join(m, now))
}

pub fn calendar_url(m: &Row) -> Option<String> {
    Some(text(m, "calendar_url"))
        .filter(|url| url.starts_with("https://"))
        .map(str::to_string)
}
