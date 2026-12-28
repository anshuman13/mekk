// What the meetings decided, one group per meeting. An older decision knows the later one of its series that may have
// changed it, and what you answered about that.
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::prelude::*;
use gpui_kit::*;
use hubstore::sync::{Row, text};
use serde_json::json;

use super::after::DECIDED_KEY;
use super::find::{held, long_day};
use super::rules::{attends, decision_log, display_name, people_of, series_title, shares_guests};
use super::{Meetings, View};
use crate::hub::look;
use crate::hub::rows::{deleted, key, live, meeting_title};
use crate::hub::tasks::actions::Deed;
use crate::hub::tasks::search::parse_query;
use crate::hub::undo::Change;
use crate::hub::wiki::claims::{DecisionKey, decision_key, may_change, state, title_words};
use crate::hub::wiki::never_store::never_store;
use crate::hub::wiki::rules::{new_fact, new_page, next_sort, page_title, sections};
use crate::theme::menu::Entry;
use crate::theme::{Theme, tokens};
use crate::time::now_ms;
use tilework_gpui::{Button, Modal};

const CHANGED_W: Pixels = px(480.);

// How long the decision a meeting was opened at stays marked.
const MARKED: Duration = Duration::from_secs(2);

// The later decision that may have changed one, and its meeting by row key.
#[derive(Debug, Clone, PartialEq)]
pub struct Newer {
    pub meeting: String,
    pub text: String,
    pub at: i64,
}

pub struct Said {
    pub text: String,
    low: String,
    pub newer: Option<Newer>,
    // You said that a later one holds.
    pub replaced: bool,
}

// The decisions of one meeting.
pub struct Group {
    pub key: String,
    pub meeting: Row,
    pub title: String,
    pub at: i64,
    people: Vec<String>,
    series: String,
    // The title and the people in lower case: a word in them is in every decision of the meeting.
    hay: String,
    pub said: Vec<Said>,
}

fn series_key(title: &str) -> String {
    let series = series_title(title);
    if series.is_empty() {
        title.trim().to_lowercase()
    } else {
        series
    }
}

// What you answered about a decision that may have changed is kept as a brief, so that every device has it. Its text says
// which holds.
const SETTLED: &str = "settled";
pub const BOTH: &str = "both";
pub const LATER: &str = "later";

fn settled_id(meeting: &str, said: &str) -> String {
    format!("{SETTLED}:{meeting}:{}", said.trim().to_lowercase())
}

pub fn settle(g: &Group, said: &str, holds: &str, now: i64) -> Change {
    let id = settled_id(text(&g.meeting, "id"), said);
    let row = brief_row(id, text(&g.meeting, "profile"), now);
    Change::added("briefs", row, json!({ "kind": SETTLED, "text": holds, "deleted": 0 }))
}

// A row of briefs that holds something of yours.
pub(super) fn brief_row(id: String, profile: &str, now: i64) -> Row {
    crate::hub::undo::obj(json!({ "id": id, "profile": profile, "version": 0, "updated_at": now, "deleted": 0 }))
}

// The meetings that decided something, newest first. `briefs` has what you answered about their decisions.
pub fn groups(meetings: &[Row], briefs: &[Row]) -> Vec<Group> {
    let mut out: Vec<Group> = Vec::new();
    for d in decision_log(meetings) {
        let k = key(&d.meeting);
        let said = Said {
            low: d.text.to_lowercase(),
            text: d.text,
            newer: None,
            replaced: false,
        };
        match out.last_mut() {
            Some(g) if g.key == k => g.said.push(said),
            _ => {
                let title = meeting_title(&d.meeting);
                let people: Vec<String> = people_of(&d.meeting).iter().map(|p| display_name(p)).collect();
                out.push(Group {
                    key: k,
                    at: d.at,
                    series: series_key(text(&d.meeting, "title")),
                    hay: format!("{title} {}", people.join(" ")).to_lowercase(),
                    title,
                    people,
                    meeting: d.meeting,
                    said: vec![said],
                });
            }
        }
    }
    mark_changed(&mut out);
    settled(&mut out, briefs);
    out
}

fn settled(groups: &mut [Group], briefs: &[Row]) {
    let kept = live(briefs).filter(|b| text(b, "kind") == SETTLED);
    let holds: HashMap<(&str, &str), &str> = kept
        .map(|b| ((text(b, "profile"), text(b, "id")), text(b, "text")))
        .collect();
    if holds.is_empty() {
        return;
    }
    for g in groups {
        let (profile, id) = (text(&g.meeting, "profile"), text(&g.meeting, "id"));
        for s in g.said.iter_mut().filter(|s| s.newer.is_some()) {
            if let Some(holds) = holds.get(&(profile, settled_id(id, &s.text).as_str())) {
                s.newer = None;
                s.replaced = *holds == LATER;
            }
        }
    }
}

