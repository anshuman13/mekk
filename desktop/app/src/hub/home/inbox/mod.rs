// Needs you: one list of everything that waits, and the chosen one beside it with its buttons. What was put off stands in
// a tab of its own. After an answer the page says what happened, with Undo and Next.
mod card;
mod needs;
mod pane;
mod reply;

use gpui_kit::prelude::*;
use gpui_kit::*;
use tilework_gpui::{Avatar, Button, Choices};

use super::{Home, StepOut};
use crate::hub::look::{self, bar_row, page, page_head};
use crate::hub::pebble::pebble;
use crate::hub::tasks::pages::day_name;
use crate::hub::undo::Back;
use crate::theme::menu::{self, Entry};
use crate::theme::press::{pill, press};
use crate::theme::{Colors, Theme, kit, tokens};
use crate::time::{clock, now_ms};
pub(super) use card::{Card, MORDIN, READY, chat_like};
pub use needs::is_slack_ask;
pub(super) use needs::{BRIEF, fault_words, is_ask, is_fault, need_of, plain, unsure};
pub(super) use pane::{Parts, TAKEN_CARE, foot};
use reply::Change;
pub(super) use reply::small;

const LIST_W: Pixels = px(400.);
const ROW_H: Pixels = px(55.);
const FACE: Pixels = px(32.);
const BADGE: Pixels = px(16.);
const DOT: Pixels = px(8.);
const LOADING: usize = 6;

pub(super) const CONTEXT: &str = "NeedsYou";

actions!(inbox, [NextNeed, PrevNeed]);

