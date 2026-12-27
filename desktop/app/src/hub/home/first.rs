// The order of what needs you, and until when it can be put off. The phone has the same in HomeFirst.kt.
use std::collections::{HashMap, HashSet};

use hubstore::sync::{Row, num, parse_times, text};
use serde::Deserialize;

use crate::time::{at_hour, at_time, clock, day_start};

const MIN: i64 = 60_000;
const HOUR: i64 = 60 * MIN;
const HALF_HOUR: i64 = 30 * MIN;
pub const FULL: &str = "full";

// The order of what waits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Chat,
    // A chat that failed and a build that ended, which only the brief makes cards.
    Failed,
    Built,
    // A meeting that is over, with what came out of it.
    After,
    // An ask with a reply that can be sent.
    Drafted,
    Ask,
    Confirm,
    Unsure,
    // The question about a task that kept sliding, or the line about many of them.
    Old,
    Setup,
}

#[derive(Debug, Clone)]
pub struct Need {
    pub key: String,
    pub kind: Kind,
    pub at: i64,
    // When a person needs the answer.
    pub by: Option<i64>,
    // Its place in the brief of the morning, which goes before the kind.
    pub brief: Option<usize>,
    // The one it comes right after.
    pub follows: Option<String>,
}

#[derive(Default)]
pub struct Waiting {
    pub full: bool,
    // What needs a new sign-in or fails.
    pub connections: Vec<String>,
    pub needs: Vec<Need>,
    // What was put off, and until when.
    pub away: HashMap<String, i64>,
}

// The keys of what needs you now, the first one on top.
pub fn order(w: &Waiting, now: i64) -> Vec<String> {
    let here = |key: &String| w.away.get(key).is_none_or(|until| *until <= now);
    let mut needs: Vec<&Need> = w.needs.iter().filter(|n| here(&n.key)).collect();
    needs.sort_by(|a, b| {
        a.brief
            .unwrap_or(usize::MAX)
            .cmp(&b.brief.unwrap_or(usize::MAX))
            .then(a.kind.cmp(&b.kind))
            .then(a.by.unwrap_or(i64::MAX).cmp(&b.by.unwrap_or(i64::MAX)))
            .then(b.at.cmp(&a.at))
            .then_with(|| a.key.cmp(&b.key))
    });
    let keys: HashSet<&str> = needs.iter().map(|n| n.key.as_str()).collect();
    let (after, own): (Vec<&Need>, Vec<&Need>) = needs
        .iter()
        .partition(|n| n.follows.as_deref().is_some_and(|k| keys.contains(k)));
    let mut out: Vec<String> = w.full.then(|| FULL.into()).into_iter().collect();
    out.extend(w.connections.iter().filter(|k| here(k)).cloned());
    for n in own {
        out.push(n.key.clone());
        let next = after.iter().filter(|a| a.follows.as_ref() == Some(&n.key));
        out.extend(next.map(|a| a.key.clone()));
    }
    out
}

const NOON: i8 = 13;
const EVENING: i8 = 18;
const MORNING: i8 = 8;

// When Mordin brings a thing up, kept as JSON in the item's `focus`: why it matters then, what the person asks and when
// they need the answer.
#[derive(Debug, Default, Clone, Deserialize)]
#[serde(default)]
pub struct Focus {
    at: i64,
    pub why: Option<String>,
    pub ask: Option<String>,
    pub by: Option<i64>,
}

pub fn focus_of(r: &Row) -> Option<Focus> {
    serde_json::from_str(text(r, "focus")).ok()
}

// Until when a thing stays quiet, None once it is up. What Mordin did not judge within an hour comes up by itself, and
// what always shows is not held.
pub fn comes_up(made: i64, focus: Option<i64>, off: Option<i64>, always: bool, now: i64) -> Option<i64> {
    let held = if always { 0 } else { focus.unwrap_or(made + HOUR) };
    Some(held.max(off.unwrap_or(0))).filter(|t| *t > now)
}

// The tasks of a meeting always show.
pub fn row_comes_up(r: &Row, now: i64) -> Option<i64> {
    let always = !text(r, "meeting_id").is_empty();
    let off = at_time(r.get("snoozed_until"));
    comes_up(made_at(r), focus_of(r).map(|f| f.at), off, always, now)
}

pub fn made_at(r: &Row) -> i64 {
    let made = parse_times(r.get("field_times")).get("source").copied();
    made.unwrap_or_else(|| num(r, "updated_at"))
}

// "noon" or "14:30".
pub fn hour_word(at: i64) -> String {
    Some(clock(at))
        .filter(|c| c != "12:00")
        .unwrap_or_else(|| "noon".into())
}

// The choices of Later. When a person needs the answer by a time, only times before it.
pub fn later(now: i64, by: Option<i64>) -> Vec<(String, i64)> {
    let named = |(label, at): (&str, i64)| (label.to_owned(), at);
    let any = any_time(now).into_iter().map(named);
    let Some(by) = by.filter(|by| *by > now) else {
        return any.collect();
    };
    if day_start(by) != day_start(now) {
        return any.filter(|t| t.1 < by).collect();
    }
    let soon = [("In half an hour", now + HALF_HOUR), ("In an hour", now + HOUR)];
    let mut out: Vec<_> = soon.into_iter().map(named).filter(|t| t.1 < by).collect();
    let last = by - HALF_HOUR;
    if last > out.last().map_or(now, |t| t.1) {
        out.push((format!("Just before {}", hour_word(by)), last));
    }
    out
}

// A part of today that is less than an hour away is left out.
fn any_time(now: i64) -> Vec<(&'static str, i64)> {
    let hour = now + HOUR;
    let (noon, evening) = (at_hour(now, 0, NOON), at_hour(now, 0, EVENING));
    let part = if hour < noon {
        Some(("This afternoon", noon))
    } else {
        (hour < evening).then_some(("This evening", evening))
    };
    let mut out = vec![("In an hour", hour)];
    out.extend(part);
    out.push(("Tomorrow", at_hour(now, 1, MORNING)));
    out
}

const ENDS: [char; 4] = ['.', '?', '!', '…'];

pub fn sentence(text: &str) -> String {
    let text = text.trim();
    if text.ends_with(ENDS) {
        text.to_owned()
    } else {
        format!("{text}.")
    }
}
