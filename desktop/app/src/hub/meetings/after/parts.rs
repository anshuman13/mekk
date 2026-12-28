// What others do after a meeting, given by you or said by them, and what you keep at the top of it.
use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::*;
use hubstore::sync::{Row, text};

use super::super::rules::{display_name, others_of};
use super::super::{Meetings, View, deeds};
use super::rules::{Part, is_given, is_untold};
use crate::hub::look;
use crate::hub::rows::key;
use crate::hub::tasks::parts::task_title;
use crate::theme::menu::{self, Entry};
use crate::theme::{Colors, Theme, kit, tokens};
use crate::time::{at_time, now_ms, when};

fn said(words: String, c: &Colors) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .font_weight(FontWeight::MEDIUM)
        .text_color(c.fg_strong)
        .child(words)
}

impl Meetings {
    pub(super) fn others_el(&self, m: &Row, all: &[Row], cx: &mut Context<Self>) -> Option<Div> {
        let c = Theme::of(cx).c;
        let mut rows: Vec<AnyElement> = Vec::new();
        for r in all.iter().filter(|r| is_given(r)) {
            let id = format!("given-{}", key(r));
            let done = text(r, "status") == "done";
            let due = at_time(r.get("at")).filter(|_| !done).map(|a| when(a, now_ms()));
            let untold = is_untold(r).then(|| look::fact("Not told yet", c.fg_muted));
            let row = look::tall(SharedString::from(id.clone()), &c)
                .child(self.done_check(&id, r, &c, cx))
                .child(said(task_title(r), &c))
                .children(untold)
                .children(due.map(|d| look::fact(d, c.fg_muted)))
                .child(look::face(&display_name(text(r, "assignee"))));
            let (row_of, of) = (r.clone(), m.clone());
            let mut entries: Vec<Entry> = vec![self.entry(
                "Copy a message about it",
                "copy",
                move |p, _, cx| p.copy_message(&row_of, &of, cx),
                cx,
            )];
            let mine = r.clone();
            entries.push(self.entry(
                "I do it",
                "person",
                move |p, _, cx| p.run(deeds::assign(&mine, None), cx),
                cx,
            ));
            entries.extend(self.action_menu(r, m, cx).iter().cloned());
            rows.push(menu::on_right_click(&id, row, Rc::new(entries)));
        }
        for (i, (who, what)) in others_of(m).iter().enumerate() {
            let id = format!("other-{i}");
            let row = look::tall(SharedString::from(id.clone()), &c)
                .child(look::ring(false, &c))
                .child(said(what.clone(), &c))
                .child(look::face(&display_name(who)));
            let to = self.raise_to(m, Some(who), cx);
            let (words, of) = (what.clone(), m.clone());
            let mut entries: Vec<Entry> = vec![self.entry(
                "I do it",
                "person",
                move |p, _, cx| p.run(deeds::make_task(&words, &of, now_ms()), cx),
                cx,
            )];
            entries.extend(self.said_menu(what, m, &to, cx).iter().skip(1).cloned());
            rows.push(menu::on_right_click(&id, row, Rc::new(entries)));
        }
        self.sect_el("Others do", rows, cx)
    }

    // A sentence that is kept at the top.
    pub(super) fn pin_line(&self, r: &Row, cx: &mut Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        let id = format!("pin-{}", key(r));
        // The title of a long one is cut.
        let words = Some(text(r, "text").trim()).filter(|t| !t.is_empty());
        let words = words.map_or_else(|| task_title(r), str::to_string);
        let row = look::tall(SharedString::from(id.clone()), &c)
            .child(kit::icon("pin", tokens::ICON_ROW, c.fg_muted))
            .child(said(words.clone(), &c));
        let (task, away) = (r.clone(), r.clone());
        let entries = vec![
            self.entry("Unpin", "pin", move |p, _, cx| p.run(deeds::unpin(&away), cx), cx),
            self.entry(
                "Make a task",
                "add",
                move |p, _, cx| p.run(deeds::pin_to_task(&task), cx),
                cx,
            ),
            self.entry(
                "Copy",
                "copy",
                move |p, _, cx| p.copy(words.clone(), "Sentence", cx),
                cx,
            ),
        ];
        menu::on_right_click(&id, row, Rc::new(entries))
    }

    // Whether the transcript shows.
    pub(in crate::hub::meetings) fn reads_transcript(&self) -> bool {
        matches!(self.view, View::Part(_, Part::Transcript))
    }

    // Another tab of the same meeting, which Back leaves with it.
    pub(in crate::hub::meetings) fn turn(&mut self, view: View, window: &mut Window, cx: &mut Context<Self>) {
        self.save_typed(cx);
        if self.view != view {
            self.leave();
            self.view = view;
            self.enter(window, cx);
        }
    }
}
