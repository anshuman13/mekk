// Finding a task on the Board: a field over the open tasks that have the words, with the done and the cancelled ones
// folded under them.
use std::rc::Rc;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::*;
use tilework_gpui::{Breadcrumbs, Button, GroupHeader};

use super::bar::{page, page_head};
use super::looks::Look;
use super::rules::{CANCELED, Card, FIRST_COLUMN, Found, column_label, find};
use super::task::one_line;
use super::view::{mark_of, thin};
use super::{Board, Down, Open, Up};
use crate::hub::lead::foot;
use crate::hub::long::LongList;
use crate::hub::memo::Memo;
use crate::theme::Colors;
use crate::theme::press::{edged, on, press};
use crate::theme::{Theme, kit, tokens};
use crate::time::now_ms;

pub(super) const LABEL: &str = "Find a task";
// The arrows and Enter also go from the field.
const CONTEXT: &str = "BoardFind";

pub fn bindings() -> Vec<KeyBinding> {
    vec![
        KeyBinding::new("down", Down, Some(CONTEXT)),
        KeyBinding::new("up", Up, Some(CONTEXT)),
        KeyBinding::new("enter", Open, Some(CONTEXT)),
    ]
}

// Mordin's Search with these words.
pub struct SearchAll(pub String);

impl EventEmitter<SearchAll> for Board {}

pub(super) struct Find {
    pub on: bool,
    pub field: Entity<InputState>,
    pub list: LongList,
    // The task the keys act on, by id.
    pub at: Option<String>,
    // Whether the done ones and the cancelled ones are open, once you pressed their row. They are when nothing over them
    // matches.
    done: Option<bool>,
    canceled: Option<bool>,
    found: Memo<(u64, String, i64), Found>,
    _sub: Subscription,
}

enum Line {
    Task(Box<Card>),
    // The done or the cancelled ones: whether they are open, and how many there are.
    Fold(&'static str, bool, usize),
    Month(String),
    End,
}

impl Find {
    pub fn new(window: &mut Window, cx: &mut Context<Board>) -> Self {
        let field = cx.new(|cx| InputState::new(window, cx).placeholder("Words from a task"));
        let sub = cx.subscribe(&field, |b, _, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::Change) {
                b.find.at = None;
                b.find.done = None;
                b.find.canceled = None;
                b.find.list.top();
                cx.notify();
            }
        });
        Self {
            on: false,
            field,
            list: LongList::default(),
            at: None,
            done: None,
            canceled: None,
            found: Memo::default(),
            _sub: sub,
        }
    }
}

