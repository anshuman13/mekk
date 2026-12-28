// The messages of the conversation with Mordin, as its table `thread` keeps them (docs/assistant.md). The phone has the same
// in ThreadLogic.kt and JobCard.kt.
use hubstore::sync::{Row, num, text};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::hub::rows::{deleted, key};
use crate::hub::undo::{Change, obj};
use crate::time::at_time;

const TITLE_MAX: usize = 60;
const HOUR: i64 = 3_600_000;
const FAILED: &str = "Mordin could not answer this";

#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    Question,
    // A task that was typed here.
    Task,
    Job,
    Routine,
    RoutineRun,
    Tell,
}

pub fn kind_of(r: &Row) -> Option<Kind> {
    Some(match text(r, "kind") {
        "question" => Kind::Question,
        "task" => Kind::Task,
        "job" => Kind::Job,
        "routine" => Kind::Routine,
        "routine_run" => Kind::RoutineRun,
        "tell" => Kind::Tell,
        // One this app does not know is left out.
        _ => return None,
    })
}

pub fn at_of(r: &Row) -> i64 {
    at_time(r.get("at")).unwrap_or_else(|| num(r, "updated_at"))
}

// What shows, the oldest first. A task that is gone takes its message along.
pub fn messages<'a>(rows: &'a [Row], items: &[Row], profile: Option<&str>) -> Vec<&'a Row> {
    let there = |r: &Row| {
        let id = text(r, "item_id");
        text(r, "kind") != "task" || items.iter().any(|i| text(i, "id") == id && !deleted(i))
    };
    let mut out: Vec<&Row> = rows
        .iter()
        .filter(|r| !deleted(r) && kind_of(r).is_some())
        .filter(|r| profile.is_none_or(|p| text(r, "profile") == p) && there(r))
        .collect();
    out.sort_by_key(|r| (at_of(r), key(r)));
    out
}

// What you and Mordin said to each other. What a routine found is only on his own page.
pub fn own(r: &Row) -> bool {
    kind_of(r) != Some(Kind::RoutineRun)
}

// The same of the last hour, and what still runs or waits for you.
pub fn lately(r: &Row, now: i64) -> bool {
    let waits = matches!(text(r, "state"), "asked" | "answering" | "waiting" | "proposed");
    own(r) && (now - at_of(r) < HOUR || waits)
}

// What stands under a question.
#[derive(Debug, PartialEq)]
pub enum Reply {
    Working(String),
    NotSent,
    // No account has room before then.
    Waits(i64),
    Answer(String),
    Failed(String),
    Stopped,
}

// `reached`: the last sync got through to the hub.
pub fn reply_of(r: &Row, reached: bool, now: i64) -> Reply {
    let sent = num(r, "dirty") == 0;
    match text(r, "state") {
        "asked" if !sent && !reached => Reply::NotSent,
        "asked" if !sent => Reply::Working("Sending…".into()),
        "asked" => match at_time(r.get("until")).filter(|t| *t > now) {
            Some(until) => Reply::Waits(until),
            None => Reply::Working("Thinking…".into()),
        },
        "answering" => {
            let step = text(r, "step");
            Reply::Working(
                if step.is_empty() || step.starts_with('{') {
                    "Thinking…"
                } else {
                    step
                }
                .into(),
            )
        }
        "stopped" => Reply::Stopped,
        "done" => Reply::Answer(text(r, "answer").to_owned()),
        _ => Reply::Failed(
            Some(text(r, "error"))
                .filter(|e| !e.is_empty())
                .unwrap_or(FAILED)
                .to_owned(),
        ),
    }
}

fn runs(r: &Row) -> bool {
    matches!(text(r, "state"), "asked" | "answering")
}

// Something runs, so the hub is asked for news every few seconds.
pub fn is_busy(rows: &[Row], now: i64) -> bool {
    let waits = |r: &Row| at_time(r.get("until")).is_some_and(|t| t > now);
    let mut all = rows.iter().filter(|r| !deleted(r));
    all.any(|r| matches!(text(r, "kind"), "question" | "job") && runs(r) && !waits(r))
}