pub(super) fn bindings() -> [KeyBinding; 5] {
    let on = Some("NeedsYou && !Input");
    [
        KeyBinding::new("escape", StepOut, Some(CONTEXT)),
        KeyBinding::new("down", NextNeed, on),
        KeyBinding::new("up", PrevNeed, on),
        KeyBinding::new("j", NextNeed, on),
        KeyBinding::new("k", PrevNeed, on),
    ]
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Side {
    #[default]
    Both,
    Work,
    Personal,
}

impl Side {
    const EACH: [(Self, &'static str); 3] = [
        (Self::Both, "Work and personal"),
        (Self::Work, "Work"),
        (Self::Personal, "Personal"),
    ];

    fn takes(self, profile: &str) -> bool {
        match self {
            Self::Both => true,
            Self::Work => profile == "work",
            Self::Personal => profile == "personal",
        }
    }
}

// What was done with the one that shows, whose words stay until you go on.
pub struct Done {
    card: Card,
    pub said: String,
    back: Option<Back>,
    // The one that came after it.
    next: Option<String>,
}

#[derive(Default)]
pub struct Inbox {
    pub sel: Option<String>,
    pub later: bool,
    pub side: Side,
    pub done: Option<Done>,
    scroll: ScrollHandle,
    pub body: ScrollHandle,
    pub change: Change,
}

// "Comes back tomorrow at 08:00".
fn comes_back(at: i64, now: i64) -> String {
    let day = match day_name(at, now).as_str() {
        day @ ("Today" | "Tomorrow") => day.to_lowercase(),
        day => format!("on {day}"),
    };
    format!("Comes back {day} at {}", clock(at))
}

impl Home {
    // What the page shows: the one that was answered, else the chosen one, else the first.
    pub(super) fn chosen(&self, keys: &[String]) -> Option<String> {
        if let Some(done) = &self.inbox.done {
            return Some(done.card.key.clone());
        }
        let here = |k: &&String| keys.contains(k) || self.is_going(k) || self.batch_of(k).is_some();
        self.inbox.sel.as_ref().filter(here).or(keys.first()).cloned()
    }

    pub(super) fn choose(&mut self, k: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        self.stash_reply(cx);
        self.inbox.done = None;
        self.left.clear();
        if let Some(k) = &k {
            self.kept.seen.insert(k.clone(), now_ms());
            self.kept.save(now_ms());
        }
        self.inbox.sel = k;
        self.inbox.body.set_offset(Point::default());
        self.focus.focus(window, cx);
        cx.notify();
    }

    pub(super) fn step_need(&mut self, by: isize, window: &mut Window, cx: &mut Context<Self>) {
        let t = self.now(cx);
        let Some((keys, later)) = self.listed(&t, cx) else {
            return;
        };
        let keys: Vec<String> = if self.inbox.later {
            later.into_iter().map(|l| l.0).collect()
        } else {
            keys
        };
        let at = self.chosen(&keys).and_then(|k| keys.iter().position(|x| *x == k));
        let to = at.map_or(0, |at| at.saturating_add_signed(by).min(keys.len().saturating_sub(1)));
        if let Some(k) = keys.get(to).cloned() {
            self.choose(Some(k), window, cx);
        }
    }

    // The one after `k` in the list.
    pub(super) fn after_key(&self, k: &str, cx: &App) -> Option<String> {
        let (keys, _) = self.listed(&self.now(cx), cx)?;
        let at = keys.iter().position(|x| x == k);
        let next = at.map_or(0, |at| at + 1);
        keys.get(next).or_else(|| keys.iter().find(|x| *x != k)).cloned()
    }

    // The same for one that left the list when its reply went out.
    fn going_next(&self, k: &str, cx: &App) -> Option<String> {
        let sending = k.strip_prefix("task:").and_then(|row| self.sending(row));
        let next = sending.and_then(|s| s.next.clone());
        let (keys, _) = self.listed(&self.now(cx), cx)?;
        next.filter(|n| keys.contains(n)).or_else(|| self.after_key(k, cx))
    }

    // An answer is given: the page says so when it shows the one it was given to, else the window does.
    pub(super) fn say_done(&mut self, k: &str, said: String, back: Option<Back>, cx: &mut Context<Self>) {
        let shows = self.on_needs && self.inbox.done.is_none() && self.inbox.sel.as_deref() == Some(k);
        let t = self.now(cx);
        let card = shows.then(|| self.card(k, &t, cx)).flatten();
        let Some(card) = card else {
            cx.emit(super::Said { text: said, back });
            return cx.notify();
        };
        let next = self.going_next(&card.key, cx);
        self.inbox.done = Some(Done { card, said, back, next });
        cx.notify();
    }

    fn undo_done(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(done) = self.inbox.done.take() else { return };
        self.inbox.sel = Some(done.card.key);
        self.focus.focus(window, cx);
        // It may change this page, which is busy until the press is over.
        if let Some(back) = done.back {
            cx.defer(move |cx| back(cx));
        }
        cx.notify();
    }

    fn go_next(&mut self, next: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        self.choose(next, window, cx);
    }

    fn face_el(card: &Card, c: &Colors) -> Div {
        let badge = div()
            .absolute()
            .right(-tokens::SPACE_4)
            .bottom(-tokens::SPACE_4)
            .flex()
            .items_center()
            .justify_center()
            .size(BADGE)
            .rounded_full()
            .bg(c.surf_bg)
            .child(kit::icon(card.icon, tokens::SPACE_12, c.fg_muted));
        div()
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(FACE)
            .child(if card.who == MORDIN {
                pebble(FACE, c).into_any_element()
            } else {
                Avatar::new(card.who.clone()).into_any_element()
            })
            .child(badge)
    }

    fn need_row(&self, card: &Card, on: bool, later: Option<String>, c: &Colors, cx: &Context<Self>) -> AnyElement {
        let k = card.key.clone();
        let unread = later.is_none() && !self.kept.seen.contains_key(&k);
        let (strong, quiet) = if unread || on {
            (c.fg_strong, c.fg_muted)
        } else {
            (c.fg, c.fg_muted)
        };
        let over = c.background_row_hover;
        let (icon, tone) = match card.mark {
            Some("mark-question") => ("mark-question", c.fg_strong),
            Some(mark) => (mark, c.fg_muted),
            None if card.bad => (card.icon, c.err),
            None => (card.icon, c.fg_muted),
        };
        let name = card.title.clone();
        let first = div()
            .flex()
            .items_center()
            .gap(tokens::SPACE_6)
            .children(unread.then(|| div().flex_none().size(DOT).rounded_full().bg(c.primary)))
            .child(
                kit::cut(card.title.clone())
                    .flex_1()
                    .min_w_0()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(strong),
            )
            .child(kit::icon(icon, tokens::ICON, tone));
        let second = div()
            .flex()
            .items_center()
            .gap(tokens::SPACE_8)
            .text_size(tokens::TEXT_META)
            .text_color(quiet)
            .child(kit::cut(later.unwrap_or_else(|| card.line.clone())).flex_1().min_w_0())
            .child(div().flex_none().child(card.when.clone()));
        div()
            .id(ElementId::Name(format!("need-{k}").into()))
            .debug_selector(|| format!("need-{name}"))
            .role(Role::ListItem)
            .aria_label(name.clone())
            .aria_selected(on)
            .flex()
            .flex_none()
            .items_center()
            .gap(tokens::SPACE_12)
            .h(ROW_H)
            .px(tokens::SPACE_8)
            .rounded(tokens::R_CONTROL)
            .text_size(tokens::TEXT_SMALL)
            .cursor_pointer()
            .when(on, |d| d.bg(c.list_selected))
            .when(!on, |d| d.hover(move |d| d.bg(over)))
            .child(Self::face_el(card, c))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(tokens::SPACE_2)
                    .child(first)
                    .child(second),
            )
            .on_click(cx.listener(move |h, _, window, cx| h.choose(Some(k.clone()), window, cx)))
            .into_any_element()
    }

    fn side_menu(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let home = cx.weak_entity();
        let entries = Side::EACH.map(|(side, label)| {
            let home = home.clone();
            Entry::toggle(label, side == self.inbox.side, move |_, cx| {
                let _ = home.update(cx, |h, cx| {
                    h.inbox.side = side;
                    cx.notify();
                });
            })
        });
        menu::icon("needs-display", "sliders", "Display options", entries.into())
    }

    // The list at the left, and the one that shows beside it.
    pub(super) fn needs_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let (t, now) = (self.now(cx), now_ms());
        let listed = self.listed(&t, cx).filter(|_| !self.awaits_brief(&t, now, cx));
        let head = page_head(&c)
            .child(div().flex_1().child("Needs you"))
            .child(self.side_menu(cx));
        let home = cx.weak_entity();
        let tabs = Choices::pills(
            "needs-tabs",
            "Needs you",
            ["To answer", "Later"],
            Some(usize::from(self.inbox.later)),
        )
        .on_pick(move |i, window, cx| {
            let later = *i == 1;
            let _ = home.update(cx, |h, cx| {
                h.inbox.later = later;
                h.choose(None, window, cx);
            });
        });
        let list = page()
            .flex_none()
            .w(LIST_W.min(self.room * 0.45))
            .border_r_1()
            .border_color(c.border)
            .child(head)
            .children(look::not_synced(&self.hub, "This list", &c, cx))
            .child(bar_row().child(tabs));
        let ask = self.ask.clone();
        let frame = |list: Div, pane: AnyElement| {
            div().flex().size_full().child(list).child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .child(div().flex_1().min_h_0().child(pane))
                    .children(ask),
            )
        };
        let Some((keys, later)) = listed else {
            let bars = div()
                .px(tokens::SPACE_16)
                .child(kit::loading_lines("needs-loading", LOADING));
            return frame(list.child(bars), div().into_any_element());
        };
        let of_tab: Vec<(String, Option<String>)> = if self.inbox.later {
            let line = |(k, at): (String, i64)| (k, Some(comes_back(at, now)));
            later.into_iter().map(line).collect()
        } else {
            keys.iter().map(|k| (k.clone(), None)).collect()
        };
        let names: Vec<String> = of_tab.iter().map(|k| k.0.clone()).collect();
        let shows = self.chosen(&names);
        if self.inbox.sel != shows && self.inbox.done.is_none() {
            // The first one shows by itself.
            self.inbox.sel.clone_from(&shows);
        }
        let mut rows = Vec::new();
        for (k, line) in of_tab {
            if let Some(card) = self.card(&k, &t, cx) {
                rows.push(self.need_row(&card, shows.as_ref() == Some(&k), line, &c, cx));
            }
        }
        let none = rows.is_empty() && self.inbox.done.is_none() && shows.is_none();
        let list = list.child(
            div()
                .id("needs-list")
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .track_scroll(&self.inbox.scroll)
                .px(tokens::SPACE_8)
                .pb(tokens::SPACE_8)
                .children(rows),
        );
        let pane = if none {
            let line = if self.inbox.later {
                "What comes back later stands here"
            } else {
                "Nothing needs you now"
            };
            let back = self.trouble.back(now).unwrap_or_default().to_owned();
            look::nothing("inbox", line, back, [], &c)
                .size_full()
                .into_any_element()
        } else {
            self.pane(shows, &t, now, window, cx).into_any_element()
        };
        frame(list, pane)
    }

    // Under what was done: Next and Undo.
    fn done_el(
        &self,
        said: String,
        icon: (&'static str, Hsla),
        next: Option<String>,
        undo: bool,
        cx: &Context<Self>,
    ) -> Div {
        let c = Theme::of(cx).c;
        let line = div()
            .flex()
            .items_center()
            .gap(tokens::SPACE_8)
            .text_size(tokens::TEXT_META)
            .text_color(c.fg_muted)
            .child(kit::icon(icon.0, tokens::ICON, icon.1))
            .child(said);
        let next = next.map(|next| {
            press("needs-next", "Next", pill, false, cx, move |h, window, cx| {
                h.go_next(Some(next.clone()), window, cx);
            })
        });
        let undo = undo.then(|| {
            press("home-undo", "Undo", Button::quiet, false, cx, |h, window, cx| {
                if h.inbox.done.is_some() {
                    h.undo_done(window, cx);
                } else if let Some(k) = h.inbox.sel.clone() {
                    h.take_back(k.trim_start_matches("task:"), window, cx);
                }
            })
        });
        div()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_16)
            .pt(tokens::SPACE_24)
            .child(line)
            .child(div().flex().gap(tokens::SPACE_8).children(next).children(undo))
    }
}
