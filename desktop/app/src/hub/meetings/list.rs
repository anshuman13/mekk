// Which of the Meetings pages draws, and the header, row and group pieces of a person's page.
use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::*;
use hubstore::sync::{Row, text};

use super::after::rules::is_over;
use super::notes_page::is_notes;
use super::rules::{list_of, starts, time_span};
use super::{Meetings, SearchMeetings, View};
use crate::format::plural;
use crate::hub::long::card_row;
use crate::hub::look;
use crate::hub::rows::{key, meeting_title};
use crate::theme::Colors;
use crate::theme::menu::{self, Entry};
use crate::theme::{Theme, keys, kit, tokens};
use crate::time::{now_ms, week_day};

pub fn header(label: impl Into<String>, c: &Colors) -> Div {
    kit::section(label.into(), c)
}

pub fn line(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    meta: Option<String>,
    c: &Colors,
) -> Stateful<Div> {
    icon_line(id, None, label, meta, c)
}

// A line that starts with an icon.
pub fn icon_line(
    id: impl Into<ElementId>,
    icon: Option<&str>,
    label: impl Into<SharedString>,
    meta: Option<String>,
    c: &Colors,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(tokens::SPACE_12)
        .min_h(tokens::H_HEADER)
        .px(tokens::SPACE_8)
        .py(tokens::SPACE_4)
        .rounded(tokens::R_DIALOG)
        .children(icon.map(|i| kit::icon(i, tokens::ICON, c.fg_muted)))
        .child(div().flex_1().min_w_0().text_color(c.fg_strong).child(label.into()))
        .children(meta.filter(|m| !m.is_empty()).map(|m| kit::meta(m, c.fg_muted)))
}

pub fn muted(s: impl Into<SharedString>, c: &Colors) -> Div {
    div()
        .px(tokens::SPACE_8)
        .py(tokens::SPACE_4)
        .text_size(tokens::TEXT_SMALL)
        .text_color(c.fg_muted)
        .child(s.into())
}

pub fn back_bar(label: &'static str, cx: &mut Context<Meetings>) -> Div {
    let c = Theme::of(cx).c;
    div().flex().child(
        kit::action("meetings-back", label, "arrow-left", &c)
            .ml(-tokens::SPACE_8)
            .on_click(cx.listener(|p, _, window, cx| p.back(window, cx))),
    )
}

// Back over a page's title, for its held header.
pub fn titled(back: Div, title: Div) -> Div {
    div().flex().flex_col().gap(tokens::SPACE_8).child(back).child(title)
}

// A row's text in full over a muted line, for pages where the text is what one reads.
pub fn wrapped(said: impl Into<SharedString>, under: Option<String>, c: &Colors) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .child(div().text_color(c.fg_strong).child(said.into()))
        .children(under.filter(|u| !u.is_empty()).map(|u| {
            div()
                .text_size(tokens::TEXT_SMALL)
                .text_color(c.fg_muted)
                .truncate()
                .child(u)
        }))
}

// A row of a group's card, with the menu of what it is when it has one.
pub struct Part {
    row: kit::Stop,
    menu: Option<(String, Rc<Vec<Entry>>)>,
}

impl Part {
    pub fn plain(row: impl Into<kit::Stop>) -> Self {
        Self {
            row: row.into(),
            menu: None,
        }
    }

    // Its menu is on the right button alone, for a row that has its own end.
    pub fn right_click(id: &str, row: impl Into<kit::Stop>, entries: Rc<Vec<Entry>>) -> Self {
        Self {
            row: row.into(),
            menu: Some((id.to_string(), entries)),
        }
    }

    pub fn with_menu(id: &str, row: impl Into<kit::Stop>, entries: Rc<Vec<Entry>>) -> Self {
        let row = row
            .into()
            .group(kit::ROW_GROUP)
            .child(menu::button(id, entries.clone()));
        Self {
            row,
            menu: Some((id.to_string(), entries)),
        }
    }

    // As row `i` of the `n` rows in the card.
    pub fn draw(self, i: usize, n: usize, c: &Colors) -> AnyElement {
        let row = card_row(self.row.into_any_element(), i == 0, i + 1 == n, Some(kit::ROW_PAD), c);
        match self.menu {
            Some((id, entries)) => menu::on_right_click(&id, row, entries),
            None => row.into_any_element(),
        }
    }
}

// A label over a card of rows.
pub fn group(head: Div, rows: Vec<Part>, c: &Colors) -> Div {
    let n = rows.len();
    let rows = rows.into_iter().enumerate().map(|(i, r)| r.draw(i, n, c));
    kit::group(head, div().children(rows))
}

impl Meetings {
    pub(super) fn gone_page(&self, cx: &mut Context<Self>) -> Div {
        let gone = muted("This meeting is gone", &Theme::of(cx).c);
        let page = kit::page("meeting-gone", kit::body().child(gone));
        kit::held(back_bar(self.back_label(), cx), page)
    }

