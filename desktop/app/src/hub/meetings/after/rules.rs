// What the page of a meeting that is over says and offers: its parts, the tasks to approve, why there is no summary, who
// a task can go to and the sentences of the summary. Checked by shared/fixtures/after-meeting.json, which the phone's
// AfterLogic.kt runs too.
use std::ops::Range;
use std::sync::LazyLock;

use hubstore::sync::{Row, num, text};
use regex::Regex;
use serde_json::{Value, json};

use super::super::find::{Show, held, keep};
use super::super::rules::{
    DAY, State, display_name, ends, first_name, meeting_state, others_of, people_of, same_name, sentences, starts,
};
use crate::hub::rows::{live, meeting_title};
use crate::hub::tasks::moves::{date, day_words};
use crate::hub::tasks::parts::task_title;
use crate::time::at_time;

// This many tasks to approve stand on the page itself.
pub const ON_PAGE: usize = 3;
// The decisions that show before the fold.
pub const DECIDED: usize = 3;
// The sentences and lines of a summary that show before the fold.
pub const SUMMARY_LINES: usize = 8;
const PEOPLE: usize = 6;
const PEOPLE_DAYS: i64 = 90;
const ROOM_DAYS: i64 = 7;
// The meetings with tasks to approve that Meetings shows.
const APPROVE: usize = 2;
// The person a task was given to was not told.
pub const NOT_TOLD: &str = "not-told";

// A meeting of the calendar that has ended, with other people in it: it has the page of a meeting that is over.
pub fn is_over(m: &Row, now: i64) -> bool {
    !matches!(meeting_state(m, now), State::Upcoming | State::Live | State::Manual)
}

pub fn has_summary(m: &Row) -> bool {
    !text(m, "summary").trim().is_empty()
}

// A page behind the meeting's own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Part {
    FollowUp,
    Tasks,
    Transcript,
    Notes,
    Others,
    Links,
    Mine,
    // Before the meeting.
    Agenda,
}

impl Part {
    pub const ALL: [Part; 8] = [
        Part::FollowUp,
        Part::Tasks,
        Part::Transcript,
        Part::Notes,
        Part::Others,
        Part::Links,
        Part::Mine,
        Part::Agenda,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Part::FollowUp => "Follow-up",
            Part::Tasks => "Are these yours?",
            Part::Transcript => "Transcript",
            Part::Notes => "Notes",
            Part::Others => "What others do",
            Part::Links => "Links and pins",
            Part::Mine => "Your tasks",
            Part::Agenda => "Agenda",
        }
    }

    // Its name in Back, Forward and the bridge, as the phone's routes have it.
    pub fn code(self) -> &'static str {
        match self {
            Part::FollowUp => "follow-up",
            Part::Tasks => "tasks",
            Part::Transcript => "transcript",
            Part::Notes => "notes",
            Part::Others => "others",
            Part::Links => "links",
            Part::Mine => "mine",
            Part::Agenda => "agenda",
        }
    }

    pub fn of(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.code() == code)
    }
}

// A task you gave to somebody else.
pub fn is_given(r: &Row) -> bool {
    matches!(text(r, "status"), "open" | "done") && !text(r, "assignee").trim().is_empty()
}

// Yours since you added it.
pub fn is_mine(r: &Row) -> bool {
    matches!(text(r, "status"), "open" | "done") && text(r, "assignee").trim().is_empty()
}

// The words under the page, each with something behind it. `links` are the documents without the call. While there is no
// summary the notes are open on the page.
pub fn words(m: &Row, actions: &[Row], links: usize) -> Vec<Part> {
    let any = |f: fn(&Row) -> bool| actions.iter().any(f);
    let summed = has_summary(m);
    let recorded = summed && text(m, "transcript") != "notes";
    let others = !others_of(m).is_empty() || any(is_given) || any(|r| text(r, "status") == "dismissed");
    [
        (Part::FollowUp, summed),
        (Part::Transcript, recorded),
        (Part::Notes, summed),
        (Part::Others, others),
        (Part::Links, links > 0 || any(|r| text(r, "status") == "note")),
        (Part::Mine, any(is_mine)),
    ]
    .into_iter()
    .filter_map(|(part, on)| on.then_some(part))
    .collect()
}

