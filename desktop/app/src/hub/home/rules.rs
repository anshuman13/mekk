// The rules of the morning brief, and which times are only a day. The phone has the same in BriefRules.kt; both run
// `shared/fixtures/morning-brief.json`.
use serde::Deserialize;

use crate::format::plural;
use crate::time::{MORNING, TYPED, clock, day_end, day_start, hour_minute};

const DAY: i64 = 24 * 3_600_000;
// One line for several chats, as an older hub writes it.
const CHATS: &str = "chats";

// A task's time is set unless it sits on the default 09:00 slot.
pub fn has_time(at: Option<i64>) -> bool {
    at.is_some_and(|t| hour_minute(t) != (MORNING, 0) || t.rem_euclid(60_000) == TYPED)
}

// One thing of the brief, as the hub keeps it in the row's `rows`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Line {
    // The key of its card, where a chat has the id of its live chat.
    pub key: String,
    // Its place over work and personal.
    #[serde(default)]
    pub n: usize,
    pub title: String,
    #[serde(default)]
    pub why: String,
    // The free time a task fits in.
    #[serde(default)]
    pub slot: Option<(i64, i64)>,
    // The live chats that waited.
    #[serde(default)]
    pub chats: Vec<String>,
}

// The lines of the day's rows in their order, each once. Those of an older hub have no key and are left out.
pub fn lines<'a>(rows: impl IntoIterator<Item = &'a str>) -> Vec<Line> {
    let mut out: Vec<Line> = Vec::new();
    for json in rows {
        let list: Vec<serde_json::Value> = serde_json::from_str(json).unwrap_or_default();
        for line in list.into_iter().filter_map(|v| serde_json::from_value::<Line>(v).ok()) {
            for line in one_each(line) {
                if !out.iter().any(|l| l.key == line.key) {
                    out.push(line);
                }
            }
        }
    }
    out.sort_by_key(|l| l.n);
    out
}

// The chats of an older hub's one line, without a title, which `left` gives them.
fn one_each(line: Line) -> Vec<Line> {
    if line.key != CHATS {
        return vec![line];
    }
    let one = |id: &String| Line {
        key: format!("chat:{id}"),
        title: String::new(),
        why: "It can't go on without you.".into(),
        chats: vec![id.clone()],
        ..line.clone()
    };
    line.chats.iter().map(one).collect()
}

// What still waits: `open` knows the cards, `chats` are the chats that wait, by id and title.
pub fn left(lines: &[Line], open: impl Fn(&Line) -> bool, chats: &[(String, String)]) -> Vec<Line> {
    let named = |l: &Line| {
        if !l.title.is_empty() {
            return Some(l.clone());
        }
        let (_, title) = chats.iter().find(|c| l.chats.contains(&c.0))?;
        let title = format!("{title} waits for you");
        Some(Line { title, ..l.clone() })
    };
    lines.iter().filter(|l| open(l)).filter_map(named).collect()
}

// What a quiet brief says. `meetings` are by start.
pub fn nothing_waits<T: std::fmt::Display>(meetings: impl IntoIterator<Item = (T, i64)>, now: i64) -> String {
    let quiet = "Nothing waits for you.";
    let mut which = "first";
    for (title, starts) in meetings {
        if starts >= day_end(now) {
            break;
        }
        if starts > now {
            return format!("{quiet} The {which} meeting is {title} at {}.", clock(starts));
        }
        if starts >= day_start(now) {
            which = "next";
        }
    }
    quiet.to_owned()
}

// How old a calendar is that could not be read.
pub fn last_read(profile: &str, at: i64, now: i64) -> String {
    // A day of 23 or 25 hours still counts as one.
    let days = (day_start(now) - day_start(at) + DAY / 2) / DAY;
    let when = match days {
        ..=0 => format!("at {}", clock(at)),
        1 => format!("yesterday at {}", clock(at)),
        _ => format!("{} ago", plural(usize::try_from(days).unwrap_or(0), "day")),
    };
    format!("Your {profile} calendar was last read {when}.")
}
