// Plan my day: the window with a time for each task between the meetings, and what saving them did.
use std::collections::HashMap;

use gpui_kit::prelude::*;
use gpui_kit::*;
use hubstore::sync::{Row, text};
use serde_json::{Value, json};

use super::plan::{ASKED, DEFAULT_MIN, HOUR_MIN, Job, MINUTE, On, Plan, Slot, Span, not_saved, plan, short_length};
use super::rules::has_time;
use super::today::{Today, due_of, span_of, today};
use super::{Home, Ticked};
use crate::hub::look;
use crate::hub::plan::estimate_min;
use crate::hub::rows::{deleted, key};
use crate::hub::tasks::actions::{Deed, due_patch};
use crate::hub::tasks::parts::{task_title, with_minutes};
use crate::hub::undo::Change;
use crate::theme::menu::{self, Entry};
use crate::theme::press::on;
use crate::theme::{Colors, Theme, kit, tokens};
use crate::time::{MORNING, at_hour, at_time, clock, day_end, day_start, now_ms};
use tilework_gpui::{Button, Modal};

const TIME_W: Pixels = px(44.);
const PLAN_W: Pixels = px(560.);
const PLAN_H: Pixels = px(440.);

// What was said on the page, which is over with the day, and what could not be saved.
#[derive(Default)]
pub struct Planning {
    day: i64,
    today: super::plan::Said,
    next: super::plan::Said,
    pub(super) failed: Vec<Change>,
}

impl Planning {
    fn said(&mut self, on: On) -> &mut super::plan::Said {
        let day = day_start(now_ms());
        if self.day != day {
            *self = Self { day, ..Self::default() };
        }
        match on {
            On::Today => &mut self.today,
            On::Tomorrow => &mut self.next,
        }
    }
}

fn minutes_of(r: &Row) -> Option<i64> {
    estimate_min(text(r, "title"))
}

// What the plan goes around: the meetings of the day, and tasks that have their time on another day than today.
fn around(t: &Today, items: &[Row], day: i64) -> Vec<Span> {
    let end = day_end(day);
    let open = |r: &&Row| !deleted(r) && text(r, "status") == "open" && !t.tasks.contains_key(&key(r));
    let tasks = items.iter().filter(open).filter_map(|r| {
        let at = due_of(r).filter(|at| has_time(Some(*at)))?;
        Some((at, at + minutes_of(r).unwrap_or(DEFAULT_MIN) * MINUTE))
    });
    let on_day = |s: &Span| s.0 < end && s.1.max(s.0 + 1) > day_start(day);
    t.all.iter().map(span_of).chain(tasks).filter(on_day).collect()
}

impl Home {
    // The tasks of today in the order of the list.
    fn jobs(&self, t: &Today, on: On, now: i64) -> Vec<Job> {
        let d = &t.day;
        let all = d.late.iter().chain(&d.before).chain(&d.after).chain(&d.any);
        all.filter(|e| !e.meeting)
            .filter_map(|e| {
                let set = on == On::Today && has_time(Some(e.at)) && e.at >= day_start(now);
                let row = t.tasks.get(&e.key)?;
                // One that got an hour of it still has that while it has the time.
                let hour = set && self.kept.has_hour(&e.key, e.at);
                Some(Job {
                    key: e.key.clone(),
                    at: set.then_some(e.at),
                    min: if hour {
                        Some(HOUR_MIN)
                    } else {
                        minutes_of(row).or(Some(DEFAULT_MIN))
                    },
                })
            })
            .collect()
    }

    fn planned(&self, t: &Today, on: On, now: i64, cx: &App) -> Plan {
        let day = on.day(now);
        let around = around(t, self.hub.read(cx).rows("items"), day);
        let none = super::plan::Said::default();
        let said = match on {
            _ if self.planning.day != day_start(now) => &none,
            On::Today => &self.planning.today,
            On::Tomorrow => &self.planning.next,
        };
        plan(&self.jobs(t, on, now), said, &around, day, now)
    }

