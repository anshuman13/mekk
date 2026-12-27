// The display options of the Board and of the Projects page: how the rows are grouped and ordered, and what they say.
use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::*;
use tilework_gpui::{Button, IconButton, Switch, popover};

use super::Board;
use super::bar::Open;
use super::looks::{Completed, Fact, Grouping, Look, Ordering};
use crate::theme::Colors;
use crate::theme::menu::{self, Entry};
use crate::theme::{Theme, kit, tokens};

const WIDTH: Pixels = px(301.);
const CHOICE_W: Pixels = px(117.);

type Change = Rc<dyn Fn(&mut Look)>;

// What changes the look of the Board.
pub(super) struct Turn<'a> {
    me: &'a WeakEntity<Board>,
    c: &'a Colors,
}

impl Board {
    pub(super) fn display_el(&self, body: fn(&Look, &Turn) -> Div, cx: &Context<Self>) -> impl IntoElement + use<> {
        let c = Theme::of(cx).c;
        let (look, me) = (self.look.clone(), cx.weak_entity());
        let button = IconButton::new("board-display", "Display options", "sliders").round();
        let menu = popover("board-display-menu", button, move |_, cx| {
            let c = Theme::of(cx).c;
            body(&look, &Turn { me: &me, c: &c })
        })
        .anchor(Anchor::TopRight)
        .open(self.opened == Some(Open::Display))
        .on_open_change(self.opens(Open::Display, cx))
        .w(WIDTH)
        .p_0();
        let changed = !self.projects.on && self.look.changed();
        let dot = changed.then(|| {
            div()
                .absolute()
                .top_0()
                .right_0()
                .size(tokens::SPACE_6)
                .rounded_full()
                .bg(c.primary)
        });
        div().relative().flex_none().child(menu).children(dot)
    }
}

