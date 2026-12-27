// The Board as a list: the tasks in groups, one line each, as on the page of a project.
use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::*;
use tilework_gpui::{Button, GroupHeader, Prop};

use super::looks::{By, Fact, Group, Look};
use super::picked::Ask;
use super::rules::{Card, FIRST_COLUMN, NO_PROJECT, column_label};
use super::view::{mark_of, thin, titled};
use super::{Board, Shown};
use crate::hub::long::LongList;
use crate::theme::Colors;
use crate::theme::press::on;
use crate::theme::{Theme, kit, menu, tokens};
use crate::time::local;

pub(super) const LINE_H: Pixels = px(44.);
const DATE_W: Pixels = px(52.);
const TICK: Pixels = px(14.);

#[derive(Clone, Copy)]
enum Line {
    Head(usize),
    // Its group, its place there, and whether the row over it and the one under it are picked with it.
    Task(usize, usize, [bool; 2]),
    Hidden(usize),
    End,
}

// "Dec 22", or "Dec 2025" in another year.
pub(super) fn made_text(t: i64, now: i64) -> String {
    let day = local(t).date();
    let form = if day.year() == local(now).date().year() {
        "%b %-d"
    } else {
        "%b %Y"
    };
    day.strftime(form).to_string()
}

fn tick(on: bool, c: &Colors) -> Div {
    div()
        .flex()
        .items_center()
        .justify_center()
        .size(TICK)
        .rounded(tokens::R_ROW)
        .border_1()
        .border_color(if on { c.primary } else { c.fg_muted })
        .when(on, |d| {
            d.bg(c.primary)
                .child(kit::icon("check", tokens::ICON_SMALL, c.on_primary))
        })
}

impl Board {
    // The groups in `list`. `whole` is the Board with its own look; a project's page has every fact but the project.
    pub(super) fn groups_el(
        &self,
        groups: &Rc<Vec<Group>>,
        list: &LongList,
        look: &Rc<Look>,
        hidden: usize,
        cx: &mut Context<Self>,
    ) -> Div {
        let c = Theme::of(cx).c;
        let mut lines = Vec::new();
        for (g, group) in groups.iter().enumerate() {
            if group.by != By::Nothing {
                lines.push(Line::Head(g));
            }
            if look.folded.contains(&group.key()) {
                continue;
            }
            let on: Vec<bool> = group.cards.iter().map(|card| self.picked.has(&card.id)).collect();
            lines.extend(on.iter().enumerate().map(|(i, here)| {
                let beside = |at: Option<usize>| *here && at.and_then(|at| on.get(at)).copied().unwrap_or_default();
                Line::Task(g, i, [beside(i.checked_sub(1)), beside(Some(i + 1))])
            }));
        }
        if hidden > 0 {
            lines.push(Line::Hidden(hidden));
        }
        lines.push(Line::End);
        let keys = lines.iter().map(|line| match line {
            Line::Head(g) => groups[*g].key(),
            Line::Task(g, i, _) => format!("task:{}", groups[*g].cards[*i].id),
            Line::Hidden(_) => "hidden".to_owned(),
            Line::End => "end".to_owned(),
        });
        let at = lines.iter().position(
            |line| matches!(line, Line::Task(g, i, _) if Some(&groups[*g].cards[*i].id) == self.cursor.as_ref()),
        );
        list.set(keys.map(|key| (key, None)).collect(), at);
        let (groups, look) = (groups.clone(), look.clone());
        let rows = list.view(cx.processor(move |b: &mut Self, at: usize, _, cx| {
            let line = match lines[at] {
                Line::Head(g) => b.group_head(&groups[g], &look, cx),
                Line::Task(g, i, beside) => {
                    let card = &groups[g].cards[i];
                    let here = b.cursor.as_ref() == Some(&card.id);
                    b.line_el(card, &look, Some(beside), here, cx)
                }
                Line::Hidden(n) => b.hidden_el(n, cx),
                Line::End => div().h(tokens::SPACE_24).into_any_element(),
            };
            div().px(tokens::SPACE_8).child(line).into_any_element()
        }));
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .child(rows)
            .child(thin("board-list-bar", list.bar(), &c))
    }

