// The tasks that wait for a yes, each with a tick, and the buttons for all of them.
use gpui_kit::prelude::*;
use gpui_kit::*;
use hubstore::sync::Row;

use super::super::Meetings;
use super::super::deeds;
use super::super::rules::{actions_of, to_review};
use super::rules::task_line;
use crate::format::plural;
use crate::hub::look;
use crate::hub::rows::key;
use crate::hub::tasks::actions::Deed;
use crate::hub::tasks::parts::task_title;
use crate::theme::press::{filled, pill, press};
use crate::theme::{Theme, kit, menu, tokens};
use crate::time::now_ms;

const YOURS: &str = "Are these yours?";

impl Meetings {
    pub(super) fn tasks_of(&self, m: &Row, cx: &App) -> Vec<Row> {
        to_review(&actions_of(self.items(cx), m))
    }

    pub(super) fn ticked(&self, m: &Row, cx: &App) -> Vec<Row> {
        let off = self.after.off.get(&key(m));
        let on = |r: &Row| !off.is_some_and(|off| off.contains(&key(r)));
        self.tasks_of(m, cx).into_iter().filter(on).collect()
    }

    fn tick(&mut self, m: &str, task: &str, cx: &mut Context<Self>) {
        let off = self.after.off.entry(m.to_string()).or_default();
        if !off.remove(task) {
            off.insert(task.to_string());
        }
        cx.notify();
    }

    fn approve_row(&self, r: &Row, m: &Row, on: bool, cx: &mut Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        let (k, of) = (key(r), key(m));
        let id = format!("approve-{k}");
        let name = id.clone();
        let (tick_k, tick_of) = (k.clone(), of.clone());
        let tick = div()
            .id(SharedString::from(format!("tick-{k}")))
            .debug_selector(|| format!("tick-{k}"))
            .role(Role::CheckBox)
            .aria_label(task_title(r))
            .flex_none()
            .p(tokens::SPACE_6)
            .m(-tokens::SPACE_6)
            .cursor_pointer()
            .child(kit::pick_mark(on, true, &c))
            .on_click(cx.listener(move |p, _, _, cx| {
                cx.stop_propagation();
                p.tick(&tick_of, &tick_k, cx);
            }));
        let row = r.clone();
        let due = task_line(r, now_ms()).unwrap_or_else(|| "No date".into());
        let line = look::tall(SharedString::from(id), &c)
            .debug_selector(|| name)
            .cursor_pointer()
            .child(tick)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(c.fg_strong)
                    .child(task_title(r)),
            )
            .child(look::fact(due, c.fg_muted));
        let line = kit::stop(line, &c, cx)
            // Space ticks the row and Enter opens it.
            .capture_key_down(cx.listener(move |p, e: &KeyDownEvent, _, cx| {
                if e.keystroke.key == "space" && !e.keystroke.modifiers.modified() {
                    cx.stop_propagation();
                    if !e.is_held {
                        p.tick(&of, &k, cx);
                    }
                }
            }))
            .on_click(cx.listener(move |p, _, window, cx| p.change_task(&row, window, cx)));
        menu::on_right_click(&format!("approve-menu-{}", key(r)), line, self.action_menu(r, m, cx))
    }

    // The tasks that wait for a yes, with one button for those with a tick and one for none of them.
    pub(super) fn approve_el(&self, m: &Row, cx: &mut Context<Self>) -> Option<Div> {
        let tasks = self.tasks_of(m, cx);
        if tasks.is_empty() {
            return None;
        }
        let ticked: Vec<String> = self.ticked(m, cx).iter().map(key).collect();
        let mut rows = Vec::new();
        for r in &tasks {
            rows.push(self.approve_row(r, m, ticked.contains(&key(r)), cx));
        }
        let (yes, no) = (m.clone(), m.clone());
        let add = press(
            "approve",
            "Add these to my tasks",
            filled,
            ticked.is_empty(),
            cx,
            move |p: &mut Self, _, cx| p.approve(&yes, true, cx),
        );
        let none = press(
            "approve-none",
            "None are mine",
            pill,
            false,
            cx,
            move |p: &mut Self, _, cx| {
                p.approve(&no, false, cx);
            },
        );
        let buttons = div()
            .flex()
            .gap(tokens::SPACE_8)
            .pt(tokens::SPACE_12)
            .child(add)
            .child(none);
        let open = !self.turned.contains(YOURS);
        let rows = self.sect_all(YOURS, rows, cx)?;
        Some(rows.children(open.then_some(buttons)))
    }

    fn approve(&mut self, m: &Row, mine: bool, cx: &mut Context<Self>) {
        let deed = if mine {
            let rows = self.ticked(m, cx);
            all_of(&rows, format!("{} added", plural(rows.len(), "task")), deeds::accept)
        } else {
            all_of(&self.tasks_of(m, cx), "None from this meeting".into(), deeds::not_mine)
        };
        self.run(deed, cx);
    }
}

// One deed for several tasks, so that one Undo takes it back.
fn all_of(rows: &[Row], said: String, of: fn(&Row) -> Deed) -> Deed {
    Deed {
        said,
        changes: rows.iter().flat_map(|r| of(r).changes).collect(),
    }
}
