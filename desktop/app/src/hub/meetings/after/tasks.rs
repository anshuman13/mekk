// The tasks that wait for a yes: each with a tick, and one button for all of them. Three stand on the meeting's page, more
// have a page of their own.
use gpui_kit::prelude::*;
use gpui_kit::*;
use hubstore::sync::Row;
use tilework_gpui::Button;

use super::super::deeds;
use super::super::list::{Part as RowPart, wrapped};
use super::super::rules::{actions_of, to_review};
use super::super::{Meetings, View};
use super::page::card;
use super::rules::{Approve, Part, task_line};
use crate::format::plural;
use crate::hub::rows::key;
use crate::hub::tasks::actions::Deed;
use crate::hub::tasks::parts::task_title;
use crate::theme::press::press;
use crate::theme::{Theme, kit, tokens};
use crate::time::now_ms;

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

    fn approve_row(&self, r: &Row, m: &Row, on: bool, cx: &mut Context<Self>) -> RowPart {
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
        let row = kit::stop(kit::row(SharedString::from(id), &c), &c, cx)
            .debug_selector(|| name)
            .child(tick)
            .child(wrapped(task_title(r), task_line(r, now_ms()), &c))
            .child(kit::icon("chevron-right", tokens::ICON, c.fg_muted))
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
        RowPart::right_click(&format!("approve-menu-{}", key(r)), row, self.action_menu(r, m, cx))
    }

    fn approve_button(&self, m: &Row, own: bool, cx: &Context<Self>) -> Option<(Approve, AnyElement)> {
        let act = Approve::of(self.tasks_of(m, cx).len(), self.ticked(m, cx).len(), own)?;
        let (of, on) = (m.clone(), act.clone());
        let button = press(
            "approve",
            act.label(),
            Button::primary,
            false,
            cx,
            move |p: &mut Self, window, cx| p.approve(&of, &on, window, cx),
        );
        Some((act, button))
    }

    pub(super) fn approve_el(&self, m: &Row, own: bool, cx: &mut Context<Self>) -> Option<Div> {
        let c = Theme::of(cx).c;
        let (act, button) = self.approve_button(m, own, cx)?;
        let head = Part::Tasks.label();
        if let Approve::Look(_) = act {
            let row = div().flex().child(button);
            return Some(div().child(super::super::frame::section(head, &c)).child(row));
        }
        let ticked: Vec<String> = self.ticked(m, cx).iter().map(key).collect();
        let mut rows = Vec::new();
        for r in &self.tasks_of(m, cx) {
            rows.push(self.approve_row(r, m, ticked.contains(&key(r)), cx));
        }
        if own {
            let n = rows.len();
            let rows = rows.into_iter().enumerate().map(|(i, r)| r.draw(i, n, &c));
            return Some(div().children(rows));
        }
        Some(card(head, Some(button), rows, &c))
    }

    // The page of the tasks has its button beside the title.
    pub(super) fn tasks_button(&self, m: &Row, cx: &Context<Self>) -> Option<AnyElement> {
        self.approve_button(m, true, cx).map(|b| b.1)
    }

    fn approve(&mut self, m: &Row, act: &Approve, window: &mut Window, cx: &mut Context<Self>) {
        let deed = match act {
            Approve::Look(_) => return self.open_part_of(&key(m), Part::Tasks, window, cx),
            Approve::Add(_) => {
                let rows = self.ticked(m, cx);
                all_of(&rows, format!("{} added", plural(rows.len(), "task")), deeds::accept)
            }
            Approve::NoneMine => {
                let rows = self.tasks_of(m, cx);
                all_of(&rows, "None are yours".into(), deeds::not_mine)
            }
        };
        // Its page has nothing left when all are handled.
        let all = deed.changes.len() == self.tasks_of(m, cx).len();
        if all && matches!(self.view, View::Part(_, Part::Tasks)) {
            self.back(window, cx);
        }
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
