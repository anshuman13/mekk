// What is still wrong with a feature once the build is over, one card at a time: it stays as it is, or the
// build fixes it.
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::super::BuildPage;
use super::super::parts::{box_foot, box_title, boxed, small};
use super::At;
use super::night::{Waiting, problem_id};
use super::review_rules::{problem_title, takes_work};
use crate::chat::build::plain_name;
use crate::chat::composer::pending::more_after;
use crate::protocol::{BuildAct, BuildProblem, BuildView};
use crate::theme::press::{Look, filled, pill, press};
use crate::theme::{Colors, tokens};

// more: how many cards come after it. end: the button at the other side.
pub(super) struct Card<'a> {
    pub title: SharedString,
    pub texts: &'a [String],
    pub more: usize,
    pub buttons: Vec<AnyElement>,
    pub end: Option<AnyElement>,
}

// A card that says what is wrong. Without a button it has no foot.
pub(super) fn card(name: &'static str, it: Card<'_>, c: &Colors) -> Div {
    let texts = it.texts.iter().map(|t| small(t.clone(), c.fg_muted));
    let foot = !it.buttons.is_empty() || it.end.is_some();
    boxed(c)
        .debug_selector(move || name.into())
        .child(box_title(it.title, more_after(it.more), c))
        .children(texts)
        .children(foot.then(|| box_foot(it.buttons, it.end)))
}

impl BuildPage {
    // One card at a time: the questions, then what was not built, then what is not fixed. from: it names what it
    // is about, which opens.
    pub(super) fn waits_panel(
        &self,
        view: &BuildView,
        waits: &Waiting<'_>,
        from: bool,
        c: &Colors,
        cx: &Context<Self>,
    ) -> Option<Div> {
        let run = &view.sum.id;
        let store = self.store.read(cx);
        let open = |id: &String| store.held(id).is_none();
        let missing: Vec<_> = waits.missing.iter().filter(|m| m.ids(run).iter().all(open)).collect();
        let mut problems = waits.problems.clone();
        problems.retain(|p| open(&problem_id(run, &p.id)));
        let after = missing.len() + problems.len();
        let question = self.question_card(view, from, after, c, cx);
        let next = question.or_else(|| {
            if let Some(first) = missing.first() {
                return Some(self.missing_panel(run, first, after - 1, from, c, cx));
            }
            let (first, rest) = problems.split_first()?;
            Some(self.problem_panel(view, first, rest.len(), from, c, cx))
        });
        let mut ids = self.asked_ids(view, cx);
        for id in waits.missing.iter().flat_map(|m| m.ids(run)) {
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
        ids.extend(waits.problems.iter().map(|p| problem_id(run, &p.id)));
        Some(self.under_given(ids, next, c, cx)?.mb(tokens::SPACE_24))
    }

    fn problem_panel(
        &self,
        view: &BuildView,
        problem: &BuildProblem,
        more: usize,
        from: bool,
        c: &Colors,
        cx: &Context<Self>,
    ) -> Div {
        let held = problem_id(&view.sum.id, &problem.id);
        let rests = self.rest.of(&held, cx) || crate::shell::away::is(cx);
        let button = |id: &'static str, label: &'static str, look: Look, again: bool| {
            let (held, id_of) = (held.clone(), problem.id.clone());
            press(id, label, look, rests, cx, move |p: &mut BuildPage, _, cx| {
                let id = id_of.clone();
                p.hold_card(&held, label, BuildAct::Problem { id, again }, cx);
            })
        };
        let again = takes_work(view).then(|| button("build-problem-again", "Fix it", filled, true));
        let leave = button("build-problem-leave", "Leave it", pill, false);
        let to = Self::problem_at(view, problem).filter(|_| from);
        // On the page it is about the title of that page says where.
        let title = match &to {
            Some((name, _)) => format!("{} in {name}", problem_title(problem)),
            None => problem_title(problem),
        };
        let show =
            to.map(|(_, at)| Self::plain_button("build-problem-show", "Show", cx, move |p, _, cx| p.go(&at, cx)));
        card(
            "build-problem",
            Card {
                title: title.into(),
                texts: &problem.texts,
                more,
                buttons: again.into_iter().chain([leave]).collect(),
                end: show,
            },
            c,
        )
        .children(self.not_sent(&held, c, cx))
    }

    // The task whose screen it is, else its feature.
    fn problem_at(view: &BuildView, problem: &BuildProblem) -> Option<(String, At)> {
        if let Some(t) = view.tasks.iter().find(|t| Some(t.n) == problem.task) {
            return Some((plain_name(&t.text).to_owned(), At::Task(t.n)));
        }
        let part = view.parts.iter().find(|p| Some(&p.id) == problem.feature.as_ref())?;
        Some((part.name.clone(), At::Feature(part.id.clone())))
    }
}
