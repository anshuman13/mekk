// Finding a task on the Board: a field over the open tasks that have the words, with the done ones folded under them.
use std::rc::Rc;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::*;
use tilework_gpui::{Breadcrumbs, Button};

use super::first::TaskRow;
use super::rules::{Card, FIRST_COLUMN, Found, column_label, find, place_of};
use super::task::one_line;
use super::view::{thin, titled};
use super::{Board, Down, Open, Shown, Up};
use crate::hub::lead::{foot, part};
use crate::hub::long::{LongList, card_row, in_home};
use crate::hub::memo::Memo;
use crate::theme::Colors;
use crate::theme::press::{edged, on, press};
use crate::theme::{Theme, keys, kit, tokens};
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
    // Whether the done ones are open, once you pressed their row. They are when only they match.
    done: Option<bool>,
    found: Memo<(u64, String, i64), Found>,
    _sub: Subscription,
}

enum Line {
    Task(Box<Card>, bool, bool),
    Done(bool, bool),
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

    pub(super) fn hits(&self, cx: &App) -> Vec<Card> {
        let found = self.found(cx);
        let done = self.done_open(&found).then_some(&found.done);
        let done = done.into_iter().flatten().flat_map(|(_, cards)| cards);
        found.open.iter().chain(done).cloned().collect()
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

    fn under(shown: &Shown, card: &Card) -> Option<String> {
        let parent = card.parent.as_deref().and_then(|id| shown.card(id)).map(titled);
        Some(place_of(card, parent.as_deref())).filter(|t| !t.is_empty())
    }

    pub(super) fn find_el(&self, shown: &Rc<Shown>, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let path = Breadcrumbs::new("find-path")
            .step("Board", on(cx, |b, window, cx| b.close_find(window, cx)))
            .here(LABEL);
        let field = div()
            .debug_selector(|| "board-find".into())
            .child(kit::search(&self.find.field, &c));
        let page = div()
            .key_context(CONTEXT)
            .flex()
            .flex_col()
            .size_full()
            .child(kit::page_bar(&c).child(path))
            .child(in_home(field, tokens::SPACE_24).flex_none().pb(tokens::SPACE_16));
        if self.words(cx).is_empty() {
            return page;
        }
        if self.hub.read(cx).reading() {
            let bars = kit::loading_lines("find-loading", 6);
            return page.child(in_home(bars, px(0.)));
        }
        let found = self.found(cx);
        if found.open.is_empty() && found.done.is_empty() {
            return page.child(in_home(self.nothing_el(&c, cx), px(0.)));
        }
        let lines = Rc::new(self.find_lines(&found));
        let at = lines.iter().position(|l| match l {
            Line::Task(card, ..) => Some(&card.id) == self.find.at.as_ref(),
            _ => false,
        });
        let names = lines.iter().map(|l| match l {
            Line::Task(card, ..) => format!("task:{}", card.id),
            Line::Done(..) => "done".to_owned(),
            Line::Month(name) => format!("month:{name}"),
            Line::End => "end".to_owned(),
        });
        self.find.list.set(names.map(|name| (name, None)).collect(), at);
        let shown = shown.clone();
        let list =
            self.find.list.view(cx.processor(move |b: &mut Self, at: usize, _, cx| {
                b.find_line(&lines[at], &shown, cx).into_any_element()
            }));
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
        let mut lines = Vec::new();
        let (n, any) = (found.open.len(), !found.done.is_empty());
        for (i, card) in found.open.iter().enumerate() {
            lines.push(Line::Task(Box::new(card.clone()), i == 0, i + 1 == n && !any));
        }
        if any {
            let open = self.done_open(found);
            lines.push(Line::Done(open, n == 0));
            for (month, cards) in found.done.iter().filter(|_| open) {
                lines.push(Line::Month(month.clone()));
                let rows = cards.iter().enumerate();
                lines.extend(rows.map(|(i, c)| Line::Task(Box::new(c.clone()), i == 0, i + 1 == cards.len())));
            }
        }
        lines.push(Line::End);
        lines
    }

    fn find_line(&self, line: &Line, shown: &Shown, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let row = match line {
            Line::Task(card, first, last) => {
                let row = TaskRow {
                    name: "found",
                    card,
                    under: Self::under(shown, card),
                    // Those stand under their month.
                    end: (card.column != "done").then(|| column_label(card.column).to_owned()),
                    on: self.find.at.as_ref() == Some(&card.id),
                    ends: (*first, *last),
                };
                self.task_row(row, &c, cx)
            }
            Line::Done(open, first) => {
                let open = *open;
                done_row("found-done", open, (*first, true), &c, cx, move |b, _, cx| {
                    b.find.done = Some(!open);
                    cx.notify();
                })
            }
            Line::Month(name) => part(name.clone(), &c).pb(tokens::SPACE_8),
            Line::End => div().h(tokens::SPACE_48),
        };
        in_home(row, px(0.))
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

// The row that the done tasks are folded under.
pub(super) fn done_row(
    id: &'static str,
    open: bool,
    ends: (bool, bool),
    c: &Colors,
    cx: &mut Context<Board>,
    press: impl Fn(&mut Board, &mut Window, &mut Context<Board>) + 'static,
) -> Div {
    let arrow = if open { "chevron-down" } else { "chevron-right" };
    let row = keys::stop(kit::row(id, c), c, cx)
        .debug_selector(|| id.into())
        .child(kit::icon(arrow, tokens::ICON_ROW, c.fg_muted).flex_none())
        .child(kit::lines("Done", None, c))
        .on_click(cx.listener(move |b, _, window, cx| press(b, window, cx)));
    let row = kit::round_ends(row, ends.0, ends.1).into_any_element();
    card_row(row, ends.0, ends.1, Some(kit::ROW_PAD), c)
}