// What the button over the tasks to approve says, and what a press does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Approve {
    // Opens their page.
    Look(usize),
    Add(usize),
    NoneMine,
}

impl Approve {
    // `own` is the page of the tasks alone, which shows them all.
    pub fn of(tasks: usize, ticked: usize, own: bool) -> Option<Self> {
        match (tasks, ticked) {
            (0, _) => None,
            (n, _) if n > ON_PAGE && !own => Some(Self::Look(n)),
            (_, 0) => Some(Self::NoneMine),
            (_, n) => Some(Self::Add(n)),
        }
    }

    pub fn label(&self) -> String {
        match self {
            Self::Look(n) => format!("Look at {n} tasks"),
            Self::Add(n) => format!("Add {n} to my tasks"),
            Self::NoneMine => "None are mine".into(),
        }
    }
}

// The muted line under a task to approve.
pub fn task_line(r: &Row, now: i64) -> Option<String> {
    let due = at_time(r.get("at")).map(|at| crate::format::capital(&day_words(at, now, " ")));
    let nobody = (text(r, "status") == "unassigned").then(|| "Nobody took it".to_string());
    let line: Vec<String> = due.into_iter().chain(nobody).collect();
    (!line.is_empty()).then(|| line.join(", "))
}

// What a look for the recording is for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Look {
    Recording,
    Notes,
    // Another kind of summary, by its name.
    Kind(&'static str),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Press {
    Again,
    Stop,
    UseNotes,
}

impl Press {
    pub fn label(self) -> &'static str {
        match self {
            Self::Again => "Look again",
            Self::Stop => "Stop",
            Self::UseNotes => "Use my notes",
        }
    }
}

// What stands in for the summary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Missing {
    pub line: String,
    pub failed: bool,
    // The first is the main one when it is `led`.
    pub presses: Vec<Press>,
    pub led: bool,
}

// Why a meeting that is over has no summary. `look` is the one that runs, `nothing` says the last one found nothing and
// `notes` that you wrote some.
pub fn missing(m: &Row, look: Option<&Look>, nothing: bool, notes: bool) -> Missing {
    let of = |line: String, failed: bool, mut presses: Vec<Press>, led: bool| {
        if !notes {
            presses.retain(|p| *p != Press::UseNotes);
        }
        let led = led && (failed || presses.contains(&Press::UseNotes));
        Missing {
            line,
            failed,
            presses,
            led,
        }
    };
    if let Some(look) = look {
        let line = match look {
            Look::Notes => "Making a summary from your notes",
            _ => "Looking for the recording",
        };
        return of(line.into(), false, vec![Press::Stop], false);
    }
    let why = text(m, "why").trim();
    let offer = || vec![Press::UseNotes, Press::Again];
    match text(m, "transcript") {
        "failed" => {
            let why = if why.is_empty() { "Something went wrong" } else { why };
            let line = format!("The summary could not be made: {why}");
            of(line, true, vec![Press::Again, Press::UseNotes], true)
        }
        "missing" => of(
            "Nobody recorded this meeting, so there is no summary.".into(),
            false,
            offer(),
            true,
        ),
        "done" | "notes" => of("This meeting has no summary.".into(), false, offer(), true),
        _ if !why.is_empty() => of(
            format!("{why}. Mekk looks again then."),
            false,
            vec![Press::Again],
            false,
        ),
        _ if nothing => of(
            "Mekk found no recording yet and keeps looking.".into(),
            false,
            offer(),
            true,
        ),
        _ => of(
            "Mekk is still looking for the recording.".into(),
            false,
            vec![Press::Again],
            false,
        ),
    }
}

// What the page says over the old summary while a new one is made.
pub fn remaking(look: &Look) -> String {
    match look {
        Look::Kind(kind) => format!("The summary is made again as {kind}"),
        Look::Recording | Look::Notes => "The summary is made again".into(),
    }
}

// Once a meeting is over the menu asks whether you were on the room's microphone, and for a week the page too.
pub fn room_left_open(m: &Row, now: i64) -> bool {
    m.get("room_me").is_none_or(Value::is_null)
        && !text(m, "room").trim().is_empty()
        && ends(m).or_else(|| starts(m)).unwrap_or(0) <= now
}