    // Whoever was taken out before is asked about again.
    pub(super) fn open_plan(&mut self, cx: &mut Context<Self>) {
        self.planning.said(On::Today).out.clear();
        self.plan_on = Some(On::Today);
        cx.notify();
    }

    pub(super) fn close_plan(&mut self, cx: &mut Context<Self>) {
        self.plan_on = None;
        cx.notify();
    }

    pub(super) fn has_planned(&self, r: &Row) -> bool {
        at_time(r.get("at")).is_some_and(|at| self.kept.has_planned(&key(r), at))
    }

    // Takes one out, or puts it back.
    fn leave_out(&mut self, k: &str, on: On, out: bool, cx: &mut Context<Self>) {
        let said = self.planning.said(on);
        said.out.retain(|x| x != k);
        if out {
            said.out.push(k.to_owned());
        }
        cx.notify();
    }

    fn say_length(&mut self, r: &Row, min: i64, cx: &mut Context<Self>) {
        let title = match text(r, "title") {
            "" => task_title(r),
            title => title.to_owned(),
        };
        self.edit(r, json!({ "title": with_minutes(&title, Some(min)) }), cx);
        cx.notify();
    }

    // Saves the times that were on the page. Who is not for today or finds no room goes to tomorrow, without a time.
    fn put_in(&mut self, slots: &[Slot], long: &[String], on: On, cx: &mut Context<Self>) {
        let now = now_ms();
        let t = self.now(cx);
        let edit = |k: &str, at: i64| {
            let r = t.tasks.get(k).filter(|r| at_time(r.get("at")) != Some(at))?;
            Some(Change::new("items", r, Value::Object(due_patch(Some(at), now))))
        };
        let out = match on {
            On::Today => std::mem::take(&mut self.planning.today.out),
            On::Tomorrow => Vec::new(),
        };
        let out: Vec<String> = match on {
            On::Today => out.into_iter().chain(long.iter().cloned()).collect(),
            On::Tomorrow => out,
        };
        let times = slots.iter().filter_map(|s| edit(&s.key, s.at));
        let gone = out.iter().filter_map(|k| edit(k, at_hour(now, 1, MORNING)));
        let changes: Vec<Change> = times.chain(gone).collect();
        let hours = &self.planning.said(on).hours;
        let hours: HashMap<String, i64> = slots
            .iter()
            .filter(|s| hours.contains(&s.key))
            .map(|s| (s.key.clone(), s.at))
            .collect();
        let had = |(k, r): (&String, &Row)| Some((k.clone(), at_time(r.get("at"))?));
        let had: HashMap<String, i64> = t.tasks.iter().filter_map(had).collect();
        self.kept.put_hours(&had, hours);
        if on == On::Today {
            // One that had its time before the plan does not count, as it has it after Undo too.
            let new = |s: &&Slot| changes.is_empty() || changes.iter().any(|c| key(&c.row) == s.key);
            let planned = slots.iter().filter(|s| new(s) || self.kept.has_planned(&s.key, s.at));
            let planned = planned.map(|s| (s.key.clone(), s.at)).collect();
            self.kept.put_planned(&had, planned);
        }
        self.kept.save(now);
        self.save_plan(changes, slots.len(), on, cx);
        self.plan_on = None;
        cx.notify();
    }

    // `n` tasks have their time once all of `changes` are saved.
    fn save_plan(&mut self, changes: Vec<Change>, n: usize, on: On, cx: &mut Context<Self>) {
        self.planning.failed.clear();
        let end = day_end(now_ms());
        let is_for = move |c: &&Change| on == On::Tomorrow || at_time(c.patch.get("at")).is_some_and(|at| at < end);
        let saved = self.hub.update(cx, |h, cx| h.apply_each(changes, cx));
        cx.spawn(async move |this, cx| {
            let (done, failed) = saved.await;
            let _ = this.update(cx, |h, cx| {
                let n = n.saturating_sub(failed.iter().filter(is_for).count());
                let moved = done.iter().filter(|c| !is_for(c)).count();
                h.planning.failed = failed;
                if n + moved > 0 {
                    cx.emit(Ticked(Deed {
                        said: on.done(n, moved),
                        changes: done,
                    }));
                }
                cx.notify();
            });
        })
        .detach();
    }

