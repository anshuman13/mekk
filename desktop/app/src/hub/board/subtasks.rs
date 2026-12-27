// The subtasks on the page of a task: how many are done, a row for each, and a field that makes one with each Enter.
use std::rc::Rc;

use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::projects::task_menu;
use super::rules::{Card, FIRST_COLUMN, Progress};
use super::task::{TaskEvent, TaskPage, one_line};
use super::task_view::{LINE_H, part_head};
use super::view::{status_mark, titled};
use crate::theme::Colors;
use crate::theme::kit::Tip as _;
use crate::theme::{kit, menu, tokens};
use tilework_gpui::Prop;

fn line(c: &Colors) -> Div {
    div()
        .flex()
        .items_center()
        .gap(tokens::SPACE_8)
        .h(LINE_H)
        .pl(px(33.))
        .pr(tokens::SPACE_8)
        .rounded(tokens::R_CONTROL)
        .text_size(tokens::TEXT_SMALL)
        .text_color(c.fg_strong)
}

impl TaskPage {
    fn write_subtask(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.save(cx);
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("New subtask"));
        input.update(cx, |i, cx| i.focus(window, cx));
        let sub = cx.subscribe_in(&input, window, |p, input, ev: &InputEvent, window, cx| match ev {
            InputEvent::PressEnter { .. } => {
                if p.make_subtask(cx) {
                    input.update(cx, |i, cx| i.set_value("", window, cx));
                } else {
                    p.focus_page(window, cx);
                }
            }
            InputEvent::Blur => {
                p.make_subtask(cx);
                p.subtask = None;
                cx.notify();
            }
            _ => {}
        });
        self.subtask = Some((input, sub));
        self.folded = false;
        cx.notify();
    }

    // False without a title.
    fn make_subtask(&self, cx: &mut Context<Self>) -> bool {
        let title = self
            .subtask
            .as_ref()
            .map(|(input, _)| one_line(&input.read(cx).value()));
        let Some(title) = title.filter(|t| !t.is_empty()) else {
            return false;
        };
        cx.emit(TaskEvent::Subtask(title));
        true
    }

    fn subtask_el(&self, card: &Card, c: &Colors, cx: &mut Context<Self>) -> AnyElement {
        let (hover, id, title) = (c.background_row_hover, card.id.clone(), titled(card));
        let row = line(c)
            .id(SharedString::from(format!("subtask-{id}")))
            .debug_selector(|| format!("subtask-{title}"))
            .cursor_pointer()
            .hover(move |d| d.bg(hover))
            .child(status_mark(card.column, c).flex_none())
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::MEDIUM)
                    .child(title.clone()),
            )
            .on_click(cx.listener(move |_, _, _, cx| cx.emit(TaskEvent::Open(id.clone()))));
        let (me, gone) = (cx.entity().downgrade(), card.clone());
        let entries = task_menu(card.column, c, move |deed, cx| {
            let _ = me.update(cx, |_, cx| cx.emit(TaskEvent::Row(Box::new(gone.clone()), deed)));
        });
        menu::on_right_click(&card.id, row, Rc::new(entries))
    }

    // Only of a task that is made and is no subtask itself.
    pub(super) fn subtasks_el(&self, c: &Colors, cx: &mut Context<Self>) -> Option<Div> {
        if self.is_new() || self.seen.parent.is_some() {
            return None;
        }
        let all = &self.seen.subtasks;
        let arrow = if self.folded { "triangle-right" } else { "triangle-down" };
        let under = Progress::of(all);
        let ring = (under.total > 0).then(|| {
            let part = under.done as f32 / under.total as f32;
            Prop::new("subtasks-done", format!("{}/{}", under.done, under.total)).done(part)
        });
        let head = part_head(c)
            .mt(tokens::SPACE_32)
            .child(
                div()
                    .id("subtasks-fold")
                    .flex()
                    .items_center()
                    .gap(tokens::SPACE_4)
                    .when(!all.is_empty(), |d| {
                        d.cursor_pointer()
                            .child(kit::icon(arrow, tokens::ICON, c.fg_muted))
                            .on_click(cx.listener(|p, _, _, cx| {
                                p.folded = !p.folded;
                                cx.notify();
                            }))
                    })
                    .child("Sub-tasks"),
            )
            .children(ring)
            .child(div().flex_1())
            .child(
                kit::icon_button("subtask-add", "New subtask", "add", c)
                    .debug_selector(|| "subtask-add".into())
                    .tip("New subtask")
                    .on_click(cx.listener(|p, _, window, cx| p.write_subtask(window, cx))),
            );
        let rows: Vec<AnyElement> = if self.folded {
            Vec::new()
        } else {
            all.iter().map(|card| self.subtask_el(card, c, cx)).collect()
        };
        let field = self.subtask.as_ref().map(|(input, _)| {
            line(c).child(status_mark(FIRST_COLUMN, c).flex_none()).child(
                div()
                    .flex_1()
                    .ml(-tokens::SPACE_12)
                    .child(Input::new(input).appearance(false)),
            )
        });
        Some(div().child(head).children(rows).children(field))
    }
}
