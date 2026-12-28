// The list of the Memory page: what waits for you, what every session is told and the folders, or what was forgotten. A
// search looks through all of them.
use gpui_kit::prelude::*;
use gpui_kit::*;
use hubstore::sync::{Row, num, text};
use tilework_gpui::Button;

use super::ask::{Ask, ever};
use super::groups::{Folder, name_of};
use super::rules::twins;
use super::write::Form;
use super::{Filter, Memory};
use crate::format::plural;
use crate::hub::look;
use crate::hub::pair::{pair, pick, search_row};
use crate::hub::rows::key;
use crate::hub::tasks::actions::profile_label;
use crate::theme::menu::{self, Entry};
use crate::theme::press::{on, press};
use crate::theme::{Theme, kit, tokens};

const WAITS: &str = "Waits for you";
const TOLD: &str = "Every session is told";
const FOLDERS: &str = "Folders";
const GONE: &str = "Forgotten";

const FILTERS: [Filter; 4] = [Filter::All, Filter::Work, Filter::Personal, Filter::Forgotten];

impl Filter {
    pub fn name(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Work => "Work",
            Self::Personal => "Personal",
            Self::Forgotten => GONE,
        }
    }
}

// One line of the list.
#[derive(Clone)]
enum Line {
    Head(&'static str),
    Row {
        id: String,
        words: String,
        end: Option<String>,
        pinned: bool,
    },
    // The folders are read, or could not be.
    Folders,
    None,
    End,
}

fn folder_id(path: &str) -> String {
    format!("folder:{path}")
}

fn asked(ask: &Ask) -> String {
    match ask {
        Ask::Suggested { fact, .. } | Ask::Old { fact, .. } => text(fact, "text").to_owned(),
        Ask::Disagree { new, old } => format!("{} / {}", text(new, "text"), text(old, "text")),
    }
}

impl Memory {
    fn searches(&self, cx: &App) -> bool {
        !self.query(cx).is_empty()
    }

    fn lines(&self, cx: &App) -> Vec<Line> {
        let g = self.shown(cx);
        let (searches, gone) = (self.searches(cx), self.filter == Filter::Forgotten);
        let words = self.query(cx).to_lowercase();
        let hit = |t: &str| {
            let t = t.to_lowercase();
            words.split_whitespace().all(|w| t.contains(w))
        };
        let twins = twins(&g.yours);
        let memory = |f: &Row| {
            let k = key(f);
            // Work and personal ones with the same words look alike without it.
            let end = twins.contains(&k).then(|| profile_label(text(f, "profile")).to_owned());
            Line::Row {
                end,
                words: text(f, "text").to_owned(),
                pinned: num(f, "pinned") > 0,
                id: k,
            }
        };
        let folder = |f: &Folder, all: &[Folder]| {
            let name = name_of(&f.path);
            let same = all.iter().filter(|o| name_of(&o.path) == name).count() > 1;
            let end = if same {
                f.path.clone()
            } else {
                plural(f.files.len(), "file")
            };
            Line::Row {
                id: folder_id(&f.path),
                words: name.to_owned(),
                end: Some(end),
                pinned: false,
            }
        };
        let mut out = Vec::new();
        let mut group = |on: bool, name: &'static str, rows: Vec<Line>| {
            if !on || rows.is_empty() {
                return;
            }
            out.push(Line::Head(name));
            if !self.folded.contains(name) {
                out.extend(rows);
            }
        };
        let waits = self.asks(cx);
        let waits = waits.iter().filter(|a| hit(&asked(a))).map(|a| Line::Row {
            id: a.id(),
            words: asked(a),
            end: None,
            pinned: false,
        });
        group(!gone, WAITS, waits.collect());
        group(!gone, TOLD, g.yours.iter().map(memory).collect());
        let folders = g.projects.iter().map(|f| folder(f, &g.projects)).collect();
        group(self.filter == Filter::All, FOLDERS, folders);
        group(gone || searches, GONE, g.retired.iter().map(memory).collect());
        if self.filter == Filter::All && (self.folders.error.is_some() || !self.folders.loaded) {
            out.push(Line::Folders);
        }
        if out.is_empty() {
            out.push(Line::None);
        }
        out.push(Line::End);
        out
    }

    // The keys of the rows ↑ and ↓ go through, from the top.
    pub fn order(&self, cx: &App) -> Vec<String> {
        let ids = self.lines(cx).into_iter().filter_map(|l| match l {
            Line::Row { id, .. } => Some(id),
            _ => None,
        });
        ids.collect()
    }

    fn filter_menu(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let me = cx.weak_entity();
        let entries = FILTERS.map(|f| {
            let me = me.clone();
            Entry::toggle(f.name(), self.filter == f, move |_, cx| {
                let _ = me.update(cx, |m, cx| {
                    m.filter = f;
                    m.list.top();
                    m.choose(None, cx);
                });
            })
        });
        menu::icon("memory-filter", "funnel-lines", "Filter", Vec::from(entries).into())
    }

    // The folders while there are none to show: still loading, or why they did not load.
    fn folders_el(&self, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let Some(why) = self.folders.error.clone() else {
            return div().child(kit::loading_lines("memory-folders", 2));
        };
        let retry = kit::button("memory-retry", "Retry", &c).on_click(cx.listener(|m, _, _, cx| m.load(cx)));
        crate::theme::failed(cx, why, Some(retry), &c)
    }