// Finds for each decision the newest later one of its series that the Library's drift rule would hold against it.
fn mark_changed(groups: &mut [Group]) {
    let mut series: HashMap<(String, String), Vec<usize>> = HashMap::new();
    for (i, g) in groups.iter().enumerate().filter(|(_, g)| !g.series.is_empty()) {
        let of = (text(&g.meeting, "profile").to_string(), g.series.clone());
        series.entry(of).or_default().push(i);
    }
    let keys: Vec<Vec<DecisionKey>> = groups
        .iter()
        .map(|g| g.said.iter().map(|s| decision_key(&s.text, &g.title)).collect())
        .collect();
    let mut found: Vec<(usize, usize, Newer)> = Vec::new();
    for ((_, name), members) in &series {
        let title = title_words(name);
        for (n, &old) in members.iter().enumerate() {
            for (j, own) in keys[old].iter().enumerate() {
                let newer = members[..n].iter().find_map(|&i| {
                    let (g, was) = (&groups[i], &groups[old]);
                    if g.at <= was.at {
                        return None;
                    }
                    let hit = keys[i].iter().position(|k| may_change(k, &own.words, &title))?;
                    shares_guests(&g.people, &was.people).then(|| Newer {
                        meeting: g.key.clone(),
                        text: g.said[hit].text.clone(),
                        at: g.at,
                    })
                });
                found.extend(newer.map(|newer| (old, j, newer)));
            }
        }
    }
    for (i, j, newer) in found {
        groups[i].said[j].newer = Some(newer);
    }
}

// A meeting by its place among the groups, with the places of its decisions that are shown.
pub type Kept = (usize, Vec<usize>);

// The groups that have a hit, by index, each with its decisions that show. A word can be in the decision, the meeting's
// title or a name.
pub fn narrow(groups: &[Group], query: &str) -> Vec<Kept> {
    let q = parse_query(query);
    let words: Vec<String> = q.words.into_iter().chain(q.tags).chain(q.people).collect();
    let mut out = Vec::new();
    for (i, g) in groups.iter().enumerate() {
        let rest: Vec<&String> = words.iter().filter(|w| !g.hay.contains(w.as_str())).collect();
        let hit = |j: &usize| rest.iter().all(|w| g.said[*j].low.contains(w.as_str()));
        let said: Vec<usize> = (0..g.said.len()).filter(hit).collect();
        if !said.is_empty() {
            out.push((i, said));
        }
    }
    out
}

// The decisions with every word in them or in their meeting's title, of meetings with every person: the group and the
// decision by index, newest first.
pub fn with_words(groups: &[Group], words: &[String], people: &[String]) -> Vec<(usize, usize)> {
    if words.is_empty() && people.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (i, g) in groups.iter().enumerate().filter(|(_, g)| attends(&g.meeting, people)) {
        let title = g.title.to_lowercase();
        let rest: Vec<&String> = words.iter().filter(|w| !title.contains(w.as_str())).collect();
        let hit = |j: &usize| rest.iter().all(|w| g.said[*j].low.contains(w.as_str()));
        out.extend((0..g.said.len()).filter(hit).map(|j| (i, j)));
    }
    out
}

// The decisions of these meetings: the group and the decision by index, newest meeting first.
pub fn decided_in(groups: &[Group], meetings: &[Row]) -> Vec<(usize, usize)> {
    let keys: HashSet<String> = meetings.iter().map(key).collect();
    let own = groups.iter().enumerate().filter(|(_, g)| keys.contains(&g.key));
    own.flat_map(|(i, g)| (0..g.said.len()).map(move |j| (i, j))).collect()
}

fn low_words(t: &str) -> Vec<String> {
    t.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}

// Proposes the decision as a claim on the Library page its text or its meeting names, the longest title first. Without
// one it proposes a page with the meeting's name too.
pub fn to_library(said: &str, m: &Row, pages: &[Row], now: i64) -> Deed {
    let (title, profile) = (meeting_title(m), text(m, "profile"));
    let hay = low_words(&format!("{title} {said}"));
    let kept = |p: &&Row| !deleted(p) && matches!(state(p), None | Some("live" | "proposed"));
    let named = pages
        .iter()
        .filter(|p| kept(p) && text(p, "profile") == profile)
        .filter_map(|p| {
            let words = low_words(text(p, "title"));
            let all = !words.is_empty() && words.iter().all(|w| hay.contains(w));
            all.then_some((words.len(), p))
        })
        .max_by_key(|(n, _)| *n);
    let mut changes = Vec::new();
    let (page, name) = if let Some((_, p)) = named {
        (text(p, "id").to_string(), page_title(p))
    } else {
        let id = uuid::Uuid::new_v4().to_string();
        let page = new_page(id.clone(), &title, next_sort(&sections(pages)), profile, now);
        changes.push(Change::added("pages", page, json!({ "state": "proposed" })));
        (id, title.clone())
    };
    let mut source = json!({ "kind": "meeting", "label": title });
    let url = text(m, "calendar_url");
    if url.starts_with("https://") {
        source["url"] = json!(url);
    }
    let fact = new_fact(uuid::Uuid::new_v4().to_string(), said, Some(&page), profile, now);
    let sources = json!([source]).to_string();
    changes.push(Change::added("facts", fact, json!({ "sources": sources })));
    Deed {
        said: format!("Proposed on {name}"),
        changes,
    }
}

