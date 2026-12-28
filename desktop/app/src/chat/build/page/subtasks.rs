// The subtasks on the page of a task, planned or built, by name. One agent builds them in this order. A click on one
// unfolds what is to be done under it.
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::BuildPage;
use super::feature::{MARK, Mark};
use super::parts::{open_row, section, state_row};
use crate::chat::markdown;
use crate::protocol::PlanSubtask;
use crate::theme::{Colors, tokens};

impl BuildPage {
    // n: the place of the task. working: its agent runs, so the first one that is not done is in progress.
    pub(super) fn subtasks(
        &self,
        n: u32,
        all: &[PlanSubtask],
        working: bool,
        c: &Colors,
        cx: &Context<Self>,
    ) -> Option<Div> {
        if all.is_empty() {
            return None;
        }
        let now = all.iter().position(|s| !s.done).filter(|_| working);
        let rows = all.iter().enumerate().map(|(i, s)| {
            let state = match s.done {
                true => Mark::Done,
                false if now == Some(i) => Mark::Working,
                false => Mark::Waiting,
            };
            let at = (n, i);
            let open = self.unfolded.contains(&at);
            let row = open_row(SharedString::from(format!("build-subtask-{n}-{i}")), c)
                .debug_selector(move || format!("build-subtask-{n}-{i}"));
            let row =
                state_row(row, state, &s.name, String::new(), None, c).on_click(cx.listener(move |p, _, _, cx| {
                    if !p.unfolded.remove(&at) {
                        p.unfolded.insert(at);
                    }
                    cx.notify();
                }));
            let what = open.then(|| {
                div()
                    .pl(MARK + tokens::SPACE_8)
                    .pb(tokens::SPACE_12)
                    .text_color(c.fg_muted)
                    .child(markdown(&format!("subtask-{n}-{i}"), &s.what))
            });
            div().flex().flex_col().child(row).children(what)
        });
        Some(section("Subtasks", None, c).child(div().flex().flex_col().children(rows)))
    }
}