pub fn asks_room(m: &Row, now: i64) -> bool {
    room_left_open(m, now) && ends(m).or_else(|| starts(m)).unwrap_or(0) > now - ROOM_DAYS * DAY
}

// Somebody a task can go to, and whether they were in the meeting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Someone {
    pub name: String,
    pub there: bool,
}

fn guests(m: &Row, meetings: &[Row]) -> Vec<Someone> {
    let mut out: Vec<Someone> = Vec::new();
    for p in people_of(m) {
        let name = super::super::rules::name_of(meetings, &p);
        if !out.iter().any(|s| same_name(&s.name, &name)) {
            out.push(Someone { name, there: true });
        }
    }
    out
}

// The meeting's people, then those you had the most meetings with in the last 90 days.
pub fn who_first(m: &Row, meetings: &[Row], now: i64) -> Vec<Someone> {
    let mut out = guests(m, meetings);
    let mut met: Vec<(String, usize)> = Vec::new();
    let recent = |x: &&Row| starts(x).is_some_and(|s| s <= now && s > now - PEOPLE_DAYS * DAY);
    for p in live(meetings).filter(recent).flat_map(people_of) {
        match met.iter_mut().find(|(q, _)| same_name(&p, q)) {
            Some((q, n)) => {
                *n += 1;
                if q.contains('@') && !p.contains('@') {
                    *q = p;
                }
            }
            None => met.push((p, 1)),
        }
    }
    let mut met: Vec<(String, usize)> = met.into_iter().map(|(p, n)| (display_name(&p), n)).collect();
    met.retain(|(p, _)| !out.iter().any(|s| same_name(p, &s.name)));
    met.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase())));
    out.extend(met.into_iter().map(|(name, _)| Someone { name, there: false }));
    out.truncate(PEOPLE);
    out
}

// Everybody whose name has what was typed: the meeting's people, then those of all meetings and tasks by name.
pub fn who_named(typed: &str, m: &Row, meetings: &[Row], items: &[Row]) -> Vec<Someone> {
    let typed = typed.trim().to_lowercase();
    let given = live(items).map(|r| text(r, "assignee").trim().to_string());
    let all = live(meetings).flat_map(people_of).chain(given);
    let mut out = guests(m, meetings);
    let mut rest: Vec<Someone> = Vec::new();
    for p in all.filter(|p| !p.trim().is_empty()) {
        let name = display_name(&p);
        if !out.iter().chain(&rest).any(|s| same_name(&s.name, &name)) {
            rest.push(Someone { name, there: false });
        }
    }
    rest.sort_by_key(|s| s.name.to_lowercase());
    out.extend(rest);
    out.retain(|s| s.name.to_lowercase().contains(&typed));
    out
}

fn with_tag(r: &Row, tag: &str, on: bool) -> Value {
    let mut tags: Vec<&str> = text(r, "tags")
        .split(' ')
        .filter(|t| !t.is_empty() && *t != tag)
        .collect();
    if on {
        tags.push(tag);
    }
    if tags.is_empty() {
        Value::Null
    } else {
        json!(tags.join(" "))
    }
}

pub fn give_patch(r: &Row, who: &str) -> Value {
    json!({ "status": "open", "assignee": who, "tags": with_tag(r, NOT_TOLD, true) })
}

pub fn told_patch(r: &Row) -> Value {
    json!({ "tags": with_tag(r, NOT_TOLD, false) })
}

pub fn is_untold(r: &Row) -> bool {
    is_given(r) && text(r, "status") == "open" && text(r, "tags").split(' ').any(|t| t == NOT_TOLD)
}

// The task that was given last and whose new owner was not told.
pub fn untold(actions: &[Row]) -> Option<&Row> {
    actions
        .iter()
        .filter(|r| is_untold(r))
        .max_by_key(|r| num(r, "updated_at"))
}

pub fn untold_line(who: &str) -> String {
    format!("{} does this now, and was not told yet", first_name(&display_name(who)))
}

// The message for the person a task was given to.
pub fn message(r: &Row, m: &Row, now: i64) -> String {
    let who = first_name(&display_name(text(r, "assignee")));
    let day = starts(m).map_or_else(String::new, |s| format!(" on {}", date(s, now)));
    let due = at_time(r.get("at")).map_or_else(String::new, |at| format!(" It is due {}.", day_words(at, now, " ")));
    let title = task_title(r);
    let title = title.trim_end_matches('.');
    format!("Hi {who}, this came out of {}{day}: {title}.{due}", meeting_title(m))
}

