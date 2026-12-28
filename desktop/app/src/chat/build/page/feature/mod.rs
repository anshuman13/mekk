// The page of a feature that is built: the page of its plan, with what it asks you first and how far each task is.
// rules.rs says what each row reads and when it can be paused, list.rs has the features of a build, task.rs the page of
// a task and review.rs that of the review. steps.rs has the steps of a feature that one agent builds whole. review_rules.rs says how far the review is and what it leaves, problem.rs has
// the card of what it could not get fixed, and send_back.rs and open_it.rs what you can do with finished work. night/ has
// what a build with a stop time shows besides.
mod list;
mod night;
mod open_it;
mod problem;
mod review;
mod review_rules;
mod rules;
mod send_back;
mod steps;
mod task;

use gpui_kit::prelude::*;
use gpui_kit::*;

use super::BuildPage;
use super::parts::{counted, open_row, page_top, rows, section, state_row, still_row};
use super::pictures;
use super::plan::looks;
use crate::protocol::{BuildAct, BuildPart, BuildScreen, BuildView};
use crate::theme::icons::CANCELED_MARK;
use crate::theme::press::on;
use crate::theme::{Colors, Theme, kit, tokens};
use crate::time::now_ms;
use night::{Waiting, missing_feature};
pub(super) use night::{card_ids, is_night, night_line};
pub(super) use rules::Mark;
use rules::{Hold, WorkRow};
pub(super) use rules::{agent_at, feature_of, feature_steps, home_of, reviewed_at, whole_at};
pub(super) use send_back::State as BackState;
use tilework_gpui::Breadcrumbs;

pub(super) const MARK: Pixels = tokens::ICON_ROW;

fn mark(mark: Mark, c: &Colors) -> Svg {
    let (name, tone) = match mark {
        Mark::Waiting => ("mark-empty", c.fg_muted),
        Mark::Working | Mark::Planning => ("mark-half", c.modified),
        Mark::NeedsYou => ("mark-question", c.fg_strong),
        Mark::NotBuilt => (CANCELED_MARK, c.err),
        Mark::Done => ("pass-filled", c.primary),
    };
    kit::icon(name, MARK, tone)
}

// What you left out is no failure.
pub(super) fn mark_of(at: Mark, word: Option<&str>, c: &Colors) -> Svg {
    match word {
        Some("Left out" | "Removed" | "Not run") if at == Mark::NotBuilt => kit::icon(CANCELED_MARK, MARK, c.fg_muted),
        _ => mark(at, c),
    }
}

// One that is not built or drawn yet shows the screen as it was.
fn named(s: &BuildScreen) -> (String, &'static str) {
    if s.real.is_some() {
        (s.name.clone(), "Built")
    } else if s.drawing.is_some() {
        (s.name.clone(), "")
    } else {
        (format!("{} today", s.name), "")
    }
}

// A page of the build.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum At {
    Build,
    Feature(String),
    Task(u32),
}

