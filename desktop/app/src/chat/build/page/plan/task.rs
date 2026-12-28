// The page of a task that is planned: its text, its own drawings, how it is checked and what comes before it.
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::super::BuildPage;
use super::super::parts::{page_top, reading, section};
use super::figure::drawn;
use super::rules::tasks_of;
use crate::chat::markdown;
use crate::protocol::{BuildPlan, PlanTask};
use crate::theme::Colors;

impl BuildPage {
    pub(super) fn plan_task(&self, plan: &BuildPlan, task: &PlanTask, c: &Colors, cx: &Context<Self>) -> Div {
        let all = drawn(plan, &plan.parts);
        let own: Vec<_> = all.iter().filter(|d| task.screens.contains(&d.screen.id)).collect();
        let tasks = tasks_of(&plan.parts);
        let before: Vec<_> = tasks.into_iter().filter(|t| task.after.contains(&t.id)).collect();
        let what = (!task.what.trim().is_empty())
            .then(|| reading(c).child(markdown(&format!("plan-task-{}-what", task.n), &task.what)));
        div()
            .flex()
            .flex_col()
            .child(page_top(&task.name, String::new(), c).children(what))
            .children((!own.is_empty()).then(|| section("How it looks", None, c).child(self.looks_of(&own, c, cx))))
            .children(self.subtasks(task.n, &task.subtasks, false, c, cx))
            .children(Self::done_when(task.n, &task.done, false, c))
            .children(
                (!before.is_empty()).then(|| section("Starts after", None, c).child(Self::task_rows(&before, c, cx))),
            )
    }
}
