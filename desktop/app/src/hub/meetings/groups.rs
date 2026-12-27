// The groups of the Meetings list: what runs now with what is next, today and the coming days, and for a search or a
// filter the days behind. The day is in a group's label, so a row shows only its time.
use std::collections::HashSet;

use hubstore::sync::{Row, text};

use super::rules::{
    ActionCount, ends, group_meetings, is_all_day, is_call, is_event, is_live_now, links_of, list_of, starts,
};
use crate::format::plural;
use crate::hub::rows::{live, same_event};
use crate::time::{at_hour, day_end, day_start, week_day};

// A meeting this close to its start can be joined, as on Home.
const SOON: i64 = 10 * 60_000;
// The list ends its coming days before this one, counted from today.
const DAYS_AHEAD: i64 = 8;
pub const TODAY: &str = "Today";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum When {
    // Runs, or is the next one today.
    Now,
    // Today and later.
    Ahead,
    Earlier,
}

pub struct Group {
    pub label: String,
    pub when: When,
    pub rows: Vec<Row>,
}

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

// `narrowed` are the meetings a search or a filter found: those have no Now and next, but all
// coming days and the days behind.
pub fn groups(meetings: &[Row], narrowed: bool, now: i64) -> Vec<Group> {
    let (today, tomorrow) = (day_start(now), day_end(now));
    let limit = if narrowed {
        i64::MAX
    } else {
        at_hour(now, DAYS_AHEAD, 0)
    };
    let at = |m: &Row| starts(m).unwrap_or(0);
    let (earlier, rest): (Vec<Row>, Vec<Row>) = dated(meetings)
        .into_iter()
        .partition(|m| at(m) < today && ends(m).unwrap_or(at(m)) <= now);
    let next = rest.iter().map(at).find(|s| *s > now && *s < tomorrow);
    let (first, rest): (Vec<Row>, Vec<Row>) = rest
        .into_iter()
        .partition(|m| !narrowed && !is_all_day(m) && (is_live_now(m, now) || Some(at(m)) == next));
    let mut out: Vec<Group> = Vec::new();
    if !first.is_empty() {
        out.push(Group {
            label: "Now and next".into(),
            when: When::Now,
            rows: first,
        });
    }
    for m in rest.into_iter().filter(|m| at(m) < limit) {
        let s = at(&m);
        let label = if s < tomorrow {
            TODAY.to_string()
        } else if s < at_hour(now, 2, 0) {
            "Tomorrow".to_string()
        } else {
            week_day(s, now)
        };
        match out.last_mut() {
            Some(g) if g.label == label => g.rows.push(m),
            _ => out.push(Group {
                label,
                when: When::Ahead,
                rows: vec![m],
            }),
        }
    }
    if narrowed {
        out.extend(group_meetings(&earlier, now).into_iter().map(|(label, rows)| Group {
            label,
            when: When::Earlier,
            rows,
        }));
    }
    out
}

// Where to join a meeting that runs or is about to: its call, else its page in the calendar.
pub fn join_url(m: &Row, now: i64) -> Option<String> {
    let s = starts(m)?;
    if is_event(m) || is_all_day(m) || s > now + SOON || ends(m).unwrap_or(s) <= now {
        return None;
    }
    let call = links_of(m).into_iter().map(|(_, url)| url).find(|url| is_call(url));
    call.or_else(|| calendar_url(m))
}

pub fn calendar_url(m: &Row) -> Option<String> {
    Some(text(m, "calendar_url"))
        .filter(|url| url.starts_with("https://"))
        .map(str::to_string)
}

// "2 decisions · 1 action for you", or nothing.
pub fn outcome(m: &Row, mine: ActionCount) -> String {
    let decisions = list_of(text(m, "decisions")).len();
    let actions = mine.total + mine.review;
    [
        (decisions > 0).then(|| plural(decisions, "decision")),
        (actions > 0).then(|| format!("{} for you", plural(actions, "action"))),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" · ")
}
