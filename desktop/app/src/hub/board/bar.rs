// The head of the Board and what stands under it: the views, the filters and how the tasks are shown.
use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::*;
use tilework_gpui::{Button, Choices, Filter, FilterBar, IconButton, SearchMenu};

use super::display::display;
use super::looks::{Look, Pass, Tab};
use super::rules::{COLUMNS, Card, FIRST_COLUMN, column_label, project_label};
use super::view::mark_of;
use super::{Board, Shown};
use crate::theme::Colors;
use crate::theme::menu::Entry;
use crate::theme::press::on;
use crate::theme::{Theme, kit, tokens};

pub(super) const HEAD_H: Pixels = px(44.);

// What stands open at the bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Open {
    Filter,
    Display,
}

type Of = fn(&mut Look) -> &mut Pass;

// The head of a page: where it is, and at the right what can be made there.
pub(super) fn page_head(c: &Colors) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(tokens::SPACE_6)
        .h(HEAD_H)
        .pl(tokens::SPACE_16)
        .pr(tokens::SPACE_8)
        .border_b_1()
        .border_color(c.border)
        .text_size(tokens::TEXT_SMALL)
        .font_weight(FontWeight::MEDIUM)
        .text_color(c.fg)
}

// A page under its head: `head`, a bar and what fills the rest.
pub(super) fn page() -> Div {
    div().relative().flex().flex_col().size_full()
}

pub(super) fn bar_row() -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(tokens::SPACE_6)
        .p(tokens::SPACE_8)
}

fn count_note(n: usize) -> String {
    match n {
        0 => String::new(),
        1 => "1 task".to_owned(),
        n => format!("{n} tasks"),
    }
}

impl Board {
    pub(super) fn relook(&mut self, change: impl FnOnce(&mut Look), cx: &mut Context<Self>) {
        let mut look = (*self.look).clone();
        change(&mut look);
        if look == *self.look {
            return;
        }
        self.look = Rc::new(look);
        self.keep_look();
        cx.notify();
    }

    pub(super) fn head_el(&self, cx: &Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let new = on(cx, |b, window, cx| b.new_task(FIRST_COLUMN, window, cx));
        page_head(&c)
            .child(kit::icon("stack", tokens::ICON, c.fg_muted))
            .child("Board")
            .child(div().flex_1())
            .child(
                Button::new("board-new", "New task")
                    .icon("add")
                    .quiet()
                    .round()
                    .on_click(move |_, window, cx| new(window, cx)),
            )
    }

    pub(super) fn bar_el(&self, shown: &Shown, cx: &Context<Self>) -> Div {
        let at = Tab::EACH.iter().position(|tab| *tab == self.look.tab);
        let me = cx.weak_entity();
        let tabs = Choices::pills("board-views", "Views", Tab::EACH.map(Tab::label), at).on_pick(move |i, _, cx| {
            let tab = Tab::EACH[*i];
            let _ = me.update(cx, |b, cx| {
                b.relook(|look| look.tab = tab, cx);
                b.to_start();
            });
        });
        bar_row()
            .child(tabs)
            .child(div().flex_1())
            .child(self.filter_menu(shown, cx))
            .child(self.display_el(display, cx))
    }

