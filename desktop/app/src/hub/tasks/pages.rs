// What Tasks shows, from the synced tasks: its groups, their order and what a row says. The phone has the same in
// TaskPages.kt.
use std::cmp::Ordering;
use std::sync::LazyLock;

use hubstore::sync::{Row, parse_times, text};
use regex::Regex;

use super::old;
use super::repeat::is_repeat;
use super::search::{card_word, search_tasks};
use crate::hub::board::rules::CARD;
use crate::hub::home::{due_at, has_time, late_for};
use crate::hub::rows::{asked, deleted, finished, key, shown_title, status_time};
use crate::hub::search::rules::is_task;
use crate::time::{at_hour, at_time, clock, day, day_end, day_start, local, month};

const WEEK: i64 = 7;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum View {
    #[default]
    List,
    Week,
    Done,
}

impl View {
    pub const EACH: [(Self, &'static str); 3] = [(Self::List, "List"), (Self::Week, "Week"), (Self::Done, "Finished")];

    pub fn name(self) -> &'static str {
        Self::EACH.into_iter().find(|v| v.0 == self).map_or("", |v| v.1)
    }
}

// Which tasks show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Only {
    People,
    Waiting,
    Repeats,
    Work,
    Personal,
}

impl Only {
    pub const EACH: [Self; 5] = [Self::People, Self::Waiting, Self::Repeats, Self::Work, Self::Personal];

    pub fn label(self) -> &'static str {
        match self {
            Self::People => "Asked by people",
            Self::Waiting => "Waiting on others",
            Self::Repeats => "Repeats",
            Self::Work => "Work",
            Self::Personal => "Personal",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Self::People => "comment",
            Self::Waiting => "person",
            Self::Repeats => "sync",
            Self::Work => "briefcase",
            Self::Personal => "home",
        }
    }

    // The account of its tasks, None for both.
    pub fn profile(self) -> Option<&'static str> {
        match self {
            Self::Work => Some("work"),
            Self::Personal => Some("personal"),
            _ => None,
        }
    }

    fn takes(self, r: &Row) -> bool {
        match self {
            Self::People => asked(r),
            Self::Waiting => waits(r),
            Self::Repeats => is_repeat(text(r, "text")),
            Self::Work | Self::Personal => self.profile() == Some(text(r, "profile")),
        }
    }
}

// What the end of a group's rows says; a late task says when it was due in any of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    // The rows are of one day, so only a time.
    Time,
    // The day too.
    Day,
    // Since when somebody else has it.
    Since,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Late,
    Today,
    Open,
    Waiting,
    NoDate,
    Done,
    Person,
}

pub struct Part {
    pub label: String,
    pub kind: Kind,
    pub rows: Vec<Row>,
    pub end: End,
    // The day all rows are due on, which a new task there gets too.
    pub day: Option<i64>,
    // The line under it that shows the next rows.
    pub more: Option<String>,
}

#[derive(Default)]
pub struct Page {
    pub parts: Vec<Part>,
    // There is no task at all.
    pub blank: bool,
}

fn open(r: &Row) -> bool {
    !deleted(r) && text(r, "status") == "open" && text(r, "source") != "calendar"
}

fn due(r: &Row) -> Option<i64> {
    at_time(r.get("at")).map(due_at)
}

fn rank(r: &Row) -> f64 {
    r.get("rank").and_then(serde_json::Value::as_f64).unwrap_or(1e15)
}

// Tasks without a time: what people ask first, then as they were ranked, then the oldest edit.
pub fn untimed_order(a: &Row, b: &Row) -> Ordering {
    let edited = |r: &Row| hubstore::sync::num(r, "updated_at");
    (!asked(a))
        .cmp(&!asked(b))
        .then(rank(a).total_cmp(&rank(b)))
        .then(edited(a).cmp(&edited(b)))
        .then_with(|| key(a).cmp(&key(b)))
}

// The open tasks with a date: the late ones by when they were due, then day by day, those with a time first.
fn dated(rows: &[&Row], now: i64) -> Vec<(i64, Row)> {
    let start = day_start(now);
    let mut out: Vec<(i64, Row)> = rows.iter().filter_map(|r| Some((due(r)?, (*r).clone()))).collect();
    let place = |at: i64| match (at < start, has_time(Some(at))) {
        (true, _) => (0, false, at),
        (_, true) => (day_start(at), false, at),
        _ => (day_start(at), true, 0),
    };
    out.sort_by(|a, b| place(a.0).cmp(&place(b.0)).then_with(|| untimed_order(&a.1, &b.1)));
    out
}

fn rows_of<'a>(list: impl IntoIterator<Item = &'a (i64, Row)>) -> Vec<Row> {
    list.into_iter().map(|t| t.1.clone()).collect()
}

fn part(label: impl Into<String>, kind: Kind, rows: Vec<Row>, end: End) -> Part {
    Part {
        label: label.into(),
        kind,
        rows,
        end,
        day: None,
        more: None,
    }
}