impl BuildPage {
    // The feature whose page is open, or that of the open task: the only one, or the one you opened.
    pub(super) fn feature_on<'a>(&self, view: &'a BuildView) -> Option<&'a BuildPart> {
        rules::only_feature(view).or_else(|| view.parts.iter().find(|p| Some(&p.id) == self.part.as_ref()))
    }

    // The way to the open page, which is the last. The first page has none, because its title stands on it.
    fn path(&self, view: &BuildView) -> Vec<(String, At)> {
        let mut path = vec![(view.sum.title.clone(), At::Build)];
        if let Some(part) = self.feature_on(view).filter(|_| rules::only_feature(view).is_none()) {
            let name = rules::feature_name(view, part).to_owned();
            path.push((name, At::Feature(part.id.clone())));
        }
        if let Some(n) = self.task_on() {
            let over = rules::step_over(view, n);
            path.extend(over.map(|(n, name)| (name.to_owned(), At::Task(n))));
            let name = rules::work_row(view, n, &[]).map(|r| r.name);
            path.extend(name.map(|name| (name, At::Task(n))));
        }
        path
    }

    pub(super) fn go(&mut self, to: &At, cx: &mut Context<Self>) {
        match to {
            At::Build => self.open_part(None, cx),
            At::Feature(id) => self.open_part(Some(id.clone()), cx),
            At::Task(n) => self.open_task(*n, cx),
        }
    }

    pub(super) fn build_crumbs(&self, view: &BuildView, c: &Colors, cx: &Context<Self>) -> Vec<AnyElement> {
        let way = self.path(view);
        let large = self.large_in(view);
        let last = way.len() - 1;
        let start = Breadcrumbs::new("build-path");
        let path = way.into_iter().enumerate().fold(start, |path, (i, (name, to))| {
            if large.is_some() && i == last {
                // Back to the page under the picture, as it was.
                return path.step(name, on(cx, |p, _, cx| p.close_large(cx)));
            }
            if i == last {
                return path.here(name);
            }
            path.step(name, on(cx, move |p, _, cx| p.go(&to, cx)))
        });
        let path = match large {
            Some(screen) => path.here(screen.name.clone()),
            None => path,
        };
        let menus = large.map(|screen| self.built_menus(view, screen, c, cx));
        std::iter::once(div().min_w_0().child(path).into_any_element())
            .chain(menus.into_iter().flatten())
            .collect()
    }

    // The page over the open one, None on the first.
    pub(super) fn over_build(&self, view: &BuildView, c: &Colors, cx: &Context<Self>) -> Option<Div> {
        let mut way = self.path(view);
        way.pop();
        let (name, to) = way.pop()?;
        Some(Self::back_line(name, c, cx, move |p, cx| p.go(&to, cx)))
    }

    pub(super) fn feature_body(
        &self,
        view: &BuildView,
        part: &BuildPart,
        c: &Colors,
        cx: &Context<Self>,
    ) -> AnyElement {
        if let Some(slug) = part.found.as_ref().and_then(|f| f.plan.as_deref()) {
            return self.found_plan_body(part, slug, c, cx);
        }
        // The plan tells more of a build with one feature.
        let alone = rules::only_feature(view).is_some();
        let plan = self.plan_on().filter(|_| alone);
        let goal = plan.map(|p| p.goal.clone()).filter(|goal| !goal.is_empty());
        let text = goal.unwrap_or_else(|| part.text.clone());
        // A question goes before the reason it was not built.
        let asked = !self.asks_on(view, cx).is_empty();
        let missing = missing_feature(view, part, now_ms()).filter(|_| !asked);
        let waits = Waiting {
            missing: missing.into_iter().collect(),
            problems: review_rules::problems_of(view, part),
        };
        let line = if alone { Self::night_says(view, c) } else { None };
        let tasks = if part.whole {
            self.steps(view, part, c, cx)
        } else {
            self.work_table(view, part, c, cx)
        };
        let night = if alone {
            self.night_rows(view, c, cx)
        } else {
            Vec::new()
        };
        div()
            .flex()
            .flex_col()
            .children(self.waits_panel(view, &waits, false, c, cx))
            .children(line)
            .child(page_top(rules::feature_name(view, part), text, c))
            .children(Self::why_added(part, c))
            .children(self.built_looks(view, part, c, cx))
            .child(tasks)
            .children(plan.and_then(|p| self.behaviour(p, c, cx)))
            .children(night)
            .into_any_element()
    }

    // The real screens in place of the drawings as they come. One opens large.
    fn built_looks(&self, view: &BuildView, part: &BuildPart, c: &Colors, cx: &Context<Self>) -> Option<Div> {
        let dark = Theme::of(cx).dark;
        let own = view.screens.iter().filter(|s| part.screens.contains(&s.id));
        let mut all: Vec<_> = own
            .filter_map(|s| Some((s, pictures::latest(view, s, "filled", dark)?)))
            .collect();
        all.sort_by_key(|(_, p)| p.phone);
        if all.is_empty() {
            return None;
        }
        let phones = all.iter().filter(|(_, p)| p.phone).count();
        let app = self.look_app(all.len(), phones);
        let shown = all.iter().filter(|(_, p)| app.is_none_or(|phone| p.phone == phone));
        let shown = shown.map(|(s, p)| {
            let fit = self.look_fit(p);
            let id = s.id.clone();
            self.framed(&s.id, p, named(s), fit, c, cx)
                .on_click(cx.listener(move |p, _, _, cx| p.open_large(id.clone(), cx)))
        });
        let tabs = app.map(|phone| Self::app_tabs(phone, c, cx));
        Some(section("How it looks", tabs, c).child(looks(shown)))
    }

    fn work_table(&self, view: &BuildView, part: &BuildPart, c: &Colors, cx: &Context<Self>) -> Div {
        let asks = self.asked_at(view, cx);
        let all = rules::work_rows(view, part, &asks);
        let tasks: Vec<_> = all.iter().filter(|r| r.n < rules::STEP_FROM).collect();
        let done = tasks.iter().filter(|r| r.mark == Mark::Done).count();
        let count = format!("{done} of {} done", tasks.len());
        counted("Tasks", count, c).child(rows(all.iter().map(|row| self.work_row(view, row, c, cx))))
    }

    // It opens the page of the task. A check of no feature has none.
    fn work_row(&self, view: &BuildView, row: &WorkRow, c: &Colors, cx: &Context<Self>) -> Stateful<Div> {
        let n = row.n;
        let check = reviewed_at(view, n).is_none() && view.steps.iter().any(|s| s.n == n && s.kind == "check");
        let el = if check {
            still_row(("build-row", n))
        } else {
            open_row(("build-row", n), c).on_click(cx.listener(move |p, _, _, cx| p.open_task(n, cx)))
        };
        state_row(el, row.mark, &row.name, String::new(), row.word, c).debug_selector(move || format!("build-row-{n}"))
    }

    // Pause and Resume of the feature. No button while a question stands on its page.
    pub(super) fn hold_button(&self, view: &BuildView, part: &BuildPart, cx: &Context<Self>) -> Option<AnyElement> {
        let hold = rules::hold(view, part, !self.asks_on(view, cx).is_empty())?;
        let feature = Some(part.id.clone());
        let (id, label, act) = match hold {
            Hold::Pause => ("build-page-pause", "Pause", BuildAct::Pause { now: false, feature }),
            Hold::Resume => ("build-page-resume", "Resume", BuildAct::Resume { feature }),
        };
        Some(Self::button(id, label, false, cx, move |p, _, cx| {
            p.tell(act.clone(), cx)
        }))
    }
}