    // A row the arrows reach. On the list they move its cursor instead.
    pub(super) fn stop(&self, row: Stateful<Div>, cx: &App) -> kit::Stop {
        if self.view == View::List {
            row.into()
        } else {
            kit::stop(row, &Theme::of(cx).c, cx)
        }
    }

    // The first rows of a group on a page, with the line that shows the rest.
    pub(super) fn folded(&self, name: &'static str, mut rows: Vec<Part>, cx: &mut Context<Self>) -> Vec<Part> {
        let n = rows.len();
        if n > kit::FOLD && !self.opened.contains(name) {
            rows.truncate(kit::FOLD);
            rows.push(Part::plain(self.all_row(name, n, cx)));
        }
        rows
    }

    pub(super) fn all_row(&self, name: &str, n: usize, cx: &mut Context<Self>) -> kit::Stop {
        let c = Theme::of(cx).c;
        let row = kit::show_all(SharedString::from(format!("all-{name}")), n, &c).pl(kit::ROW_PAD);
        let name = name.to_string();
        self.stop(row, cx).on_click(cx.listener(move |p, _, _, cx| {
            p.opened.insert(name.clone());
            cx.notify();
        }))
    }

    // A meeting with its day and what came out of it.
    pub fn meeting_row(&self, m: &Row, cx: &mut Context<Self>) -> Part {
        let c = Theme::of(cx).c;
        let now = now_ms();
        let k = key(m);
        let decided = list_of(text(m, "decisions")).len();
        let under = [
            starts(m).map(|s| week_day(s, now)).unwrap_or_default(),
            if decided > 0 {
                plural(decided, "decision")
            } else {
                String::new()
            },
        ];
        let under: Vec<String> = under.into_iter().filter(|s| !s.is_empty()).collect();
        let open = m.clone();
        let row = self
            .stop(kit::row(SharedString::from(format!("meeting-{k}")), &c), cx)
            .child(kit::lines(meeting_title(m), Some(under.join(" \u{b7} ")), &c))
            .child(kit::end(time_span(m), c.fg_muted))
            .on_click(cx.listener(move |p, _, window, cx| p.open_meeting(&open, window, cx)));
        Part::with_menu(&format!("meeting-{k}"), row, self.meeting_menu(m, cx))
    }

    // The width the page has: a narrow one has the side column under the text.
    fn is_narrow(&self) -> bool {
        self.room < look::NARROW
    }
}

impl Render for Meetings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = Theme::of(cx).c;
        let narrow = self.is_narrow();
        let body = match self.view.clone() {
            View::List => self.tab_page(cx),
            View::Meeting(k) | View::Part(k, _) => match self.find(&k, cx) {
                Some(m) if is_notes(&m) => self.notes_page(m, narrow, cx).into_any_element(),
                Some(m) if self.over.contains(&k) || is_over(&m, now_ms()) => {
                    self.after_page(m, narrow, cx).into_any_element()
                }
                Some(m) => self.before_page(m, narrow, cx).into_any_element(),
                None => self.gone_page(cx).into_any_element(),
            },
            View::Person(name) => self.person_list(name, cx).into_any_element(),
        };
        let close = cx.listener(|p, undo: &bool, _, cx| p.close_note(*undo, cx));
        let note = self.note.el("meetings-note", close, &c);
        let paged = !matches!(self.view, View::List);
        let page = div().id(if paged { "meeting-page" } else { "meeting-list" });
        let page = if paged {
            keys::over(page, super::PAGE_CONTEXT, None).on_action(cx.listener(|p, _: &SearchMeetings, window, cx| {
                p.find_in_said(window, cx);
            }))
        } else {
            page.key_context(super::CONTEXT)
                .on_action(cx.listener(Self::next_row))
                .on_action(cx.listener(Self::prev_row))
                .on_action(cx.listener(Self::open_row))
                .on_action(cx.listener(|p, _: &SearchMeetings, window, cx| p.start_finding("", window, cx)))
        };
        let page = page
            .track_focus(&self.focus)
            .size_full()
            .on_action(cx.listener(Self::back_key))
            .child(body);
        div()
            .id("meetings")
            .relative()
            .size_full()
            .on_action(cx.listener(|p, _: &gpui_kit::component::input::Escape, window, cx| p.escape(window, cx)))
            .child(kit::noted(page, note))
            .children(self.narrow.dating.as_ref().map(|d| d.0.clone()))
            .children(self.change_el(cx))
            .children(self.changed_el(cx))
            .children(self.naming_el(cx))
            .children(self.deleting_el(cx))
            .children(self.writing_el(cx))
            .children(self.saying_el())
    }
}
