// The topics I track in meetings: words that narrow the list, with what was said on them over time. They are kept on this
// Mac, each with when I last looked, so its chip can count what is new.
use std::path::{Path, PathBuf};

use hubstore::sync::{Row, num, text};
use serde::{Deserialize, Serialize};

use super::rules::{Question, decision_log, open_questions, starts};
use crate::hub::rows::{live, meeting_title};
use crate::hub::wiki::rules::{fact_time, has_all, query_words};
use crate::store::{read_list, write_list};

const FILE: &str = "gpui-topics.json";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Topic {
    pub name: String,
    seen: i64,
}

pub struct Topics {
    path: PathBuf,
    pub list: Vec<Topic>,
    // Those that narrow the list now.
    pub on: Vec<String>,
}

impl Topics {
    pub fn open(dir: &Path) -> Self {
        let path = dir.join(FILE);
        Self {
            list: read_list(&path),
            path,
            on: Vec::new(),
        }
    }

    // Whether there was a word to track.
    pub fn add(&mut self, typed: &str, now: i64) -> bool {
        let name = query_words(typed).join(" ");
        if name.is_empty() {
            return false;
        }
        if !self.list.iter().any(|t| t.name == name) {
            self.list.push(Topic { name, seen: now });
            write_list(&self.path, &self.list);
        }
        true
    }

    pub fn remove(&mut self, name: &str) {
        self.list.retain(|t| t.name != name);
        self.on.retain(|t| t != name);
        write_list(&self.path, &self.list);
    }

    pub fn toggle(&mut self, name: &str, now: i64) {
        if self.on.iter().any(|t| t == name) {
            self.on.retain(|t| t != name);
            return;
        }
        self.on.push(name.to_string());
        if let Some(t) = self.list.iter_mut().find(|t| t.name == name) {
            t.seen = now;
            write_list(&self.path, &self.list);
        }
    }
}

// Whether a meeting is on one of the topics.
pub fn on_any(m: &Row, topics: &[String]) -> bool {
    let parts = ["title", "notes", "summary", "decisions"].map(|k| text(m, k));
    topics.iter().any(|t| has_all(&query_words(t), &parts))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Meeting,
    Decision,
    Claim,
}

pub struct Event {
    pub kind: Kind,
    pub text: String,
    pub at: i64,
    // The meeting, or the claim.
    pub row: Row,
}

// The meetings, decisions and claims on a topic up to now, newest first.
pub fn timeline(topic: &str, meetings: &[Row], facts: &[Row], now: i64) -> Vec<Event> {
    let words = query_words(topic);
    let of_meetings = live(meetings)
        .filter(|m| has_all(&words, &[text(m, "title"), text(m, "summary")]))
        .map(|m| Event {
            kind: Kind::Meeting,
            text: meeting_title(m),
            at: starts(m).unwrap_or_else(|| num(m, "updated_at")),
            row: m.clone(),
        });
    let decided = decision_log(meetings)
        .into_iter()
        .filter(|d| has_all(&words, &[d.text.as_str()]))
        .map(|d| Event {
            kind: Kind::Decision,
            text: d.text,
            at: d.at,
            row: d.meeting,
        });
    let claimed = live(facts)
        .filter(|f| text(f, "superseded_by").is_empty() && has_all(&words, &[text(f, "text")]))
        .map(|f| Event {
            kind: Kind::Claim,
            text: text(f, "text").to_string(),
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