// The question that Stop ends: the one being answered, else the first that waits.
pub fn running(rows: &[Row], reached: bool) -> Option<Row> {
    let open = rows
        .iter()
        .filter(|r| !deleted(r) && text(r, "kind") == "question" && runs(r) && (reached || num(r, "dirty") == 0));
    open.min_by_key(|r| (text(r, "state") != "answering", at_of(r)))
        .cloned()
}

// The job whose question the box answers: the one that asked last.
pub fn waiting_job(rows: &[Row]) -> Option<Row> {
    let waits = |r: &&Row| !deleted(r) && text(r, "kind") == "job" && text(r, "state") == "waiting";
    let asks = |r: &&Row| job_of(r).ask.is_some();
    rows.iter()
        .filter(waits)
        .filter(asks)
        .max_by_key(|r| num(r, "updated_at"))
        .cloned()
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Step {
    pub text: String,
    #[serde(default)]
    pub done: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct JobAsk {
    pub text: String,
    #[serde(default)]
    pub choices: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Session {
    pub prompt: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Job {
    pub title: Option<String>,
    pub steps: Vec<Step>,
    pub now: Option<String>,
    pub ask: Option<JobAsk>,
    pub session: Option<Session>,
}

pub fn job_of(r: &Row) -> Job {
    serde_json::from_str(text(r, "step")).unwrap_or_default()
}

pub fn job_title(r: &Row, job: &Job) -> String {
    let named = job.title.as_deref().map(str::trim).filter(|t| !t.is_empty());
    named.map_or_else(|| crate::format::clip(text(r, "text"), TITLE_MAX), str::to_owned)
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Proposal {
    pub name: String,
    pub when: Option<String>,
    pub schedule: String,
    pub tells: String,
}

pub fn proposal_of(r: &Row) -> Proposal {
    serde_json::from_str(text(r, "step")).unwrap_or_default()
}

#[derive(Debug, Clone, Deserialize)]
pub struct Source {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub url: Option<String>,
}

pub fn sources_of(r: &Row) -> Vec<Source> {
    serde_json::from_str(text(r, "sources")).unwrap_or_default()
}

fn added(id: &str, profile: &str, values: Value) -> Change {
    Change::added("thread", obj(json!({ "id": id, "profile": profile })), values)
}

// `about`: what was open in the window, as Mordin reads it.
pub fn question(words: &str, profile: &str, about: Option<String>, now: i64) -> Change {
    let id = uuid::Uuid::new_v4().to_string();
    added(
        &id,
        profile,
        json!({ "kind": "question", "text": words, "at": now, "state": "asked", "until": null, "about": about }),
    )
}

// The message over a typed task, with the id of the task.
pub fn task_said(task: &Row, typed: &str) -> Change {
    let (id, at) = (text(task, "id"), num(task, "updated_at"));
    added(
        id,
        text(task, "profile"),
        json!({ "kind": "task", "item_id": id, "text": typed, "at": at }),
    )
}

pub fn set(r: &Row, values: Value) -> Change {
    Change::new("thread", r, values)
}

pub fn again(r: &Row) -> Change {
    set(r, json!({ "state": "asked", "until": null }))
}

pub fn stop(r: &Row) -> Change {
    set(r, json!({ "state": "stopped" }))
}

pub fn answer(job: &Row, words: &str) -> Change {
    set(job, json!({ "answer": words.trim(), "state": "asked", "until": null }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(state: &str, dirty: i64) -> Row {
        obj(json!({ "id": "a", "profile": "work", "kind": "question", "state": state, "dirty": dirty, "at": 1 }))
    }

    #[test]
    fn a_question_without_a_connection_is_kept_and_does_not_run() {
        let kept = row("asked", 1);
        assert_eq!(reply_of(&kept, false, 0), Reply::NotSent);
        assert!(running(std::slice::from_ref(&kept), false).is_none());
        assert!(running(&[kept], true).is_some());
    }
}