    fn head_line(&self, name: &'static str, cx: &mut Context<Self>) -> Div {
        crate::pane::group(
            "memory-group",
            name,
            None,
            !self.folded.contains(name),
            [],
            cx,
            move |m: &mut Self, cx| {
                if !m.folded.remove(name) {
                    m.folded.insert(name);
                }
                cx.notify();
            },
        )
        .pb(px(0.))
    }

    fn list_el(&self, cx: &mut Context<Self>) -> AnyElement {
        let lines = self.lines(cx);
        let shows = if self.answered.is_some() { None } else { self.shows(cx) };
        let keys: Vec<String> = lines
            .iter()
            .map(|l| match l {
                Line::Head(name) => (*name).to_owned(),
                Line::Row { id, .. } => id.clone(),
                Line::Folders => "folders".into(),
                Line::None => "none".into(),
                Line::End => "end".into(),
            })
            .collect();
        let cursor = shows.as_ref().and_then(|at| keys.iter().position(|k| k == at));
        self.list.set(keys.into_iter().map(|k| (k, None)).collect(), cursor);
        let row = move |m: &mut Self, i: usize, _: &mut Window, cx: &mut Context<Self>| {
            let c = Theme::of(cx).c;
            let el = match &lines[i] {
                Line::Head(name) => m.head_line(name, cx).when(i > 0, |d| d.pt(tokens::SPACE_12)),
                Line::Row { id, words, end, pinned } => {
                    let to = id.clone();
                    let el = pick(
                        SharedString::from(format!("memory-row-{id}")),
                        words.clone(),
                        end.clone(),
                        shows.as_ref() == Some(id),
                        &c,
                    )
                    .children(pinned.then(|| kit::icon("pinned", tokens::ICON, c.fg_strong)))
                    .on_click(cx.listener(move |m, _, window, cx| {
                        m.choose(Some(to.clone()), cx);
                        m.focus.focus(window, cx);
                    }));
                    div().child(el)
                }
                Line::Folders => div().px(tokens::SPACE_16).py(tokens::SPACE_12).child(m.folders_el(cx)),
                Line::None => div()
                    .p(tokens::SPACE_16)
                    .text_size(tokens::TEXT_SMALL)
                    .text_color(c.fg_muted)
                    .child(if m.searches(cx) {
                        "No memories with those words"
                    } else if m.filter == Filter::Forgotten {
                        "Nothing is forgotten"
                    } else {
                        "Nothing here"
                    }),
                Line::End => div().h(tokens::SPACE_24),
            };
            el.into_any_element()
        };
        self.list.view(cx.processor(row)).into_any_element()
    }

    pub(super) fn page_el(&self, cx: &mut Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        let hub = self.hub.read(cx);
        let reading = hub.reading();
        let first = !reading && !hub.unread() && !ever(self.facts(cx)) && self.folders.list.is_empty();
        if first && self.folders.loaded {
            let new = press(
                "memory-first",
                "Remember something",
                Button::primary,
                false,
                cx,
                |m: &mut Self, window, cx| {
                    m.start(Form::New, window, cx);
                },
            );
            return look::page()
                .child(look::head("lightbulb", "Memory", &c))
                .children(look::not_synced(&self.hub, "This list", &c, cx))
                .child(look::nothing(
                    "lightbulb",
                    "Nothing to remember yet",
                    "Tell every new session something once, such as: the shop is closed on Sundays.",
                    [new],
                    &c,
                ))
                .into_any_element();
        }
        let add = on(cx, |m: &mut Self, window, cx| m.start(Form::New, window, cx));
        let head = look::head("lightbulb", "Memory", &c)
            .child(look::quiet(
                "memory-find",
                "search",
                "Search",
                cx,
                |m: &mut Self, window, cx| {
                    if m.finding {
                        m.close_search(window, cx);
                    } else {
                        m.find(window, cx);
                    }
                },
            ))
            .child(self.filter_menu(cx))
            .child(
                div().debug_selector(|| "memory-add".into()).child(
                    tilework_gpui::IconButton::new("memory-add", "Remember something", "add")
                        .tip("Remember something")
                        .on_click(move |_, window, cx| add(window, cx)),
                ),
            );
        let search = self
            .finding
            .then(|| search_row("memory-find-close", &self.search, &c, cx, Self::close_search));
        let body = if reading {
            div()
                .p(tokens::SPACE_16)
                .child(kit::loading_lines("memory-loading", 6))
                .into_any_element()
        } else {
            self.list_el(cx)
        };
        let list = look::page()
            .child(head)
            .children(look::not_synced(&self.hub, "This list", &c, cx))
            .children(search)
            .child(div().flex_1().min_h_0().child(body));
        let pane = if reading {
            div().into_any_element()
        } else {
            self.pane_el(cx)
        };
        pair(list, pane, self.room, &c).into_any_element()
    }

    // What the last action did, with its Undo.
    pub fn note_el(&self, cx: &mut Context<Self>) -> Option<Div> {
        let c = Theme::of(cx).c;
        let close = cx.listener(|m, undo: &bool, _, cx| m.close_note(*undo, cx));
        self.note.el("memory-note", close, &c)
    }
}