impl Board {
    pub fn open_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_task(window, cx);
        self.close_project(window, cx);
        self.find.on = true;
        self.find.field.update(cx, |i, cx| i.focus(window, cx));
        cx.notify();
    }

    pub(super) fn close_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.find.on = false;
        self.focus.focus(window, cx);
        cx.notify();
    }

    pub(super) fn forget_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.find.on = false;
        self.find.at = None;
        self.find.done = None;
        self.find.canceled = None;
        self.find.list.top();
        self.find.field.update(cx, |i, cx| i.set_value("", window, cx));
    }

    pub(super) fn words(&self, cx: &App) -> String {
        one_line(&self.find.field.read(cx).value())
    }

    pub(super) fn found(&self, cx: &App) -> Rc<Found> {
        let (rev, minute) = self.hub.read(cx).stamp();
        let words = self.words(cx);
        self.find.found.get((rev, words.clone(), minute), || {
            find(&self.shown(cx).cards, &words, now_ms())
        })
    }

    fn done_open(&self, found: &Found) -> bool {
        self.find.done.unwrap_or(found.open.is_empty())
    }

    fn canceled_open(&self, found: &Found) -> bool {
        let alone = found.open.is_empty() && found.done.is_empty();
        self.find.canceled.unwrap_or(alone)
    }

    pub(super) fn hits(&self, cx: &App) -> Vec<Card> {
        let found = self.found(cx);
        let done = self.done_open(&found).then_some(&found.done);
        let done = done.into_iter().flatten().flat_map(|(_, cards)| cards);
        let canceled = self.canceled_open(&found).then_some(&found.canceled);
        let canceled = canceled.into_iter().flatten();
        found.open.iter().chain(done).chain(canceled).cloned().collect()
    }

    // Up from the first one goes back to the field.
    pub(super) fn step_find(&mut self, dy: i32, window: &mut Window, cx: &mut Context<Self>) {
        let hits = self.hits(cx);
        let at = self
            .find
            .at
            .as_ref()
            .and_then(|id| hits.iter().position(|c| c.id == *id));
        let to = match at {
            Some(i) => i.checked_add_signed(dy as isize),
            None => (dy > 0).then_some(0),
        };
        match to {
            Some(to) => {
                if let Some(card) = hits.get(to) {
                    self.find.at = Some(card.id.clone());
                }
                self.find.list.ask();
            }
            None => {
                self.find.at = None;
                self.find.field.update(cx, |i, cx| i.focus(window, cx));
            }
        }
        cx.notify();
    }

    // Enter opens the marked one, or the first.
    pub(super) fn enter_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let hits = self.hits(cx);
        let marked = hits.iter().find(|c| Some(&c.id) == self.find.at.as_ref());
        if let Some(id) = marked.or(hits.first()).map(|c| c.id.clone()) {
            self.open(&id, window, cx);
        }
    }

    // The typed words become a task at once, and its page opens when it is read.
    fn make_found(&mut self, cx: &mut Context<Self>) {
        let title = self.words(cx);
        if title.is_empty() || self.made.is_some() {
            return;
        }
        let (id, change) = self.new_card(&title, "", FIRST_COLUMN, None, cx);
        self.made = Some((id, None));
        self.say("Task added".into(), vec![change], cx);
    }

    pub(super) fn find_el(&self, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let path = Breadcrumbs::new("find-path")
            .step("Board", on(cx, |b, window, cx| b.close_find(window, cx)))
            .here(LABEL);
        let field = div()
            .flex_none()
            .p(tokens::SPACE_8)
            .debug_selector(|| "board-find".into())
            .child(kit::search(&self.find.field, &c));
        let page = page()
            .key_context(CONTEXT)
            .child(page_head(&c).child(path))
            .child(field);
        if self.words(cx).is_empty() {
            return page;
        }
        if self.hub.read(cx).reading() {
            let bars = kit::loading_lines("find-loading", 6);
            return page.child(div().px(tokens::SPACE_16).child(bars));
        }
        let found = self.found(cx);
        if *found == Found::default() {
            return page.child(self.nothing_el(&c, cx).px(tokens::SPACE_16));
        }
        let lines = Rc::new(self.find_lines(&found));
        let at = lines.iter().position(|l| match l {
            Line::Task(card) => Some(&card.id) == self.find.at.as_ref(),
            _ => false,
        });
        let names = lines.iter().map(|l| match l {
            Line::Task(card) => format!("task:{}", card.id),
            Line::Fold(col, ..) => (*col).to_owned(),
            Line::Month(name) => format!("month:{name}"),
            Line::End => "end".to_owned(),
        });
        self.find.list.set(names.map(|name| (name, None)).collect(), at);
        let list = self
            .find
            .list
            .view(cx.processor(move |b: &mut Self, at: usize, _, cx| b.find_line(&lines[at], cx).into_any_element()));
        page.child(
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .child(list)
                .child(thin("find-bar", self.find.list.bar(), &c)),
        )
    }

    fn find_lines(&self, found: &Found) -> Vec<Line> {
        let task = |card: &Card| Line::Task(Box::new(card.clone()));
        let mut lines: Vec<Line> = found.open.iter().map(task).collect();
        if !found.done.is_empty() {
            let open = self.done_open(found);
            let n = found.done.iter().map(|(_, cards)| cards.len()).sum();
            lines.push(Line::Fold("done", open, n));
            for (month, cards) in found.done.iter().filter(|_| open) {
                lines.push(Line::Month(month.clone()));
                lines.extend(cards.iter().map(task));
            }
        }
        if !found.canceled.is_empty() {
            let open = self.canceled_open(found);
            lines.push(Line::Fold(CANCELED, open, found.canceled.len()));
            lines.extend(found.canceled.iter().filter(|_| open).map(task));
        }
        lines.push(Line::End);
        lines
    }

    fn find_line(&self, line: &Line, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let row = match line {
            Line::Task(card) => {
                let here = self.find.at.as_ref() == Some(&card.id);
                self.line_el(card, &Look::default(), None, here, cx)
            }
            Line::Fold(col, open, n) => {
                let (col, open) = (*col, *open);
                let (icon, color) = mark_of(col, &c);
                let head = GroupHeader::new(format!("found-{col}"), column_label(col))
                    .mark(icon, color)
                    .count(*n)
                    .on_fold(
                        open,
                        cx.listener(move |b, _, _, cx| {
                            let fold = if col == CANCELED {
                                &mut b.find.canceled
                            } else {
                                &mut b.find.done
                            };
                            *fold = Some(!open);
                            cx.notify();
                        }),
                    );
                div().py(tokens::SPACE_2).child(head).into_any_element()
            }
            Line::Month(name) => div()
                .px(tokens::SPACE_12)
                .pt(tokens::SPACE_12)
                .pb(tokens::SPACE_4)
                .text_size(tokens::TEXT_META)
                .text_color(c.fg_muted)
                .child(name.clone())
                .into_any_element(),
            Line::End => div().h(tokens::SPACE_24).into_any_element(),
        };
        div().px(tokens::SPACE_8).child(row)
    }

    fn nothing_el(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let make = press(
            "find-make",
            "Make it a new task",
            Button::primary,
            false,
            cx,
            |b, _, cx| b.make_found(cx),
        );
        let all = press("find-all", "Search everything", edged, false, cx, |b, _, cx| {
            cx.emit(SearchAll(b.words(cx)));
        });
        div()
            .child(kit::empty_state(
                "search",
                "No task with those words",
                "You can make it a new one.",
                c,
            ))
            .child(foot([make, all]))
    }
}