// A block of a summary as it shows: its words without marks, what is bold, and its sentences to press.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Heading,
    Bullet,
    Text,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub kind: Kind,
    pub text: String,
    pub bold: Vec<Range<usize>>,
    pub sentences: Vec<Range<usize>>,
}

static BULLET: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^([-*\x{2022}]|\d+[.)])\s+").unwrap());
static HEADING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^#+\s+").unwrap());

// Takes the stars out. What stood between two pairs of them is bold.
fn unstarred(line: &str) -> (String, Vec<Range<usize>>) {
    let (mut out, mut bold) = (String::new(), Vec::new());
    let mut from = None;
    for (i, piece) in line.split("**").enumerate() {
        if i > 0 {
            match from.take() {
                Some(at) if at < out.len() => bold.push(at..out.len()),
                Some(_) => {}
                None => from = Some(out.len()),
            }
        }
        out.push_str(&piece.replace('*', ""));
    }
    (out, bold)
}

fn ranges(t: &str) -> Vec<Range<usize>> {
    let mut at = 0;
    let mut out = Vec::new();
    for s in sentences(t) {
        let s = s.trim();
        if let Some(i) = t[at..].find(s).filter(|_| !s.is_empty()) {
            out.push(at + i..at + i + s.len());
            at += i + s.len();
        }
    }
    out
}

pub fn blocks(summary: &str) -> Vec<Block> {
    let block = |line: &str| {
        let line = line.trim();
        let (kind, rest) = if let Some(m) = HEADING.find(line) {
            (Kind::Heading, &line[m.end()..])
        } else if let Some(m) = BULLET.find(line) {
            (Kind::Bullet, &line[m.end()..])
        } else {
            (Kind::Text, line)
        };
        let (text, bold) = unstarred(rest.trim());
        let sentences = if kind == Kind::Heading {
            Vec::new()
        } else {
            ranges(&text)
        };
        (!text.trim().is_empty()).then_some(Block {
            kind,
            text,
            bold,
            sentences,
        })
    };
    summary.lines().filter_map(block).collect()
}

// How many blocks show before the fold: those with the first eight sentences. None when all of them do.
pub fn fold_at(blocks: &[Block]) -> Option<usize> {
    let mut n = 0;
    let at = blocks.iter().position(|b| {
        n += b.sentences.len().max(1);
        n > SUMMARY_LINES
    })?;
    Some(at.max(1)).filter(|at| *at < blocks.len())
}

