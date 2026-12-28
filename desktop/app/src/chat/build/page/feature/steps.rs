// The steps of a feature that has its own file: Plan, Build and Review as rows on its page, and what stands on the
// page of the first two. The chat of the step's agent stands at the right. review.rs has the page of the third.
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::super::BuildPage;
use super::super::parts::{open_row, page_top, section, small, state_row, still_row, words};
use super::MARK;
use super::rules::{self, Mark, StepRow, WorkRow};
use crate::chat::markdown;
use crate::chat::running::rules::time;
use crate::protocol::{BuildPart, BuildScreen, BuildTask, BuildTry, BuildView, TaskState};
use crate::theme::{Colors, kit, tokens};
use crate::time::now_ms;

// How long the agents of a step worked, over all their sessions.
pub(super) fn worked<'a>(tries: impl IntoIterator<Item = &'a BuildTry>) -> String {
    let (mut all, mut goes) = (0, false);
    for t in tries {
        goes |= t.end.is_none();
        all += t.end.unwrap_or_else(now_ms) - t.start;
    }
    match (all, goes) {
        (0, _) => String::new(),
        (all, true) => format!("Working for {}", time(all)),
        (all, false) => format!("Took {}", time(all)),
    }
}

pub(super) fn app_of(s: &BuildScreen) -> &'static str {
    if s.app == "phone" { "Phone" } else { "Mac" }
}

impl BuildPage {
    pub(super) fn steps(&self, view: &BuildView, part: &BuildPart, c: &Colors, cx: &Context<Self>) -> Div {
        let asks = self.asked_at(view, cx);
        let rows = rules::step_rows(view, part, &asks);
        let rows = rows
            .into_iter()
            .map(|StepRow { row, under }| Self::to_step(&row, under, c, cx));
        section("Tasks", None, c).child(super::rows(rows))
    }

    // One that has not started has no page.
    fn to_step(at: &WorkRow, under: String, c: &Colors, cx: &Context<Self>) -> AnyElement {
        let (n, name) = (
            at.n,
            SharedString::from(format!("build-step-{}", at.name.to_lowercase())),
        );
        let selector = name.to_string();
        let el = if n == 0 { still_row(name) } else { open_row(name, c) };
        let el = state_row(el, at.mark, &at.name, under, at.word, c).debug_selector(move || selector);
        if n == 0 {
            return el.into_any_element();
        }
        el.on_click(cx.listener(move |p, _, _, cx| p.open_task(n, cx)))
            .into_any_element()
    }

    // Rows of tasks that have a page of their own.
    pub(super) fn later(
        title: &'static str,
        rows: &[WorkRow],
        done: &'static str,
        c: &Colors,
        cx: &Context<Self>,
    ) -> Option<Div> {
        let all = rows.iter().map(|r| {
            let n = r.n;
            let word = if r.mark == Mark::Done { Some(done) } else { r.word };
            let el = open_row(("build-row", n), c).debug_selector(move || format!("build-row-{n}"));
            state_row(el, r.mark, &r.name, String::new(), word, c)
                .on_click(cx.listener(move |p, _, _, cx| p.open_task(n, cx)))
        });
        (!rows.is_empty()).then(|| section(title, None, c).child(super::rows(all)))
    }

    // Its sketches and what the Planner decided.
    pub(super) fn planned_body(
        &self,
        view: &BuildView,
        part: &BuildPart,
        n: u32,
        c: &Colors,
        cx: &Context<Self>,
    ) -> AnyElement {
        let step = view.steps.iter().find(|s| s.n == n);
        let problem = step.and_then(|s| s.problem.clone());
        let drawn = view
            .screens
            .iter()
            .filter(|s| part.screens.contains(&s.id) && s.drawing.is_some());
        let rows = drawn.map(|s| {
            let id = s.id.clone();
            let el = open_row(SharedString::from(format!("build-sketch-{id}")), c);
            let icon = if s.app == "phone" { "device-mobile" } else { "vm" };
            el.child(kit::icon(icon, MARK, c.fg_muted).flex_none())
                .child(words(s.name.clone(), app_of(s), c))
                .on_click(cx.listener(move |p, _, _, cx| p.open_large(id.clone(), cx)))
        });
        let rows: Vec<_> = rows.collect();
        let sketches = (!rows.is_empty()).then(|| section("Sketches", None, c).child(super::rows(rows)));
        let decided = part.decided.iter().map(|d| format!("- {d}\n")).collect::<String>();
        let decided = (!decided.is_empty())
            .then(|| section("Decided", None, c).child(markdown(&format!("build-decided-{}", part.id), &decided)));
        div()
            .flex()
            .flex_col()
            .children(self.question_panel(view, c, cx))
            .child(
                page_top(rules::PLANNED, worked(step.into_iter().flat_map(|s| &s.tries)), c)
                    .children(problem.map(|why| small(why, c.fg_muted))),
            )
            .children(sketches)
            .children(decided)
            .into_any_element()
    }

    // The tasks of the feature's own file, in their order. A feature of one task has none to list.
    pub(super) fn pieces(t: &BuildTask, c: &Colors) -> Option<Div> {
        Self::piece_list(t, c).map(|list| section("Tasks", None, c).child(list))
    }

    fn piece_list(t: &BuildTask, c: &Colors) -> Option<Div> {
        let now = t.subtasks.iter().position(|s| !s.done);
        let rows = t.subtasks.iter().enumerate().map(|(i, s)| {
            let at = match s.done {
                true => Mark::Done,
                false if now == Some(i) && t.state == TaskState::Building => Mark::Working,
                false => Mark::Waiting,
            };
            let id = format!("build-piece-{}-{i}", t.n);
            let el = still_row(SharedString::from(id.clone())).debug_selector(move || id);
            state_row(el, at, &s.name, String::new(), None, c)
        });
        let rows: Vec<_> = rows.collect();
        (!rows.is_empty()).then(|| super::rows(rows))
    }

    // The same with each group's tasks under its name. A group that has started opens the page with its builder's chat.
    // n: the task of the open page.
    pub(super) fn groups(
        view: &BuildView,
        groups: &[(&BuildTask, WorkRow)],
        n: u32,
        c: &Colors,
        cx: &Context<Self>,
    ) -> Vec<Div> {
        let one = |(t, row): &(&BuildTask, WorkRow)| {
            let at = t.n;
            let why = t
                .why
                .clone()
                .filter(|_| row.mark == Mark::Waiting && !rules::over(view));
            let word = why.unwrap_or_else(|| rules::status(row.mark, row.word).to_owned());
            let end = div()
                .flex()
                .flex_none()
                .items_center()
                .gap(tokens::SPACE_4)
                .text_size(tokens::TEXT_META)
                .text_color(c.fg_muted);
            let end = if at == n || t.tries.is_empty() {
                end.child(word)
            } else {
                let to = end
                    .id(("build-group", at))
                    .debug_selector(move || format!("build-group-{at}"))
                    .cursor_pointer()
                    .hover(|d| d.text_color(c.fg_strong))
                    .child(word)
                    .child(kit::icon("chevron-right", tokens::ICON_SMALL, c.fg_muted).flex_none())
                    .on_click(cx.listener(move |p, _, _, cx| p.open_task(at, cx)));
                div().flex_none().child(to)
            };
            section(row.name.clone(), Some(end), c).children(Self::piece_list(t, c))
        };
        groups.iter().map(one).collect()
    }
}