    fn group_head(&self, group: &Group, look: &Look, cx: &mut Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        let key = group.key();
        let (label, icon, color) = match &group.by {
            By::Status(col) => {
                let (icon, color) = mark_of(col, &c);
                (column_label(col).to_owned(), icon, color)
            }
            By::Project(name) if name.is_empty() => (NO_PROJECT.to_owned(), "cube", c.fg_muted),
            By::Project(name) => (name.clone(), "cube", c.fg_muted),
            By::Nothing => return div().into_any_element(),
        };
        let (col, project) = match &group.by {
            By::Status(col) => (*col, None),
            By::Project(name) => (FIRST_COLUMN, Some(name.clone()).filter(|n| !n.is_empty())),
            By::Nothing => (FIRST_COLUMN, None),
        };
        let add = on(cx, move |b, window, cx| {
            let project = project.clone().or_else(|| b.shown(cx).new_in());
            b.new_task_in(col, project, window, cx);
        });
        let fold = on(cx, {
            let key = key.clone();
            move |b, _, cx| b.fold(&key, cx)
        });
        let mut head = GroupHeader::new(format!("board-{key}"), label)
            .mark(icon, color)
            .count(group.cards.len())
            .on_add("New task", move |_, window, cx| add(window, cx))
            .on_fold(!look.folded.contains(&key), move |_, window, cx| fold(window, cx));
        if matches!(group.by, By::Status("building" | "done")) {
            head = head.tinted();
        }
        div().pb(tokens::SPACE_2).child(head).into_any_element()
    }