// The last two meetings with tasks to approve, newest first, and whether there are more.
pub fn to_approve(meetings: &[Row], items: &[Row], now: i64) -> (Vec<Row>, bool) {
    let mut all = keep(held(meetings, now), items, Show::Approve, now);
    let more = all.len() > APPROVE;
    all.truncate(APPROVE);
    (all, more)
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;
    use crate::hub::meetings::text::{follow_up_text, template_for};
    use crate::time::parse;

    fn list(v: &Value) -> impl Iterator<Item = &Value> {
        v.as_array().unwrap().iter()
    }

    fn row(v: &Value) -> Row {
        v.as_object().unwrap().clone()
    }

    fn rows(v: &Value) -> Vec<Row> {
        list(v).map(row).collect()
    }

    fn people(found: &[Someone]) -> Value {
        json!(found.iter().map(|s| json!([s.name, s.there])).collect::<Vec<_>>())
    }

    #[test]
    fn a_meeting_that_is_over_reads_as_on_the_phone() {
        let f: Value =
            serde_json::from_str(include_str!("../../../../../../shared/fixtures/after-meeting.json")).unwrap();
        let now = parse(f["now"].as_str().unwrap()).unwrap();
        let (all, items) = (rows(&f["meetings"]), rows(&f["items"]));
        let of = |id: &Value| all.iter().find(|m| m["id"] == *id).unwrap();
        for c in list(&f["states"]) {
            let m = row(&c["meeting"]);
            assert_eq!(meeting_state(&m, now).name(), c["state"], "{}", c["name"]);
            assert_eq!(is_over(&m, now), c["over"], "{}", c["name"]);
        }
        for c in list(&f["words"]) {
            let links = c["links"].as_u64().unwrap() as usize;
            let got = words(&row(&c["meeting"]), &rows(&c["actions"]), links);
            let got: Vec<&str> = got.into_iter().map(Part::label).collect();
            assert_eq!(json!(got), c["out"], "{}", c["name"]);
        }
        for c in list(&f["buttons"]) {
            let n = |k: &str| c[k].as_u64().unwrap() as usize;
            let got = Approve::of(n("tasks"), n("ticked"), c["own"] == json!(true));
            assert_eq!(json!(got.map(|b| b.label())), c["out"], "{c}");
        }
        for c in list(&f["lines"]) {
            assert_eq!(json!(task_line(&row(&c["task"]), now)), c["out"], "{c}");
        }
        for c in list(&f["missing"]) {
            let look = match c["look"].as_str() {
                Some("recording") => Some(Look::Recording),
                Some("notes") => Some(Look::Notes),
                _ => None,
            };
            let yes = |k: &str| c[k] == json!(true);
            let got = missing(&row(&c["meeting"]), look.as_ref(), yes("nothing"), yes("notes"));
            let presses: Vec<&str> = got.presses.iter().map(|p| p.label()).collect();
            assert_eq!(
                json!({ "line": got.line, "failed": got.failed, "presses": presses, "led": got.led }),
                c["out"],
                "{}",
                c["name"]
            );
        }
        for c in list(&f["room"]) {
            let m = row(&c["meeting"]);
            assert_eq!(
                json!([asks_room(&m, now), room_left_open(&m, now)]),
                c["out"],
                "{}",
                c["name"]
            );
        }
        for c in list(&f["first"]) {
            assert_eq!(people(&who_first(of(&c["meeting"]), &all, now)), c["out"]);
        }
        for c in list(&f["named"]) {
            let typed = c["typed"].as_str().unwrap();
            let got = who_named(typed, of(&c["meeting"]), &all, &items);
            assert_eq!(people(&got), c["out"], "{typed}");
        }
        for c in list(&f["given"]) {
            let mut task = row(&c["task"]);
            let give = give_patch(&task, c["who"].as_str().unwrap());
            task.extend(row(&give));
            assert_eq!(task["tags"], c["tags"]);
            assert!(is_untold(&task));
            assert_eq!(message(&task, &row(&c["meeting"]), now), c["message"]);
            assert_eq!(untold_line(text(&task, "assignee")), c["line"]);
            task.extend(row(&told_patch(&task)));
            assert_eq!(task["tags"], c["told"]);
            assert!(!is_untold(&task));
        }
        for c in list(&f["summaries"]) {
            let got = blocks(c["text"].as_str().unwrap());
            let cut = |b: &Block, r: &Range<usize>| b.text[r.clone()].to_string();
            let out: Vec<Value> = got
                .iter()
                .map(|b| {
                    let kind = match b.kind {
                        Kind::Heading => "heading",
                        Kind::Bullet => "bullet",
                        Kind::Text => "text",
                    };
                    let bold: Vec<String> = b.bold.iter().map(|r| cut(b, r)).collect();
                    let said: Vec<String> = b.sentences.iter().map(|r| cut(b, r)).collect();
                    json!({ "kind": kind, "text": b.text, "bold": bold, "sentences": said })
                })
                .collect();
            assert_eq!(json!(out), c["blocks"], "{}", c["name"]);
        }
        for c in list(&f["folds"]) {
            assert_eq!(json!(fold_at(&blocks(c["text"].as_str().unwrap()))), c["out"], "{c}");
        }
        for c in list(&f["followUps"]) {
            let got = follow_up_text(&row(&c["meeting"]), &rows(&c["actions"]));
            assert_eq!(got, c["out"], "{}", c["name"]);
        }
        for c in list(&f["kinds"]) {
            assert_eq!(
                template_for(&row(&c["meeting"]), &rows(&c["series"])),
                c["out"],
                "{}",
                c["name"]
            );
        }
        let (two, more) = to_approve(&all, &items, now);
        let ids: Vec<&str> = two.iter().map(|m| text(m, "id")).collect();
        assert_eq!(json!({ "ids": ids, "more": more }), f["approve"]);
    }
}