// What was decided, for the pages that show it.
pub struct Log {
    pub groups: Vec<Group>,
}

impl Log {
    // The meetings of a stretch of time, by their place in `groups`.
    pub fn within(&self, from: i64, to: i64) -> Vec<usize> {
        let inside = |i: &usize| (from..to).contains(&self.groups[*i].at);
        (0..self.groups.len()).filter(inside).collect()
    }
}

pub(super) fn said_key(g: &Group, j: usize) -> String {
    format!("{}#{j}", g.key)
}

impl Meetings {
    pub(super) fn log(&self, cx: &App) -> Rc<Log> {
        let (hub, now) = (self.hub.read(cx), now_ms());
        self.log.get(hub.stamp(), || Log {
            groups: groups(&held(hub.rows("meetings"), now), hub.rows("briefs")),
        })
    }

    // Opens a meeting at one of its decisions, which is marked for a moment.
    pub fn open_decision(&mut self, k: String, said: String, window: &mut Window, cx: &mut Context<Self>) {
        self.go(View::Meeting(k), window, cx);
        // It may be behind the fold.
        self.opened.insert(DECIDED_KEY.into());
        self.page.ask_part();
        self.mark(said, cx);
    }

    // Marks a line of the open meeting for a moment.
    pub(super) fn mark(&mut self, line: String, cx: &mut Context<Self>) {
        let fade = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(MARKED).await;
            let _ = this.update(cx, |p, cx| {
                p.marked = None;
                cx.notify();
            });
        });
        self.marked = Some((line, fade));
    }

    pub(super) fn add_to_library(&mut self, said: &str, m: &Row, cx: &mut Context<Self>) {
        if let Some(kind) = never_store(said) {
            return self.say(format!("Not saved: it contains {kind}"), cx);
        }
        let deed = to_library(said, m, self.hub.read(cx).rows("pages"), now_ms());
        self.run(deed, cx);
    }

    pub(super) fn log_menu(&self, g: &Group, said: &str, cx: &Context<Self>) -> Rc<Vec<Entry>> {
        let (words, k) = (said.to_string(), g.key.clone());
        let copy = move |p: &mut Self, _: &mut Window, cx: &mut Context<Self>| p.copy(words.clone(), "Decision", cx);
        let open = move |p: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
            p.go(View::Meeting(k.clone()), window, cx);
        };
        let (words, m) = (said.to_string(), g.meeting.clone());
        let add = move |p: &mut Self, _: &mut Window, cx: &mut Context<Self>| p.add_to_library(&words, &m, cx);
        Rc::new(vec![
            self.entry("Copy", "copy", copy, cx),
            self.entry("Open meeting", "arrow-right", open, cx),
            self.entry("Put it in the Library", "book", add, cx),
        ])
    }

    // Over the page: a decision and the later one that may have changed it, with which of them holds.
    pub(super) fn changed_el(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (k, said) = self.changed.clone()?;
        let (c, log) = (Theme::of(cx).c, self.log(cx));
        let g = log.groups.iter().find(|g| g.key == k)?;
        let newer = g.said.iter().find(|s| s.text == said)?.newer.clone()?;
        let later = log.groups.iter().find(|g| g.key == newer.meeting)?;
        let one = |id: &'static str, of: &Group, words: &str| {
            let (to, line) = (of.key.clone(), words.to_string());
            look::tall(id, &c)
                .mx_0()
                .cursor_pointer()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .min_w_0()
                        .gap(tokens::SPACE_2)
                        .child(
                            div()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(c.fg_strong)
                                .child(words.to_string()),
                        )
                        .child(look::fact(
                            format!("{}, {}", of.title, long_day(of.at, now_ms())),
                            c.fg_muted,
                        )),
                )
                .on_click(cx.listener(move |p, _, window, cx| {
                    p.changed = None;
                    p.open_decision(to.clone(), line.clone(), window, cx);
                }))
        };
        let holds = |id: &'static str, label: &'static str, holds: &'static str| {
            let (k, said) = (k.clone(), said.clone());
            Button::new(id, label).on_click(cx.listener(move |p, _, _, cx| {
                p.changed = None;
                let log = p.log(cx);
                if let Some(g) = log.groups.iter().find(|g| g.key == k) {
                    let changes = vec![settle(g, &said, holds, now_ms())];
                    p.run(
                        Deed {
                            said: label.into(),
                            changes,
                        },
                        cx,
                    );
                }
            }))
        };
        let body = div()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_4)
            .child(one("changed-old", g, &said))
            .child(one("changed-new", later, &newer.text));
        let close = cx.listener(|p, _, _, cx| {
            p.changed = None;
            cx.notify();
        });
        Some(
            Modal::new("decision-changed", "This may have changed", close)
                .width(CHANGED_W)
                .focus(&self.focus)
                .child(body)
                .button(holds("changed-both", "Both hold", BOTH))
                .button(holds("changed-later", "The later one holds", LATER).primary())
                .into_any_element(),
        )
    }
}