    pub(super) fn opens(&self, what: Open, cx: &Context<Self>) -> impl Fn(&bool, &mut Window, &mut App) + 'static {
        let me = cx.weak_entity();
        move |open, _, cx| {
            let _ = me.update(cx, |b, cx| {
                if *open {
                    b.opened = Some(what);
                } else if b.opened == Some(what) {
                    b.opened = None;
                }
                cx.notify();
            });
        }
    }

    // The statuses, each with how many tasks of this view have it.
    fn status_entries(&self, shown: &Shown, cx: &Context<Self>) -> Vec<Entry> {
        let c = Theme::of(cx).c;
        let entry = |col: &'static str| {
            let (icon, color) = mark_of(col, &c);
            let n = shown.cards.iter().filter(|card| card.column == col).count();
            self.value(column_label(col), col, |look| &mut look.status, &self.look.status, cx)
                .mark(icon, color)
                .note(count_note(n))
        };
        COLUMNS.map(entry).into()
    }

    fn project_entries(&self, shown: &Shown, cx: &Context<Self>) -> Vec<Entry> {
        let c = Theme::of(cx).c;
        let of = |card: &&Card, name: &str| card.project.as_deref().unwrap_or_default() == name;
        let names = [""].into_iter().chain(shown.projects.iter().map(String::as_str));
        names
            .map(|name| {
                let n = shown.cards.iter().filter(|card| of(card, name)).count();
                self.value(
                    project_label(name),
                    name,
                    |look| &mut look.projects,
                    &self.look.projects,
                    cx,
                )
                .mark("cube", c.fg_muted)
                .note(count_note(n))
            })
            .collect()
    }

    fn value(&self, label: &str, value: &str, of: Of, now: &Pass, cx: &Context<Self>) -> Entry {
        let (me, value) = (cx.weak_entity(), value.to_owned());
        Entry::toggle(label.to_owned(), now.values.contains(&value), move |_, cx| {
            let _ = me.update(cx, |b, cx| b.relook(|look| of(look).toggle(&value), cx));
        })
    }

    fn filter_entries(&self, shown: &Shown, cx: &Context<Self>) -> Vec<Entry> {
        let c = Theme::of(cx).c;
        vec![
            Entry::within("Status", self.status_entries(shown, cx)).mark("mark-half", c.fg_muted),
            Entry::within("Project", self.project_entries(shown, cx)).mark("cube", c.fg_muted),
        ]
    }

    fn filter_menu(&self, shown: &Shown, cx: &Context<Self>) -> impl IntoElement + use<> {
        let button = IconButton::new("board-filter", "Filter", "funnel-lines").round();
        SearchMenu::new("board-filter-menu", button, self.filter_entries(shown, cx))
            .nested()
            .placeholder("Add Filter...")
            .keys("f")
            .open(self.opened == Some(Open::Filter))
            .on_open_change(self.opens(Open::Filter, cx))
    }

    // The filters that are on, under the views.
    pub(super) fn filters_el(&self, shown: &Shown, cx: &Context<Self>) -> Option<Div> {
        if !self.look.filtered() {
            return None;
        }
        let part =
            |id: &'static str, name: &'static str, icon: &'static str, of: Of, now: &Pass, values: Vec<Entry>| {
                let how = |label: &'static str, not: bool| {
                    let me = cx.weak_entity();
                    Entry::toggle(label, now.not == not, move |_, cx| {
                        let _ = me.update(cx, |b, cx| b.relook(|look| of(look).not = not, cx));
                    })
                };
                let text = match now.values.as_slice() {
                    [one] if id == "status" => column_label(one).to_owned(),
                    [one] => project_label(one).to_owned(),
                    all => format!("{} {}", all.len(), if id == "status" { "statuses" } else { "projects" }),
                };
                let remove = on(cx, move |b, _, cx| b.relook(|look| *of(look) = Pass::default(), cx));
                Filter::new(id, name)
                    .icon(icon)
                    .how(now.how(), vec![how("is", false), how("is not", true)])
                    .values(text, values)
                    .on_remove(move |_, window, cx| remove(window, cx))
            };
        let look = &self.look;
        let mut bar = FilterBar::new("board-filters", "Filters").framed();
        if look.status.on() {
            let values = self.status_entries(shown, cx);
            bar = bar.filter(part(
                "status",
                "Status",
                "mark-half",
                |l| &mut l.status,
                &look.status,
                values,
            ));
        }
        if look.projects.on() {
            let values = self.project_entries(shown, cx);
            bar = bar.filter(part(
                "project",
                "Project",
                "cube",
                |l| &mut l.projects,
                &look.projects,
                values,
            ));
        }
        let clear = on(cx, |b, _, cx| b.relook(Look::clear, cx));
        let bar = bar
            .offer(self.filter_entries(shown, cx))
            .on_clear(move |_, window, cx| clear(window, cx));
        Some(div().flex_none().px(tokens::SPACE_8).pb(tokens::SPACE_8).child(bar))
    }
}
