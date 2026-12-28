// The page of a feature's review: the tests, then each screen, which opens the task that made it.
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::super::BuildPage;
use super::super::parts::{open_row, page_top, section, small, state_row, still_row};
use super::review_rules::{self, ReviewRow};
use super::rules::{self, Mark};
use super::steps;
use crate::chat::markdown;
use crate::protocol::{BuildPart, BuildView};
use crate::theme::Colors;

impl BuildPage {
    pub(super) fn review_body(&self, view: &BuildView, part: &BuildPart, c: &Colors, cx: &Context<Self>) -> AnyElement {
        let asks = self.asked_at(view, cx);
        // Why the last step gave no result.
        let problem = rules::feature_steps(view, part)
            .next_back()
            .and_then(|s| s.problem.clone());
        if part.whole {
            return self.reviewed(view, part, problem, c, cx);
        }
        let top = page_top("Review", review_rules::review_text(view, part), c)
            .children(problem.map(|why| small(why, c.fg_muted)));
        let tests = review_rules::test_row(view, part, &asks);
        let tests = tests.map(|row| review_line(still_row("build-review-tests"), &row, String::new(), "Passed", c));
        let screens = review_rules::screen_rows(view, part);
        let screens = (!screens.is_empty()).then(|| {
            let rows = screens.iter().enumerate().map(|(i, row)| {
                let id = ("build-review-screen", i);
                let el = match row.task {
                    Some(n) => open_row(id, c).on_click(cx.listener(move |p, _, _, cx| p.open_task(n, cx))),
                    None => still_row(id),
                };
                review_line(el, row, String::new(), "Looks right", c)
                    .debug_selector(move || format!("build-review-screen-{i}"))
            });
            section("Screens", None, c).child(super::rows(rows))
        });
        div()
            .flex()
            .flex_col()
            .children(self.question_panel(view, c, cx))
            .child(top)
            .children(tests)
            .children(screens)
            .into_any_element()
    }

    // Of a feature that one agent built whole: what the review fixed and sent back, and its screens.
    fn reviewed(
        &self,
        view: &BuildView,
        part: &BuildPart,
        problem: Option<String>,
        c: &Colors,
        cx: &Context<Self>,
    ) -> AnyElement {
        let asks = self.asked_at(view, cx);
        let took = steps::worked(rules::feature_steps(view, part).flat_map(|s| &s.tries));
        let fixed = rules::fixed_in(view, part);
        let fixed: String = fixed.iter().map(|f| format!("- {f}\n")).collect();
        let fixed = (!fixed.is_empty()).then(|| {
            section("Fixed by the review", None, c).child(markdown(&format!("build-fixed-{}", part.id), &fixed))
        });
        let back = rules::later_rows(view, part, &asks, true);
        // Only while the check is not well.
        let tests = review_rules::test_row(view, part, &asks).filter(|r| r.word.is_some());
        let tests = tests.map(|row| review_line(still_row("build-review-tests"), &row, String::new(), "Passed", c));
        let rows = review_rules::screen_rows(view, part);
        let screens = view.screens.iter().filter(|s| part.screens.contains(&s.id));
        let screens = screens.zip(&rows).enumerate().map(|(i, (s, row))| {
            let id = s.id.clone();
            let el = open_row(("build-review-screen", i), c).debug_selector(move || format!("build-review-screen-{i}"));
            review_line(el, row, steps::app_of(s).into(), "Looks right", c)
                .on_click(cx.listener(move |p, _, _, cx| p.open_large(id.clone(), cx)))
        });
        let screens: Vec<_> = screens.collect();
        div()
            .flex()
            .flex_col()
            .children(self.question_panel(view, c, cx))
            .child(page_top("Review", took, c).children(problem.map(|why| small(why, c.fg_muted))))
            .children(tests)
            .children(fixed)
            .children(Self::later("Sent back to the build", &back, "Fixed", c, cx))
            .children((!screens.is_empty()).then(|| section("Screens", None, c).child(super::rows(screens))))
            .into_any_element()
    }
}

// done: what it says once it is well.
fn review_line(el: Stateful<Div>, row: &ReviewRow, under: String, done: &'static str, c: &Colors) -> Stateful<Div> {
    let word = match row.mark {
        Mark::Done => done,
        _ => row.word.unwrap_or("Not started"),
    };
    state_row(el, row.mark, &row.name, under, Some(word), c)
}
