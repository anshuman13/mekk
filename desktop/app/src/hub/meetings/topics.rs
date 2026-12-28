// The topics you follow over many meetings: words, each with what was said on it and how much of that is new.
use std::path::Path;

use hubstore::sync::{Row, num, text};
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::decisions::brief_row;
use super::rules::{Question, decision_log, open_questions, starts};
use crate::hub::rows::live;
use crate::hub::undo::Change;
use crate::hub::wiki::rules::{fact_time, has_all, query_words};
use crate::store::read_list;

pub const FILE: &str = "gpui-topics.json";
const TOPIC: &str = "topic";

// A topic as each Mac kept it before.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Old {
    name: String,
    seen: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Topic {
    pub name: String,
    // When you looked at it last.
    pub seen: i64,
    pub row: Row,
}

// The topics you follow, by name. Each is a brief on Mordin's Mac, so that both apps have it.
pub fn followed(briefs: &[Row]) -> Vec<Topic> {
    let mine = live(briefs).filter(|b| text(b, "kind") == TOPIC && !text(b, "text").trim().is_empty());
    let mut out: Vec<Topic> = mine
        .map(|b| Topic {
            name: text(b, "text").trim().to_string(),
            seen: num(b, "to_at"),
            row: b.clone(),
        })
        .collect();
    out.sort_by_key(|t| t.name.to_lowercase());
    out
}

// None when there is no word in it or it is followed already.
pub fn follow(typed: &str, briefs: &[Row], seen: i64, now: i64) -> Option<Change> {
    let name = typed.trim();
    let words = query_words(name).join(" ");
    if words.is_empty() || followed(briefs).iter().any(|t| query_words(&t.name).join(" ") == words) {
        return None;
    }
    let row = brief_row(format!("{TOPIC}:{words}"), "personal", now);
    let patch = json!({ "kind": TOPIC, "text": name, "to_at": seen, "deleted": 0 });
    Some(Change::added("briefs", row, patch))
}

// They move to Mordin's Mac once.
pub fn move_old(path: &Path, briefs: &[Row], now: i64) -> Vec<Change> {
    let old: Vec<Old> = read_list(path);
    old.iter()
        .filter_map(|t| follow(&t.name, briefs, t.seen, now))
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Meeting,
    Decision,
    Claim,
}

pub struct Event {
    pub kind: Kind,
    pub at: i64,
    // The meeting, or the claim.
    pub row: Row,
}

// The meetings, decisions and claims on a topic up to now, newest first.
pub fn timeline(topic: &str, meetings: &[Row], facts: &[Row], now: i64) -> Vec<Event> {
    let words = query_words(topic);
    let of_meetings = live(meetings)
        .filter(|m| has_all(&words, &["title", "notes", "summary", "decisions"].map(|k| text(m, k))))
        .map(|m| Event {
            kind: Kind::Meeting,
            at: starts(m).unwrap_or_else(|| num(m, "updated_at")),
            row: m.clone(),
        });
    let decided = decision_log(meetings)
        .into_iter()
        .filter(|d| has_all(&words, &[d.text.as_str()]))
        .map(|d| Event {
            kind: Kind::Decision,
            at: d.at,
            row: d.meeting,
        });
    let claimed = live(facts)
        .filter(|f| text(f, "superseded_by").is_empty() && has_all(&words, &[text(f, "text")]))
        .map(|f| Event {
            kind: Kind::Claim,
            at: fact_time(f),
            row: f.clone(),
        });
    let mut out: Vec<Event> = of_meetings
        .chain(decided)
        .chain(claimed)
        .filter(|e| e.at <= now)
        .collect();
    out.sort_by_key(|e| std::cmp::Reverse(e.at));
    out
}

// How much on each topic is newer than my last look at it.
pub fn fresh(topics: &[Topic], meetings: &[Row], facts: &[Row], now: i64) -> Vec<usize> {
    let new = |t: &Topic| {
        timeline(&t.name, meetings, facts, now)
            .iter()
            .filter(|e| e.at > t.seen)
            .count()
    };
    topics.iter().map(new).collect()
}

pub fn questions(topic: &str, meetings: &[Row], now: i64) -> Vec<Question> {
    let words = query_words(topic);
    let mut out = open_questions(meetings, now);
    out.retain(|q| has_all(&words, &[q.text.as_str(), text(&q.meeting, "title")]));
    out
}