    // The row of a task. `beside` says whether the row over it and the one under it are picked with it, and is none in a
    // list where no task is picked.
    pub(super) fn line_el(
        &self,
        card: &Card,
        look: &Look,
        beside: Option<[bool; 2]>,
        here: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let c = Theme::of(cx).c;
        let shown = self.shown(cx);
        let (picks, picked) = (beside.is_some(), self.picked.has(&card.id));
        let (id, title) = (card.id.clone(), titled(card));
        let named = title.clone();
        let (icon, color) = mark_of(card.column, &c);
        let parent = card.parent.as_deref().and_then(|p| shown.card(p)).map(titled);
        let ground = match (picked, here) {
            (true, true) => c.background_picked_hover,
            (true, false) => c.background_picked,
            (false, true) => c.background_row_hover,
            (false, false) => transparent_black(),
        };
        let over = if picked {
            c.background_picked_hover
        } else {
            c.background_row_hover
        };
        let select = div()
            .id(SharedString::from(format!("tick-{id}")))
            .debug_selector(|| format!("tick-{named}"))
            .flex()
            .flex_none()
            .items_center()
            .h_full()
            .cursor_pointer()
            .child(tick(picked, &c))
            .when(!picked, |d| {
                d.opacity(0.).group_hover(kit::ROW_GROUP, |d| d.opacity(1.))
            })
            .on_click(cx.listener({
                let id = id.clone();
                move |b, e: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    b.pick(&id, e.modifiers().shift, cx);
                }
            }));
        let status = look.shows(Fact::Status).then(|| {
            let id = id.clone();
            div()
                .id(SharedString::from(format!("status-{id}")))
                .flex_none()
                .child(kit::icon(icon, tokens::ICON, color))
                .on_click(cx.listener(move |b, _, _, cx| {
                    cx.stop_propagation();
                    b.ask_of(&id, Ask::Status, cx);
                }))
        });
        let name = div()
            .flex()
            .flex_1()
            .min_w_0()
            .gap(tokens::SPACE_6)
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(c.fg_strong)
                    .child(title),
            )
            .children(parent.map(|parent| {
                div()
                    .min_w_0()
                    .truncate()
                    .text_color(c.fg_muted)
                    .child(format!("› {parent}"))
            }));
        let made = look.shows(Fact::Created).then(|| {
            div()
                .flex_none()
                .min_w(DATE_W)
                .text_right()
                .text_size(tokens::TEXT_META)
                .text_color(c.fg_muted)
                .child(made_text(card.made, crate::time::now_ms()))
        });
        let [above, below] = beside.unwrap_or_default();
        let row = div()
            .id(SharedString::from(format!("line-{id}")))
            .debug_selector(|| format!("line-{named}"))
            .group(kit::ROW_GROUP)
            .role(Role::ListItem)
            .aria_label(named.clone())
            .aria_selected(picked)
            .flex()
            .items_center()
            .gap(tokens::SPACE_8)
            .h(LINE_H)
            .pl(tokens::SPACE_12)
            .pr(tokens::SPACE_16)
            .text_size(tokens::TEXT_SMALL)
            .rounded(tokens::R_CONTROL)
            .when(above, |d| d.rounded_t_none().border_t_1().border_color(c.border_picked))
            .when(below, |d| d.rounded_b_none())
            .bg(ground)
            .hover(move |d| d.bg(over))
            .children(picks.then_some(select))
            .children(status)
            .child(name)
            .children(self.facts_el(card, look, &shown, cx))
            .children(made)
            .on_click(cx.listener(move |b, e: &ClickEvent, window, cx| {
                let keys = e.modifiers();
                if picks && (keys.shift || keys.platform) {
                    b.pick(&id, keys.shift, cx);
                } else {
                    b.open(&id, window, cx);
                }
            }));
        menu::on_right_click(&card.id, row, Rc::new(self.card_menu(card, &c, cx)))
    }

    // The chips of a row or a card: how far its subtasks are, and its project.
    pub(super) fn facts_el(&self, card: &Card, look: &Look, shown: &Shown, cx: &Context<Self>) -> Vec<AnyElement> {
        let mut facts = Vec::new();
        let under = shown.under(&card.id);
        if look.shows(Fact::Subtasks) && under.total > 0 {
            let part = under.done as f32 / under.total as f32;
            let chip = Prop::new(
                SharedString::from(format!("under-{}", card.id)),
                format!("{}/{}", under.done, under.total),
            );
            facts.push(chip.done(part).into_any_element());
        }
        if let Some(project) = card.project.as_ref().filter(|_| look.shows(Fact::Project)) {
            let id = card.id.clone();
            let chip = Prop::new(SharedString::from(format!("in-{id}")), project.clone()).icon("cube");
            let ask = on(cx, move |b, _, cx| b.ask_of(&id, Ask::Project, cx));
            facts.push(
                chip.on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    ask(window, cx);
                })
                .into_any_element(),
            );
        }
        facts
    }

    // Under a filtered list: how many tasks it leaves out.
    fn hidden_el(&self, n: usize, cx: &Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        let clear = on(cx, |b, _, cx| b.relook(Look::clear, cx));
        let tasks = if n == 1 {
            "1 task".to_owned()
        } else {
            format!("{n} tasks")
        };
        div()
            .flex()
            .items_center()
            .justify_center()
            .gap(tokens::SPACE_4)
            .py(tokens::SPACE_24)
            .text_size(tokens::TEXT_SMALL)
            .text_color(c.fg_muted)
            .child(
                div()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(c.fg_strong)
                    .child(tasks),
            )
            .child("hidden by filters")
            .child(
                Button::new("board-unhide", "Clear Filters")
                    .quiet()
                    .on_click(move |_, window, cx| clear(window, cx)),
            )
            .into_any_element()
    }

    fn fold(&mut self, key: &str, cx: &mut Context<Self>) {
        let turn = |look: &mut Look| match look.folded.iter().position(|k| k == key) {
            Some(at) => {
                look.folded.remove(at);
            }
            None => look.folded.push(key.to_owned()),
        };
        if self.projects.open.is_some() {
            turn(Rc::make_mut(&mut self.projects.look));
            cx.notify();
        } else {
            self.relook(turn, cx);
        }
    }

    // The tasks of the list that shows, from the top.
    pub(super) fn listed(&self, cx: &App) -> Vec<String> {
        let shown = self.shown(cx);
        let folded = &self.look_now().folded;
        let open = shown.groups.iter().filter(|g| !folded.contains(&g.key()));
        open.flat_map(|g| &g.cards).map(|card| card.id.clone()).collect()
    }

    pub(super) fn step_list(&mut self, dy: i32, cx: &mut Context<Self>) {
        let ids = self.listed(cx);
        let at = self.cursor.as_ref().and_then(|at| ids.iter().position(|id| id == at));
        let to = match at {
            Some(at) => at.checked_add_signed(dy as isize),
            None => Some(0),
        };
        if let Some(id) = to.and_then(|to| ids.get(to)) {
            self.cursor = Some(id.clone());
        }
        if self.projects.open.is_some() {
            self.projects.ask();
        } else {
            self.list.ask();
        }
        cx.notify();
    }
}
