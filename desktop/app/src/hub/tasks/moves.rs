// When a task was first due and how it moved since, from the list the hub keeps in `moves`, and the words for a due
// time. The phone has the same in TaskMoved.kt; both run `shared/fixtures/task-moves.json`.
use hubstore::sync::{Row, text};
use serde::Deserialize;

use super::pages::days_from;
use crate::hub::home::{due_at, has_time};
use crate::time::{EVENING, at_time, clock, day, local, month};

#[derive(Deserialize)]
struct Move {
    at: i64,
    from: Option<i64>,
    to: Option<i64>,
    by: String,
    #[serde(default)]
    times: usize,
}

fn moves_of(r: &Row) -> Vec<Move> {
    let list: Vec<Move> = serde_json::from_str(text(r, "moves")).unwrap_or_default();
    if !list.is_empty() {
        return list;
    }
    // Moved by the night before the hub kept the list.
    let (from, to) = (at_time(r.get("rolled_from")), at_time(r.get("at")));
    let rolled = from.filter(|from| to.is_some_and(|to| days_from(*from, to) > 0));
    let one = rolled.map(|at| Move {
        at,
        from,
        to,
        by: "mekk".into(),
        times: 0,
    });
    one.into_iter().collect()
}

// The first day it was due, while that is before the day it is due now.
pub fn first_due(r: &Row) -> Option<i64> {
    let first = moves_of(r).first()?.from?;
    at_time(r.get("at"))
        .is_none_or(|at| days_from(first, at) > 0)
        .then_some(first)
}

// "4 January", with the year when it is another one.
pub fn date(at: i64, now: i64) -> String {
    format!("{} {}", local(at).strftime("%-d"), month(at, now))
}

// How a task came to the day it is on: the day and what happened on it.
pub fn trail(r: &Row, now: i64) -> Option<Vec<(String, String)>> {
    let first = first_due(r)?;
    let moved = moves_of(r).into_iter().map(|m| {
        let you = m.by == "you";
        let what = match (m.from, m.to) {
            (_, None) => "Date taken away by you".to_owned(),
            (_, Some(to)) if you => format!("Moved to {} by you", date(to, now)),
            (_, Some(to)) => {
                let next = m.from.is_some_and(|from| days_from(from, to) == 1);
                let to = if m.times > 1 {
                    format!("day by day to {}", date(to, now))
                } else if next {
                    "to the next day".into()
                } else {
                    format!("to {}", date(to, now))
                };
                format!("Moved {to} by Mekk, because it was not done")
            }
        };
        (day(m.at, now), what)
    });
    let start = [(day(first, now), "First due".to_owned())];
    Some(start.into_iter().chain(moved).collect())
}

// One due at 00:00 has only its day too.
fn timed(at: i64) -> bool {
    has_time(Some(due_at(at)))
}

// "Today 14:00", "18 January 15:00", and with only a day "Monday 18 January".
pub fn when_words(at: Option<i64>, now: i64) -> String {
    let Some(at) = at else { return "No date".into() };
    let time = timed(at).then(|| clock(at));
    let near = match days_from(now, at) {
        0 => "Today",
        1 => "Tomorrow",
        -1 => "Yesterday",
        _ => "",
    };
    match (near, time) {
        ("", Some(time)) => format!("{} {time}", date(at, now)),
        ("", None) => format!("{} {}", local(at).strftime("%A"), date(at, now)),
        (near, Some(time)) => format!("{near} {time}"),
        (near, None) => near.into(),
    }
}

// What the line after a move says.
pub fn moved_words(at: Option<i64>, now: i64) -> String {
    let Some(at) = at else {
        return "Has no date now".into();
    };
    let z = local(at);
    let days = days_from(now, at);
    if days == 0 && (z.hour(), z.minute()) == (EVENING, 0) {
        return "Moved to tonight".into();
    }
    format!("Moved to {}", day_words(at, now, " "))
}

// "tomorrow 10:00" or "Friday", in the middle of a line. `sep` stands between the day and the time.
pub fn day_words(at: i64, now: i64, sep: &str) -> String {
    let name = match days_from(now, at) {
        0 => "today".into(),
        1 => "tomorrow".into(),
        -1 => "yesterday".into(),
        2..=6 => local(at).strftime("%A").to_string(),
        _ => date(at, now),
    };
    let time = timed(at).then(|| format!("{sep}{}", clock(at)));
    format!("{name}{}", time.unwrap_or_default())
}
