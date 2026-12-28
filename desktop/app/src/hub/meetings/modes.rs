// The blocks of lines that the parts of a person's page are made of, so one row draws them all, and the menu and the ring
// of a task.
use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::*;
use hubstore::sync::{Row, text};

use super::Meetings;
use super::list::{Part, group, header, icon_line};
use crate::hub::home::OpenTask;
use crate::hub::look;
use crate::hub::search::{self, Open};
use crate::hub::tasks::actions::{self, Shift};
use crate::hub::tasks::parts::task_title;
use crate::hub::wiki::index::ago;
use crate::hub::wiki::rules::page_of;
use crate::theme::Colors;
use crate::theme::menu::Entry;
use crate::theme::{Theme, kit};
use crate::time::{at_time, now_ms, when};

// What a click on a line does.
#[derive(Clone)]
pub enum To {
    Nothing,
    Task(Row),
    Claim(Row),
    Link(String),
}

pub struct Line {
    pub label: String,
    pub meta: String,
    icon: Option<&'static str>,
    flag: Option<&'static str>,
    pub to: To,
}

impl Line {
    pub fn new(label: impl Into<String>, meta: impl Into<String>, to: To) -> Self {
        Self {
            label: label.into(),
            meta: meta.into(),
            icon: None,
            flag: None,
            to,
        }
    }

    pub fn task(r: &Row, now: i64) -> Self {
        let due = at_time(r.get("at")).filter(|_| text(r, "status") == "open");
        Self::new(
            task_title(r),
            due.map_or(String::new(), |a| when(a, now)),
            To::Task(r.clone()),
        )
    }

    // A message of someone, with where it came from.
    pub fn ask(r: &Row) -> Self {
        let from = if text(r, "source") == "gmail" { "Gmail" } else { "Slack" };
        let mut l = Self::task(r, 0);
        l.meta = format!("{from} \u{b7} {}", ago(hubstore::sync::num(r, "updated_at")));
        l.flag = (text(r, "status") == "suggested").then_some("To review");
        l
    }

    pub fn claim(f: &Row, meta: impl Into<String>) -> Self {
        Self::new(text(f, "text"), meta, To::Claim(f.clone()))
    }
}

pub struct Block {
    pub label: String,
    pub lines: Vec<Line>,
}

impl Block {
    pub fn new(label: &str, lines: impl IntoIterator<Item = Line>) -> Self {
        Self {
            label: label.into(),
            lines: lines.into_iter().collect(),
        }
    }
}

impl Meetings {
    // How many of a block's lines show.
    pub(super) fn shown_of(&self, b: &Block) -> usize {
        if self.opened.contains(&b.label) {
            b.lines.len()
        } else {
            b.lines.len().min(kit::FOLD)
        }
    }

    pub(super) fn follow_line(&mut self, to: &To, _: &mut Window, cx: &mut Context<Self>) {
        match to {
            To::Nothing => {}
            To::Task(r) => cx.emit(OpenTask(r.clone())),
            To::Claim(f) => {
                let (kind, id) = match page_of(f) {
                    Some(page) => (search::rules::Kind::Wiki, page),
                    None => (search::rules::Kind::Memory, text(f, "id")),
                };
                cx.emit(Open {
                    kind,
                    profile: text(f, "profile").into(),
                    id: id.into(),
                    said: None,
                });
            }
            To::Link(url) => cx.open_url(url),
        }
    }

    pub(super) fn task_menu(&self, r: &Row, cx: &Context<Self>) -> Rc<Vec<Entry>> {
        let open = r.clone();
        let mut out = vec![self.entry(
            "Open",
            "arrow-right",
            move |_, _, cx| cx.emit(OpenTask(open.clone())),
            cx,
        )];
        let url = text(r, "source_url").to_string();
        if url.starts_with("https://") {
            let label = match text(r, "source") {
                "gmail" => "Open in Gmail",
                "slack" => "Open in Slack",
                _ => "Open link",
            };
            out.push(self.entry(label, "globe", move |_, _, cx| cx.open_url(&url), cx));
        }
        if text(r, "status") != "done" {
            let row = r.clone();
            let later = move |p: &mut Self, _: &mut Window, cx: &mut Context<Self>| {
                p.run(Shift::Tomorrow.deed(std::slice::from_ref(&row), now_ms()), cx);
            };
            out.push(self.entry("Move to tomorrow", "calendar", later, cx));
        }
        let row = r.clone();
        out.push(
            self.entry("Delete", "trash", move |p, _, cx| p.run(actions::remove(&row), cx), cx)
                .danger(),
        );
        Rc::new(out)
    }

    pub(super) fn done_check(&self, id: &str, r: &Row, c: &Colors, cx: &mut Context<Self>) -> Stateful<Div> {
        let done = text(r, "status") == "done";
        let row = r.clone();
        div()
            .id(SharedString::from(format!("done-{id}")))
            .flex_none()
            .cursor_pointer()
            .child(look::ring(done, c))
            .on_click(cx.listener(move |p, _, _, cx| {
                cx.stop_propagation();
                let deed = if done {
                    actions::reopen(&row)
                } else {
                    actions::done(&row, p.items(cx), now_ms())
                };
                p.run(deed, cx);
            }))
    }

    // One line: its text, note and flag, a task's check, and the menu of what it is.
    fn line_el(&self, id: &str, l: &Line, cx: &mut Context<Self>) -> (kit::Stop, Option<Rc<Vec<Entry>>>) {
        let c = Theme::of(cx).c;
        let to = l.to.clone();
        let row = icon_line(SharedString::from(id.to_string()), l.icon, l.label.clone(), None, &c)
            .px(kit::ROW_PAD)
            .rounded_none()
            .when(!l.meta.is_empty(), |d| {
                d.child(kit::meta(l.meta.clone(), c.fg_muted).max_w(px(320.)))
            })
            .children(l.flag.map(|f| kit::pill(f, c.warn)));

        let mut row = if matches!(l.to, To::Nothing) {
            row.into()
        } else {
            self.stop(row, cx)
                .cursor_pointer()
                .hover(|d| d.bg(c.card_hover))
                .on_click(cx.listener(move |p, _, window, cx| p.follow_line(&to, window, cx)))
        };
        let entries = match &l.to {
            To::Task(r) => {
                row = row.child(self.done_check(id, r, &c, cx));
                Some(self.task_menu(r, cx))
            }
            _ => None,
        };
        (row, entries)
    }

    fn line_part(&self, b: &Block, i: usize, cx: &mut Context<Self>) -> Part {
        let id = format!("{}:{i}", b.label);
        match self.line_el(&id, &b.lines[i], cx) {
            (row, Some(entries)) => Part::with_menu(&id, row, entries),
            (row, None) => Part::plain(row),
        }
    }

    // A block as a group of a person's page.
    pub(super) fn section_el(&self, b: &Block, cx: &mut Context<Self>) -> Option<Div> {
        if b.lines.is_empty() {
            return None;
        }
        let c = Theme::of(cx).c;
        let shown = self.shown_of(b);
        let mut rows: Vec<Part> = (0..shown).map(|i| self.line_part(b, i, cx)).collect();
        if shown < b.lines.len() {
            rows.push(Part::plain(self.all_row(&b.label, b.lines.len(), cx)));
        }
        Some(group(header(b.label.clone(), &c), rows, &c))
    }
}