// Today, Tomorrow, the weekday, and from a week on the date.
pub fn day_name(at: i64, now: i64) -> String {
    match days_from(now, at) {
        0 => "Today".into(),
        1 => "Tomorrow".into(),
        2..WEEK => local(at).strftime("%A").to_string(),
        _ => day(at, now),
    }
}

// How many days `to` is after `from`; a day of 23 or 25 hours counts as one.
pub fn days_from(from: i64, to: i64) -> i64 {
    const DAY: i64 = 24 * 3_600_000;
    (day_start(to) - day_start(from) + DAY / 2).div_euclid(DAY)
}

// Today, Yesterday, or the date.
fn past_day(at: i64, now: i64) -> String {
    match days_from(at, now) {
        0 => "Today".into(),
        1 => "Yesterday".into(),
        _ => day(at, now),
    }
}

// When a task was written: its first change. Unknown for one from before the source kept its time.
pub fn made(r: &Row) -> Option<i64> {
    let times = parse_times(r.get("field_times"));
    times.get("source")?;
    times.iter().filter(|(k, _)| !k.contains('@')).map(|(_, t)| *t).min()
}

static WAITS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^waiting\s+(?:on|for)\s").unwrap());

// Someone else does it, or its title says so.
fn waits(r: &Row) -> bool {
    !text(r, "assignee").trim().is_empty() || (due(r).is_none() && WAITS.is_match(&shown_title(r)))
}

fn waits_since(r: &Row) -> Option<i64> {
    if text(r, "assignee").trim().is_empty() {
        made(r)
    } else {
        parse_times(r.get("field_times")).get("assignee").copied()
    }
}

// The rows under the month of `at`, in the order they come in.
fn by_month(rows: Vec<(i64, Row)>, now: i64) -> Vec<Part> {
    let mut out: Vec<Part> = Vec::new();
    for (at, r) in rows {
        let name = month(at, now);
        match out.last_mut().filter(|p| p.label == name) {
            Some(p) => p.rows.push(r),
            None => out.push(part(name, Kind::Done, vec![r], End::Day)),
        }
    }
    out
}

fn list(rows: &[&Row], slid: Vec<Row>, now: i64) -> Vec<Part> {
    let (theirs, mine): (Vec<&Row>, Vec<&Row>) = rows.iter().copied().partition(|r| waits(r));
    let all = dated(&mine, now);
    let (start, end, week) = (day_start(now), day_end(now), at_hour(now, WEEK, 0));
    let between = |from: i64, to: i64| rows_of(all.iter().filter(|t| t.0 >= from && t.0 < to));
    let mut late = between(i64::MIN, start);
    late.extend(slid);
    let mut today = part("Today", Kind::Today, between(start, end), End::Time);
    today.day = Some(start);
    let mut undated: Vec<Row> = mine.into_iter().filter(|r| due(r).is_none()).cloned().collect();
    undated.sort_by(untimed_order);
    let mut waiting: Vec<Row> = theirs.into_iter().cloned().collect();
    waiting.sort_by_key(|r| (waits_since(r).unwrap_or(i64::MAX), key(r)));
    vec![
        part("Late", Kind::Late, late, End::Day),
        today,
        part("This week", Kind::Open, between(end, week), End::Day),
        part("Later", Kind::Open, between(week, i64::MAX), End::Day),
        part("Waiting on others", Kind::Waiting, waiting, End::Since),
        part("No date", Kind::NoDate, undated, End::Day),
    ]
}

// The next seven days from today. What is late is on today.
fn week(rows: &[&Row], now: i64) -> Vec<Part> {
    let all = dated(rows, now);
    let day_part = |i: i64| {
        let (from, to) = (at_hour(now, i, 0), at_hour(now, i + 1, 0));
        let on = all.iter().filter(|t| t.0 < to && (i == 0 || t.0 >= from));
        let name = local(from).strftime("%A %-d").to_string();
        let (name, kind) = if i == 0 {
            (format!("Today, {name}"), Kind::Today)
        } else {
            (name, Kind::Open)
        };
        let mut p = part(name, kind, rows_of(on), End::Time);
        p.day = Some(from);
        p
    };
    (0..WEEK).map(day_part).collect()
}

fn by_person(rows: &[&Row], now: i64) -> Vec<Part> {
    let who = |r: &Row| match text(r, "assignee").trim() {
        "" if asked(r) => crate::hub::rows::person(r).to_owned(),
        who => who.to_owned(),
    };
    let mut out: Vec<Part> = Vec::new();
    for (_, r) in dated(rows, now) {
        add_to(&mut out, who(&r), r);
    }
    let mut undated: Vec<&Row> = rows.iter().copied().filter(|r| due(r).is_none()).collect();
    undated.sort_by(|a, b| untimed_order(a, b));
    for r in undated {
        add_to(&mut out, who(r), r.clone());
    }
    out.sort_by_key(|p| (p.label.is_empty(), p.label.to_lowercase()));
    for p in &mut out {
        if p.label.is_empty() {
            p.label = "Only you".into();
        }
    }
    out
}

