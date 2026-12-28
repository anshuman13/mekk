// A task of today on Home, with its ring.
use gpui_kit::prelude::*;
use gpui_kit::*;
use hubstore::sync::Row;

use super::day::Entry;
use super::rules::has_time;
use super::today::Today;
use super::{Home, OpenTask, TickTask};
use crate::hub::look;
use crate::hub::tasks::line::{Facts, facts};
use crate::hub::tasks::parts::task_title;
use crate::theme::{Colors, Theme, keys, kit, tokens};
use crate::time::{clock, day_start, day_word};

pub fn column() -> Div {
    kit::column().max_w(tokens::W_READING).pt(tokens::SPACE_24).gap_0()
}

pub fn lined(row: impl IntoElement, c: &Colors) -> AnyElement {
    div().border_b_1().border_color(c.border).child(row).into_any_element()
}

impl Home {
    pub(super) fn check(id: impl Into<ElementId>, r: &Row, c: &Colors, cx: &mut Context<Self>) -> Stateful<Div> {
        let r = r.clone();
        div()
            .id(id)
            .flex_none()
            .role(Role::CheckBox)
            .aria_label("Done")
            .cursor_pointer()
            .child(look::ring(false, c))
            .on_click(cx.listener(move |h, _, _, cx| {
                cx.stop_propagation();
                h.tick(&r, cx);
            }))
    }

    // Enter or a click opens it, and `d` ticks a task while it has the keys.
    pub(super) fn entry(&self, e: &Entry, t: &Today, now: i64, cx: &mut Context<Self>) -> Option<AnyElement> {
        let c = Theme::of(cx).c;
        let id = |part: &str| ElementId::Name(format!("home-{part}-{}", e.key).into());
        let r = t.tasks.get(&e.key)?;
        let end = if t.unsaved.contains(&e.key) {
            Some(("Not saved".to_owned(), c.err))
        } else if e.at < day_start(now) {
            Some((format!("Due {}", day_word(e.at, now)), c.err))
        } else {
            has_time(Some(e.at)).then(|| (clock(e.at), c.fg_muted))
        };
        let (ticked, open) = (r.clone(), r.clone());
        let row = look::line(id("task"), &c)
            .cursor_pointer()
            .child(Self::check(id("done"), r, &c, cx))
            .child(look::name(task_title(r), &c))
            .children(facts(r, Facts::default(), &c))
            .children(end.map(|(text, tone)| look::fact(text, tone)));
        Some(
            keys::stop(row, &c, cx)
                .on_action(cx.listener(move |h, _: &TickTask, _, cx| h.tick(&ticked, cx)))
                .on_click(cx.listener(move |_, _, _, cx| cx.emit(OpenTask(open.clone()))))
                .into_any_element(),
        )
    }

    pub(super) fn is_planned(&self, t: &Today) -> bool {
        t.tasks.values().any(|r| self.has_planned(r))
    }

    // A row's key as the tests and a chat name it.
    pub(super) fn rows_state(t: &Today) -> Vec<String> {
        let d = &t.day;
        let all = d.late.iter().chain(&d.before).chain(&d.after).chain(&d.any);
        all.map(|e| e.key.clone()).collect()
    }
}