    // Today as it was planned, with the times that could not be saved.
    pub(super) fn with_unsaved(&self, now: i64, cx: &App) -> Option<Today> {
        let failed = &self.planning.failed;
        if failed.is_empty() || self.planning.day != day_start(now) {
            return None;
        }
        let hub = self.hub.read(cx);
        let mut items = hub.rows("items").to_vec();
        for r in &mut items {
            let ours = failed.iter().find(|c| key(&c.row) == key(r));
            let at = ours.and_then(|c| c.patch.get("at"));
            if let Some(at) = at.filter(|at| at_time(Some(at)).is_some_and(|at| at < day_end(now))) {
                r.insert("at".into(), at.clone());
            }
        }
        let mut t = today(&items, hub.rows("meetings"), hub.rows("briefs"), now);
        t.unsaved = failed
            .iter()
            .map(|c| key(&c.row))
            .filter(|k| t.tasks.contains_key(k))
            .collect();
        Some(t)
    }

    pub(super) fn unsaved_el(&self, t: &Today, c: &Colors, cx: &mut Context<Self>) -> Option<Div> {
        let failed = self.planning.failed.iter().filter(|c| t.unsaved.contains(&key(&c.row)));
        let failed: Vec<Change> = failed.cloned().collect();
        let names: Vec<String> = failed.iter().map(|c| task_title(&c.row)).collect();
        (!names.is_empty()).then(|| {
            let retry = kit::button("plan-retry", "Retry", c).on_click(cx.listener(move |h, _, _, cx| {
                let end = day_end(now_ms());
                let today = |c: &&Change| at_time(c.patch.get("at")).is_some_and(|at| at < end);
                h.save_plan(failed.clone(), failed.iter().filter(today).count(), On::Today, cx);
            }));
            let words = div().flex_1().min_w(px(200.)).text_color(c.fg).child(not_saved(&names));
            div()
                .flex_none()
                .px(tokens::SPACE_8)
                .pt(tokens::SPACE_8)
                .child(kit::notice(c).child(words).child(retry))
        })
    }

    // Plan my day, over the page: a time for each task between the meetings, its length, and a cross to leave it out.
    pub(super) fn plan_window(&mut self, now: i64, cx: &mut Context<Self>) -> Option<Modal> {
        let on = self.plan_on?;
        let c = Theme::of(cx).c;
        let t = self.now(cx);
        let close = cx.listener(|h, _: &ClickEvent, _, cx| h.close_plan(cx));
        let modal = Modal::new("plan", on.title(), close).width(PLAN_W);
        let plan = self.planned(&t, on, now, cx);
        if let Some(why) = plan.full {
            let next = press_button("plan-next", "Plan tomorrow instead", cx, |h, cx| {
                h.planning.said(On::Tomorrow).out.clear();
                h.plan_on = Some(On::Tomorrow);
                cx.notify();
            });
            let modal = modal.child(div().text_color(c.fg_muted).child(why));
            return Some(if on == On::Today {
                modal.button(next.primary())
            } else {
                modal
            });
        }
        let mut rows: Vec<AnyElement> = Vec::new();
        for s in &plan.slots {
            rows.extend(t.tasks.get(&s.key).map(|r| Self::slot_el(s, r, on, &c, cx)));
        }
        let out = self.planning.said(on).out.clone();
        rows.extend(
            out.iter()
                .filter_map(|k| Some(Self::out_el(t.tasks.get(k)?, on, &c, cx))),
        );
        let long: Vec<String> = plan.long.iter().map(|l| l.0.clone()).collect();
        let names = long.iter().filter_map(|k| t.tasks.get(k)).map(task_title);
        let names: Vec<String> = names.collect();
        let no_room = (!names.is_empty()).then(|| {
            let (it, goes) = if names.len() == 1 {
                ("It", "goes")
            } else {
                ("They", "go")
            };
            let line = match on {
                On::Today => format!("No room for: {}. {it} {goes} to tomorrow.", names.join(", ")),
                On::Tomorrow => format!("No room for: {}.", names.join(", ")),
            };
            div()
                .pt(tokens::SPACE_12)
                .text_size(tokens::TEXT_META)
                .text_color(c.fg_muted)
                .child(line)
        });
        let slots = plan.slots;
        let none = slots.is_empty() && out.is_empty() && long.is_empty();
        let label = match on {
            On::Today => "Put these in my day",
            On::Tomorrow => "Put these in tomorrow",
        };
        // The times in the window are the ones that are saved, also when a minute went by.
        let put = press_button("plan-put", label, cx, move |h, cx| h.put_in(&slots, &long, on, cx));
        let list = div()
            .id("plan-list")
            .flex()
            .flex_col()
            .max_h(PLAN_H)
            .overflow_y_scroll()
            .children(rows);
        Some(
            modal
                .child(div().child(list).children(no_room))
                .button(put.primary().disabled(none)),
        )
    }

