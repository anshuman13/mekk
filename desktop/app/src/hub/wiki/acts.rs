// What can be done to one fact, as the entries of its menu, and where it was said.
use gpui_kit::prelude::*;
use gpui_kit::*;
use hubstore::sync::{Row, num, text};

use super::claims::{chat_of, proposal_source, state};
use super::rules::{self, Source};
use super::{Form, Wiki};
use crate::hub::memory::OpenSession;
use crate::hub::rows::key;
use crate::theme::menu::Entry;
use crate::time::{day_word, now_ms};

// What No says, and the reason it is kept under.
pub const REASONS: [(&str, Option<&str>); 5] = [
    ("It is not true", Some("Wrong")),
    ("Not worth keeping", Some("Not useful")),
    ("It is already there", Some("Already known")),
    ("Too narrow", Some("Too narrow")),
    ("No reason", None),
];

pub fn entry(
    label: impl Into<SharedString>,
    icon: &'static str,
    cx: &Context<Wiki>,
    run: impl Fn(&mut Wiki, &mut Window, &mut Context<Wiki>) + 'static,
) -> Entry {
    let me = cx.entity().downgrade();
    Entry::new(label, icon, move |window, cx| {
        let _ = me.update(cx, |w, cx| run(w, window, cx));
    })
}

// Where a fact was said, as something to open.
pub enum Way {
    Url(String),
    Session(String),
}

impl Wiki {
    pub fn go_way(way: &Way, cx: &mut Context<Self>) {
        match way {
            Way::Url(url) => cx.open_url(url),
            Way::Session(id) => cx.emit(OpenSession(id.clone())),
        }
    }

    // `page` is the title of the fact's page, for the copied text.
    pub fn claim_acts(&self, f: &Row, page: &str, cx: &Context<Self>) -> Vec<Entry> {
        let retired = state(f) == Some("retired");
        let mut out = Vec::new();
        let row = f.clone();
        out.push(entry("Edit", "edit", cx, move |w, window, cx| {
            w.start(Form::Change(key(&row)), window, cx);
        }));
        let row = f.clone();
        if retired {
            out.push(entry("True again", "history", cx, move |w, _, cx| {
                w.act(cx, |d, cx| d.set_state(&row, false, cx));
            }));
        } else {
            let gone = f.clone();
            out.push(entry("Not true any more", "archive", cx, move |w, _, cx| {
                w.act(cx, |d, cx| d.set_state(&gone, true, cx));
            }));
            out.push(if rules::contest_of(f).is_some() {
                entry("Mark as settled", "check", cx, move |w, _, cx| {
                    w.act(cx, |d, cx| d.resolve(&row, cx));
                })
            } else {
                entry("I see it differently", "warning", cx, move |w, window, cx| {
                    w.start(Form::Change(key(&row)), window, cx);
                })
            });
            let row = f.clone();
            out.push(entry("Still true", "check", cx, move |w, _, cx| {
                w.act(cx, |d, cx| d.confirm(&row, cx));
            }));
        }
        let (row, title) = (f.clone(), page.to_string());
        out.push(
            entry("Copy with where it comes from", "copy", cx, move |w, _, cx| {
                w.cite(&row, &title, cx);
            })
            .apart(),
        );
        out.extend(self.ways(f, cx));
        out
    }

    // "Open where it was said", and with several places the name of each.
    pub fn ways(&self, f: &Row, cx: &Context<Self>) -> Vec<Entry> {
        let ways: Vec<(String, Way)> = said(f).into_iter().filter_map(|(s, w)| Some((s, w?))).collect();
        let one = ways.len() == 1;
        ways.into_iter()
            .map(|(label, way)| {
                let words = if one {
                    "Open where it was said".to_owned()
                } else {
                    format!("Open {label}")
                };
                let el = entry(words, "link-external", cx, move |_, _, cx| Self::go_way(&way, cx));
                if one { el.note(label) } else { el }
            })
            .collect()
    }
}

// Where a fact comes from: its sources, each with the way there when it has one. A chat without a name is left out.
pub fn said(f: &Row) -> Vec<(String, Option<Way>)> {
    let chat = chat_of(f).map(str::to_string);
    let mut sources = rules::sources_of(f);
    sources.retain(|s| !s.label.trim().is_empty());
    if sources.is_empty() {
        sources.extend(proposal_source(f).map(|from| Source {
            kind: String::new(),
            label: from.into(),
            url: None,
        }));
    }
    sources
        .into_iter()
        .map(|s| {
            let chat = chat.clone().filter(|_| s.kind == "chat").map(Way::Session);
            (s.label, s.url.map(Way::Url).or(chat))
        })
        .collect()
}

// "Christmas sales, today".
pub fn said_line(f: &Row) -> String {
    let from: Vec<String> = said(f).into_iter().map(|(label, _)| label).collect();
    let at = num(f, "at");
    let when = (at > 0).then(|| day_word(at, now_ms()));
    let parts = [from.join(", ")].into_iter().chain(when).filter(|p| !p.is_empty());
    crate::format::capital(&parts.collect::<Vec<_>>().join(", "))
}

pub fn why(f: &Row) -> &str {
    text(f, "why").trim()
}