fn add_to(out: &mut Vec<Part>, who: String, r: Row) {
    match out.iter_mut().find(|p| p.label == who) {
        Some(p) => p.rows.push(r),
        None => out.push(part(who, Kind::Person, vec![r], End::Day)),
    }
}

// Those closed in the last month with any, and `more` months before.
fn done(items: &[&Row], more: usize, now: i64) -> Vec<Part> {
    let done = items.iter().filter(|r| !deleted(r) && finished(r));
    let mut done: Vec<(i64, Row)> = done.map(|r| (status_time(r), (*r).clone())).collect();
    done.sort_by_key(|t| (std::cmp::Reverse(t.0), key(&t.1)));
    let mut parts = by_month(done, now);
    if let Some(next) = parts.get(more + 1).map(|p| p.label.clone()) {
        parts.truncate(more + 1);
        parts[more].more = Some(format!("{next} and before"));
    }
    parts
}

// What the page is asked for. `more` is how often the line under the finished ones was pressed.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Asked {
    pub view: View,
    pub only: Option<Only>,
    pub query: Option<String>,
    pub people: bool,
    pub more: usize,
}

pub fn page(all: &[Row], ask: &Asked, now: i64) -> Page {
    if let Some(query) = &ask.query {
        return Page {
            parts: found(all, ask.only, query, now),
            blank: false,
        };
    }
    let items: Vec<&Row> = all.iter().filter(|r| ask.only.is_none_or(|o| o.takes(r))).collect();
    let rows: Vec<&Row> = items.iter().copied().filter(|r| open(r)).collect();
    let mine = |r: &&Row| !deleted(r) && (matches!(text(r, "status"), "open" | "suggested") || finished(r));
    let mut parts = match ask.view {
        // A task that a person asked for and that is not yours yet shows only when you ask for theirs.
        View::List if ask.only == Some(Only::People) => {
            let new = |r: &&&Row| !deleted(r) && text(r, "status") == "suggested" && !old::waits(r);
            let new: Vec<Row> = items.iter().filter(new).map(|r| (*r).clone()).collect();
            let mut parts = vec![part("To confirm", Kind::Open, new, End::Day)];
            parts.extend(list(&rows, old::waiting(items.iter().copied()), now));
            parts
        }
        View::List if ask.people => by_person(&rows, now),
        View::List => list(&rows, old::waiting(items.iter().copied()), now),
        View::Week => week(&rows, now),
        View::Done => done(&items, ask.more, now),
    };
    // Today stays, to add a task to, and so do the days of the week, to drag one to.
    let stays =
        |p: &Part| !p.rows.is_empty() || ask.view == View::Week || (p.kind == Kind::Today && ask.only.is_none());
    parts.retain(stays);
    Page {
        parts,
        blank: !all.iter().any(|r| mine(&r)),
    }
}

// How many tasks today has, with those that are late.
pub fn of_today(items: &[Row], now: i64) -> usize {
    let end = day_end(now);
    items
        .iter()
        .filter(|r| open(r) && due(r).is_some_and(|at| at < end))
        .count()
}

// What a search finds: the open tasks, then the finished ones.
fn found(items: &[Row], only: Option<Only>, query: &str, now: i64) -> Vec<Part> {
    let ours = |r: &&Row| is_task(r) && only.is_none_or(|o| o.takes(r));
    let hits = search_tasks(items, query, now).into_iter().filter(ours).cloned();
    let (done, left): (Vec<Row>, Vec<Row>) = hits.partition(closed);
    let mut parts = vec![
        part("Open", Kind::Open, left, End::Day),
        part("Finished", Kind::Done, done, End::Day),
    ];
    parts.retain(|p| !p.rows.is_empty());
    parts
}

pub fn closed(r: &Row) -> bool {
    matches!(text(r, "status"), "done" | "dismissed")
}

// "2 days" for a task whose day has passed, also one that kept sliding.
pub fn late(r: &Row, now: i64) -> Option<String> {
    let at = due(r).filter(|at| (open(r) || old::waits(r)) && *at < day_start(now))?;
    Some(late_for(at, now))
}

pub fn row_end(r: &Row, end: End, now: i64) -> Option<String> {
    if closed(r) {
        return Some(past_day(status_time(r), now));
    }
    if text(r, "status") == "note" {
        return Some("Note".into());
    }
    if text(r, "status") == CARD {
        return Some(card_word(r).into());
    }
    let time = |at: i64| has_time(Some(at)).then(|| clock(at));
    if late(r, now).is_some() {
        return due(r).map(|at| day(at, now));
    }
    match end {
        End::Time => due(r).and_then(time),
        End::Day => due(r).map(|at| {
            let name = day_name(at, now);
            match (days_from(now, at), time(at)) {
                (0, Some(t)) => t,
                (1..WEEK, Some(t)) => format!("{name} {t}"),
                _ => name,
            }
        }),
        End::Since => waits_since(r).map(|at| format!("Since {}", day(at, now))),
    }
}