impl Turn<'_> {
    fn act(&self, change: Change) -> impl Fn(&mut App) + 'static {
        let me = self.me.clone();
        move |cx| {
            let change = change.clone();
            let _ = me.update(cx, |b, cx| b.relook(|look| change(look), cx));
        }
    }

    // A name with a list to choose from.
    fn choose(
        &self,
        name: &'static str,
        now: &'static str,
        all: impl IntoIterator<Item = (&'static str, Change)>,
    ) -> Div {
        let entries = all.into_iter().map(|(label, change)| {
            let act = self.act(change);
            Entry::toggle(label, label == now, move |_, cx| act(cx))
        });
        div()
            .flex()
            .items_center()
            .justify_between()
            .h(tokens::H_LIST)
            .text_color(self.c.fg_muted)
            .child(name)
            .child(menu::choose(name, entries.collect()).wide(CHOICE_W))
    }

    fn switch(&self, label: &'static str, on: bool, change: Change) -> Div {
        let act = self.act(change);
        div()
            .flex()
            .flex_col()
            .justify_center()
            .h(tokens::H_LIST)
            .text_color(self.c.fg_muted)
            .child(Switch::new(label, label, on).quiet().on_change(move |_, _, cx| act(cx)))
    }

    // What the rows say, each to turn on or off.
    fn facts(&self, all: impl IntoIterator<Item = (&'static str, bool, Change)>) -> Div {
        let c = self.c;
        let chips = all.into_iter().map(|(label, on, change)| {
            let act = self.act(change);
            div()
                .id(label)
                .role(Role::CheckBox)
                .aria_label(label)
                .aria_toggled(on.into())
                .flex()
                .items_center()
                .h(tokens::H_TREE)
                .px(tokens::SPACE_8)
                .rounded_full()
                .border_1()
                .border_color(if on { transparent_black() } else { c.border_strong })
                .bg(if on { c.list_selected } else { c.card })
                .text_color(if on { c.fg_strong } else { c.fg_muted })
                .cursor_pointer()
                .child(label)
                .on_click(move |_, _, cx| act(cx))
        });
        div()
            .child(
                div()
                    .flex()
                    .items_center()
                    .h(tokens::H_LIST)
                    .text_color(c.fg_muted)
                    .child("Display properties"),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(tokens::SPACE_4)
                    .pb(tokens::SPACE_4)
                    .children(chips),
            )
    }

    fn part(&self) -> Div {
        div()
            .px(tokens::SPACE_16)
            .py(tokens::SPACE_8)
            .border_color(self.c.border)
    }

    fn shape(&self, look: &Look, label: &'static str, icon: &'static str, columns: bool) -> Stateful<Div> {
        let (c, on) = (self.c, look.columns == columns);
        let act = self.act(Rc::new(move |look| look.columns = columns));
        let color = if on { c.fg_strong } else { c.fg_muted };
        div()
            .id(label)
            .debug_selector(|| format!("display-{label}"))
            .role(Role::RadioButton)
            .aria_label(label)
            .aria_toggled(on.into())
            .flex()
            .flex_1()
            .items_center()
            .justify_center()
            .gap(tokens::SPACE_6)
            .h(tokens::H_CONTROL)
            .rounded_full()
            .border_1()
            .border_color(c.border_strong)
            .bg(if on { c.list_selected } else { c.card })
            .text_color(color)
            .cursor_pointer()
            .child(kit::icon(icon, tokens::ICON, color))
            .child(label)
            .on_click(move |_, _, cx| act(cx))
    }
}

fn body() -> Div {
    div()
        .flex()
        .flex_col()
        .text_size(tokens::TEXT_META)
        .font_weight(FontWeight::MEDIUM)
}

pub(super) fn display(look: &Look, turn: &Turn) -> Div {
    let c = turn.c;
    let shapes = div()
        .flex()
        .gap(tokens::SPACE_6)
        .px(tokens::SPACE_12)
        .pt(tokens::SPACE_16)
        .pb(tokens::SPACE_8)
        .child(turn.shape(look, "List", "rows", false))
        .child(turn.shape(look, "Board", "cards", true));
    let grouping = if look.columns {
        // The columns are the statuses.
        turn.choose(
            "Columns",
            Grouping::Status.label(),
            [(Grouping::Status.label(), Rc::new(|_: &mut Look| {}) as Change)],
        )
    } else {
        let all = Grouping::EACH.map(|g| (g.label(), Rc::new(move |look: &mut Look| look.grouping = g) as Change));
        turn.choose("Grouping", look.grouping.label(), all)
    };
    let orders = Ordering::EACH.map(|o| (o.label(), Rc::new(move |look: &mut Look| look.ordering = o) as Change));
    let done = Completed::EACH.map(|d| (d.label(), Rc::new(move |look: &mut Look| look.completed = d) as Change));
    let empty = if look.columns {
        "Show empty columns"
    } else {
        "Show empty groups"
    };
    let facts = Fact::EACH.map(|fact| {
        let on = look.shows(fact);
        let change = move |look: &mut Look| {
            if on {
                look.facts.retain(|f| *f != fact);
            } else {
                look.facts.push(fact);
            }
        };
        (fact.label(), on, Rc::new(change) as Change)
    });
    let reset = look.changed().then(|| {
        let act = turn.act(Rc::new(Look::reset));
        div()
            .flex()
            .justify_end()
            .px(tokens::SPACE_8)
            .py(tokens::SPACE_4)
            .border_t_1()
            .border_color(c.border)
            .child(
                Button::new("display-reset", "Reset")
                    .quiet()
                    .on_click(move |_, _, cx| act(cx)),
            )
    });
    body()
        .child(shapes)
        .child(
            turn.part()
                .border_b_1()
                .child(grouping)
                .child(turn.choose("Ordering", look.ordering.label(), orders)),
        )
        .child(
            turn.part()
                .border_b_1()
                .child(turn.choose("Completed tasks", look.completed.label(), done))
                .child(turn.switch(
                    "Show sub-tasks",
                    look.subtasks,
                    Rc::new(|look| look.subtasks = !look.subtasks),
                )),
        )
        .child(
            turn.part()
                .child(turn.switch(empty, look.empty, Rc::new(|look| look.empty = !look.empty)))
                .child(turn.facts(facts)),
        )
        .children(reset)
}

pub(super) fn display_projects(look: &Look, turn: &Turn) -> Div {
    let now = &look.listing;
    let pick = |on: bool, yes: &'static str, no: &'static str| if on { yes } else { no };
    let group = [false, true].map(|on| {
        let change = move |look: &mut Look| look.listing.grouped = on;
        (pick(on, "Status", "No grouping"), Rc::new(change) as Change)
    });
    let order = [false, true].map(|on| {
        let change = move |look: &mut Look| look.listing.by_name = on;
        (pick(on, "Name", "Manual"), Rc::new(change) as Change)
    });
    let done = [true, false].map(|on| {
        let change = move |look: &mut Look| look.listing.completed = on;
        (pick(on, "All", "None"), Rc::new(change) as Change)
    });
    let tasks = |look: &mut Look| look.listing.tasks = !look.listing.tasks;
    let status = |look: &mut Look| look.listing.status = !look.listing.status;
    let facts = [
        ("Tasks", now.tasks, Rc::new(tasks) as Change),
        ("Status", now.status, Rc::new(status) as Change),
    ];
    body()
        .child(
            turn.part()
                .pt(tokens::SPACE_12)
                .border_b_1()
                .child(turn.choose("Grouping", pick(now.grouped, "Status", "No grouping"), group))
                .child(turn.choose("Ordering", pick(now.by_name, "Name", "Manual"), order)),
        )
        .child(turn.part().border_b_1().child(turn.choose(
            "Completed projects",
            pick(now.completed, "All", "None"),
            done,
        )))
        .child(turn.part().child(turn.facts(facts)))
}
