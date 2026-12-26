// The page of a feature's review: the tests, then each screen, which opens the task that made it.
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::super::BuildPage;
use super::super::plan::{open_row, section};
use super::review_rules::{self, ReviewRow};
use super::rules::{self, Mark};
use super::{MARK, ROW, mark, row_name, status, steps, table_head};
use crate::chat::markdown;
use crate::protocol::{BuildPart, BuildView};
use crate::theme::{Colors, kit, tokens};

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
        let top = Self::page_top("Review", review_rules::review_text(view, part), c)
            .children(problem.map(|why| div().child(why)));
        let tests = review_rules::test_row(view, part, &asks);
        let tests = tests.map(|row| {
            review_line(
                kit::still_row("build-review-tests").mx(-kit::ROW_PAD),
                &row,
                "Passed",
                c,
            )
        });
        let screens = review_rules::screen_rows(view, part);
        let screens = (!screens.is_empty()).then(|| {
            let rows = screens.iter().enumerate().map(|(i, row)| {
                let id = ("build-review-screen", i);
                let el = match row.task {
                    Some(n) => open_row(id, c).on_click(cx.listener(move |p, _, _, cx| p.open_task(n, cx))),
                    None => kit::still_row(id).mx(-kit::ROW_PAD),
                };
                review_line(el, row, "Looks right", c).debug_selector(move || format!("build-review-screen-{i}"))
            });
            div()
                .flex()
                .flex_col()
                .gap(tokens::SPACE_4)
                .child(table_head("Screen", c))
                .child(div().flex().flex_col().children(rows))
        });
        div()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_24)
            .child(top)
            .children(self.question_panel(view, c, cx))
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
        let tests = tests.map(|row| {
            let el = kit::still_row("build-review-tests").mx(-kit::ROW_PAD);
            review_line(el, &row, "Passed", c)
        });
        let rows = review_rules::screen_rows(view, part);
        let screens = view.screens.iter().filter(|s| part.screens.contains(&s.id));
        let screens = screens.zip(&rows).enumerate().map(|(i, (s, row))| {
            let id = s.id.clone();
            let word = if row.mark == Mark::Done {
                "Looks right"
            } else {
                rules::status(row.mark, row.word)
            };
            let el = kit::row(("build-review-screen", i), c).debug_selector(move || format!("build-review-screen-{i}"));
            steps::state_row(
                el,
                mark(row.mark, c),
                &s.name,
                steps::app_of(s).into(),
                word.to_owned(),
                c,
            )
            .child(steps::opens(c))
            .on_click(cx.listener(move |p, _, _, cx| p.open_large(id.clone(), cx)))
            .into_any_element()
        });
        let screens: Vec<_> = screens.collect();
        let inset = kit::ROW_PAD + MARK + tokens::SPACE_12;
        div()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_24)
            .child(Self::page_top("Review", took, c).children(problem.map(|why| div().child(why))))
            .children(self.question_panel(view, c, cx))
            .children(tests)
            .children(fixed)
            .children(Self::later("Sent back to the build", &back, "Fixed", c, cx))
            .children((!screens.is_empty()).then(|| section("Screens", None, c).child(kit::list(screens, inset, c))))
            .into_any_element()
    }
}

// done: what it says once it is well.
fn review_line(el: Stateful<Div>, row: &ReviewRow, done: &'static str, c: &Colors) -> Stateful<Div> {
    let word = match row.mark {
        Mark::Done => done,
        at => rules::status(at, row.word),
    };
    el.h(ROW)
        .child(row_name(&row.name, c))
        .child(status(mark(row.mark, c), word))
}