    fn slot_el(s: &Slot, r: &Row, on: On, c: &Colors, cx: &mut Context<Self>) -> AnyElement {
        let k = s.key.clone();
        let min = s.min.unwrap_or(DEFAULT_MIN);
        let mut lengths = ASKED.to_vec();
        if !lengths.contains(&min) {
            lengths.push(min);
            lengths.sort_unstable();
        }
        let entries = lengths.into_iter().map(|n| {
            let (home, r) = (cx.weak_entity(), r.clone());
            Entry::toggle(short_length(n), n == min, move |_, cx| {
                let _ = home.update(cx, |h, cx| h.say_length(&r, n, cx));
            })
        });
        let id = |part: &str| SharedString::from(format!("plan-{part}-{k}"));
        let length = menu::choose(id("length"), entries.collect());
        let out = k.clone();
        let cross = kit::icon_button(id("out"), "Not today", "close", c)
            .debug_selector(|| "plan-out".into())
            .on_click(cx.listener(move |h, _, _, cx| h.leave_out(&out, on, true, cx)));
        Self::plan_row(clock(s.at), c)
            .child(look::name(task_title(r), c))
            .child(length)
            .child(cross)
            .into_any_element()
    }

    fn out_el(r: &Row, on: On, c: &Colors, cx: &mut Context<Self>) -> AnyElement {
        let k = key(r);
        let back = press_button(format!("plan-back-{k}"), "Put it back", cx, move |h, cx| {
            h.leave_out(&k, on, false, cx);
        });
        Self::plan_row(String::new(), c)
            .child(look::name(task_title(r), c).text_color(c.fg_muted))
            .child(back.quiet())
            .into_any_element()
    }

    fn plan_row(at: String, c: &Colors) -> Div {
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(tokens::SPACE_8)
            .h(look::ROW)
            .border_b_1()
            .border_color(c.border)
            .text_size(tokens::TEXT_SMALL)
            .child(div().flex_none().w(TIME_W).text_color(c.fg_muted).child(at))
    }

    pub(super) fn plan_state(&self, t: &Today, cx: &App) -> Value {
        let Some(on) = self.plan_on else { return Value::Null };
        let plan = self.planned(t, on, now_ms(), cx);
        let slots = plan.slots.iter().map(|s| json!([s.key, clock(s.at), s.min]));
        json!({
            "slots": slots.collect::<Vec<_>>(),
            "long": plan.long.iter().map(|l| &l.0).collect::<Vec<_>>(),
        })
    }
}

fn press_button(
    id: impl Into<SharedString>,
    label: &'static str,
    cx: &Context<Home>,
    act: impl Fn(&mut Home, &mut Context<Home>) + 'static,
) -> Button {
    let id: SharedString = id.into();
    let act = on(cx, move |h, _, cx| act(h, cx));
    Button::new(id, label).on_click(move |_, window, cx| act(window, cx))
}
