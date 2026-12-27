// The pages behind the words of a meeting that is over, each under its own title.
use gpui_kit::prelude::*;
use gpui_kit::*;
use hubstore::sync::{Row, text};

use super::super::acts::add_line;
use super::super::list::{Part as RowPart, wrapped};
use super::super::rules::{actions_of, display_name, my_actions, pins_of};
use super::super::text::follow_up_text;
use super::super::{Meetings, View};
use super::page::card;
use super::rules::{Part, is_given, is_mine, is_untold};
use crate::hub::long::in_text;
use crate::hub::rows::{key, meeting_title};
use crate::hub::tasks::actions;
use crate::hub::tasks::parts::task_title;
use crate::theme::{Theme, kit, tokens};

impl Meetings {
    pub(in crate::hub::meetings) fn part_page(&mut self, m: Row, part: Part, cx: &mut Context<Self>) -> Div {
        if part == Part::Transcript {
            let list = self.transcript_list(&m, cx);
            return self.framed(None, list, cx);
        }
        let field = match part {
            Part::Mine => self.action.input.focus_handle(cx),
            _ => self.notes.input.focus_handle(cx),
        };
        self.page
            .set(vec![(format!("part-{}", part.code()), Some(field))], None);
        let list = self.page.view(cx.processor(move |p: &mut Self, _: usize, _, cx| {
            in_text(p.part_el(&m, part, cx), tokens::SPACE_24)
                .pb(tokens::SPACE_48)
                .into_any_element()
        }));
        self.framed(None, list, cx)
    }

    pub(in crate::hub::meetings) fn part_head(&self, m: &Row, part: Part, end: Option<AnyElement>, cx: &App) -> Div {
        let c = Theme::of(cx).c;
        kit::title_bar(part.label(), Some(meeting_title(m)), &c).children(end)
    }

    fn part_el(&self, m: &Row, part: Part, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let all = actions_of(self.items(cx), m);
        let none = |said: &'static str| div().text_color(c.fg_muted).child(said);
        let mut end = None;
        let body = match part {
            Part::Tasks => {
                end = self.tasks_button(m, cx);
                let rows = self.approve_el(m, true, cx);
                vec![rows.unwrap_or_else(|| none("No tasks wait for a yes."))]
            }
            Part::Notes => vec![self.after_notes(m, false, cx)],
            Part::Others => self.others_parts(m, &all, cx),
            Part::Links => {
                let mut pins = Vec::new();
                for r in &pins_of(&all) {
                    pins.push(self.pin_row(r, &c, cx));
                }
                let pinned = (!pins.is_empty()).then(|| card("Pinned", None, pins, &c));
                pinned.into_iter().chain(self.links_el(m, cx)).collect()
            }
            Part::Mine => vec![self.mine_el(m, &all, cx)],
            Part::FollowUp => {
                let words = follow_up_text(m, &all);
                let copied = words.clone();
                let copy = kit::button("copy-follow-up", "Copy", &c)
                    .on_click(cx.listener(move |p, _, _, cx| p.copy(copied.clone(), "Follow-up", cx)));
                end = Some(copy.into_any_element());
                vec![kit::card(&c).p(tokens::SPACE_16).child(words)]
            }
            // It has a list of its own.
            Part::Transcript => Vec::new(),
        };
        let empty = body.is_empty();
        div()
            .debug_selector(move || format!("part-{}", part.code()))
            .flex()
            .flex_col()
            .gap(tokens::SPACE_24)
            .child(self.part_head(m, part, end, cx))
            .children(body)
            .when(empty, |d| d.child(none("Nothing here any more.")))
    }

    // What you gave away, what they said they would do and what you said is not yours.
    fn others_parts(&self, m: &Row, all: &[Row], cx: &mut Context<Self>) -> Vec<Div> {
        let c = Theme::of(cx).c;
        let mut given = Vec::new();
        for r in all.iter().filter(|r| is_given(r)) {
            let k = key(r);
            let told = if text(r, "status") == "done" {
                ", done"
            } else if is_untold(r) {
                ", not told yet"
            } else {
                ""
            };
            let under = format!("{}{told}", display_name(text(r, "assignee")));
            let (row, of) = (r.clone(), m.clone());
            let copy = is_untold(r).then(|| {
                kit::button(SharedString::from(format!("message-{k}")), "Copy a message", &c)
                    .on_click(cx.listener(move |p, _, _, cx| p.copy_message(&row, &of, cx)))
            });
            let line = kit::still_row(SharedString::from(format!("given-{k}")))
                .child(wrapped(task_title(r), Some(under), &c))
                .children(copy);
            given.push(RowPart::with_menu(
                &format!("given-{k}"),
                line,
                self.action_menu(r, m, cx),
            ));
        }
        let mut dropped = Vec::new();
        for r in all.iter().filter(|r| text(r, "status") == "dismissed") {
            let row = r.clone();
            let back = kit::button(SharedString::from(format!("restore-{}", key(r))), "Bring back", &c)
                .on_click(cx.listener(move |p, _, _, cx| p.run(actions::restore(&row), cx)));
            let line = kit::still_row(SharedString::from(format!("dropped-{}", key(r))))
                .child(wrapped(task_title(r), None, &c))
                .child(back);
            dropped.push(RowPart::plain(line));
        }
        let part = |head: &str, rows: Vec<RowPart>| (!rows.is_empty()).then(|| card(head, None, rows, &c));
        [
            part("Given by you", given),
            self.others_el(m, cx),
            part("Not yours", dropped),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    // The tasks that are yours, and the field that adds one.
    fn mine_el(&self, m: &Row, all: &[Row], cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let mut rows = Vec::new();
        for r in my_actions(all).iter().filter(|r| is_mine(r)) {
            rows.push(self.action_row(r, m, cx));
        }
        rows.push(RowPart::plain(add_line("action-field", "add", &self.action.input, &c)));
        let n = rows.len();
        div().children(rows.into_iter().enumerate().map(|(i, r)| r.draw(i, n, &c)))
    }

    // Whether the transcript shows.
    pub(in crate::hub::meetings) fn reads_transcript(&self) -> bool {
        matches!(self.view, View::Part(_, Part::Transcript))
    }
}
