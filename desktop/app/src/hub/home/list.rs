// The list of today: late tasks first, then the meetings and tasks of the day in their order.
use gpui_kit::prelude::*;
use gpui_kit::*;
use hubstore::sync::Row;
use tilework_gpui::{Button, GroupHeader};

use super::day::Entry;
use super::rules::has_time;
use super::today::{Today, span_of};
use super::{Home, NewTask, OpenMeeting, OpenTask, TickTask};
use crate::hub::look;
use crate::hub::meetings::rules::people_of;
use crate::hub::rows::{call_link, meeting_title};
use crate::hub::tasks::line::{Facts, facts};
use crate::hub::tasks::pages::day_name;
use crate::hub::tasks::parts::task_title;
use crate::theme::press::{filled, on, pill, press};
use crate::theme::{Colors, Theme, keys, kit, tokens};
use crate::time::{clock, day_end, day_start, day_word, now_ms};

const LOADING: usize = 6;
pub(super) const LATE: &str = "Late";

pub fn column() -> Div {
    kit::column().max_w(tokens::W_READING).pt(tokens::SPACE_24).gap_0()
}

pub fn lined(row: impl IntoElement, c: &Colors) -> AnyElement {
    div().border_b_1().border_color(c.border).child(row).into_any_element()
}

pub fn row(id: impl Into<ElementId>, c: &Colors) -> Stateful<Div> {
    kit::row(id, c)
        .min_h(tokens::ROW_H)
        .mx(-kit::ROW_PAD)
        .rounded(tokens::R_ROW)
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

    fn meeting_el(&self, m: &Row, e: &Entry, next: bool, c: &Colors, cx: &mut Context<Self>) -> AnyElement {
        let k = e.key.clone();
        let join = call_link(m).filter(|_| next).map(|url| {
            let k = k.clone();
            let join = on(cx, move |h, _, cx| {
                cx.open_url(&url);
                h.kept.joined.insert(k.clone(), now_ms());
                h.kept.save(now_ms());
            });
            Button::new("home-join", "Join").round().on_click(move |_, window, cx| {
                cx.stop_propagation();
                join(window, cx);
            })
        });
        let who = people_of(m).into_iter().next().map(|p| look::face(&p));
        let over = e.over;
        let row = look::line(ElementId::Name(format!("home-meeting-{k}").into()), c)
            .cursor_pointer()
            .when(over, |d| d.opacity(tokens::OFF))
            .child(kit::icon("calendar", tokens::ICON_ROW, c.fg_muted))
            .child(look::name(meeting_title(m), c))
            .children(join)
            .children(who)
            .child(look::fact(clock(e.at), c.fg_muted));
        keys::stop(row, c, cx)
            .on_click(cx.listener(move |_, _, _, cx| cx.emit(OpenMeeting(k.clone()))))
            .into_any_element()
    }

    // Enter or a click opens it, and `d` ticks a task while it has the keys.
    fn entry(&self, e: &Entry, t: &Today, next: Option<&str>, now: i64, cx: &mut Context<Self>) -> Option<AnyElement> {
        let c = Theme::of(cx).c;
        if e.meeting {
            let m = t.meeting(&e.key)?;
            return Some(self.meeting_el(m, e, next == Some(e.key.as_str()), &c, cx));
        }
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

    // "Tomorrow starts at 09:00 with your weekly talk with Mona."
    fn first_after(t: &Today, now: i64) -> String {
        let end = day_end(now);
        let next = t.all.iter().find(|m| span_of(m).0 >= end);
        next.map_or_else(String::new, |m| {
            let at = span_of(m).0;
            format!(
                " {} starts at {} with {}.",
                day_name(at, now),
                clock(at),
                meeting_title(m)
            )
        })
    }

    fn nothing_today(t: &Today, now: i64, c: &Colors, cx: &Context<Self>) -> Div {
        let new = press("home-first", "New task", filled, false, cx, |_, _, cx| cx.emit(NewTask));
        let line = format!("No meetings and no tasks today.{}", Self::first_after(t, now));
        look::nothing("stack", "Nothing for today", line, [new], c)
    }

    pub(super) fn day_page(&mut self, now: i64, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let t = self.with_unsaved(now, cx).unwrap_or_else(|| self.now(cx));
        let plan = (!t.tasks.is_empty()).then(|| {
            let label = if self.is_planned(&t) {
                "Change the plan"
            } else {
                "Plan my day"
            };
            press(
                "plan-day",
                label,
                |b| pill(b).icon("history"),
                false,
                cx,
                |h, _, cx| h.open_plan(cx),
            )
        });
        let head = look::head("home", "Home", &c).children(plan);
        let page = look::page()
            .child(head)
            .children(look::not_synced(&self.hub, "Your day", &c, cx))
            .children(self.unsaved_el(&t, &c, cx));
        let hub = self.hub.read(cx);
        if hub.reading() && t.day.is_empty() {
            let bars = kit::loading_lines("home-loading", LOADING);
            return page.child(div().px(tokens::SPACE_16).child(bars));
        }
        if t.day.is_empty() {
            return page.child(Self::nothing_today(&t, now, &c, cx));
        }
        let d = &t.day;
        let today: Vec<&Entry> = d.before.iter().chain(&d.after).chain(&d.any).collect();
        let mut meetings = today.iter().filter(|e| e.meeting && !e.over);
        let next = meetings.find(|e| t.meeting(&e.key).and_then(call_link).is_some());
        let next = next.map(|e| e.key.clone());
        let mut list = div()
            .id("home-list")
            .debug_selector(|| "home-list".into())
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .py(tokens::SPACE_8);
        let around = |head: GroupHeader| div().flex_none().px(tokens::SPACE_8).child(head);
        if !d.late.is_empty() {
            let fold = on(cx, |h, _, cx| {
                h.late_shut = !h.late_shut;
                cx.notify();
            });
            let head = GroupHeader::new("home-late", LATE)
                .mark("mark-dashed", c.fg_muted)
                .count(d.late.len())
                .on_fold(!self.late_shut, move |_, window, cx| fold(window, cx));
            list = list.child(around(head));
            if !self.late_shut {
                list = list.children(d.late.iter().filter_map(|e| self.entry(e, &t, None, now, cx)));
            }
        }
        let add = on(cx, |_, _, cx| cx.emit(NewTask));
        let head = GroupHeader::new("home-today", "Today")
            .mark("mark-half", c.mark_going)
            .tinted()
            .on_add("New task", move |_, window, cx| add(window, cx));
        let rows: Vec<AnyElement> = today
            .into_iter()
            .filter_map(|e| self.entry(e, &t, next.as_deref(), now, cx))
            .collect();
        page.child(list.child(around(head)).children(rows))
    }

    fn is_planned(&self, t: &Today) -> bool {
        t.tasks.values().any(|r| self.has_planned(r))
    }

    // A row's key as the tests and a chat name it.
    pub(super) fn rows_state(t: &Today) -> Vec<String> {
        let d = &t.day;
        let all = d.late.iter().chain(&d.before).chain(&d.after).chain(&d.any);
        all.map(|e| e.key.clone()).collect()
    }
}
