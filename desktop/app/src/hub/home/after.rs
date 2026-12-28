// A finished meeting with what came out of it. The phone has the same in MeetingCards.kt.
use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::*;
use hubstore::sync::{Row, parse_times, text};

use super::Home;
use super::inbox::{Parts, foot};
use super::today::span_of;
use crate::format::plural;
use crate::hub::look;
use crate::hub::meetings::rules::{State, actions_of, list_of, meeting_state};
use crate::hub::rows::{key, live, same_event};
use crate::hub::tasks::actions;
use crate::hub::tasks::parts::task_title;
use crate::hub::tasks::when::due_when;
use crate::theme::press::{filled, pill, press};
use crate::theme::{Colors, tokens};
use crate::time::{at_time, now_ms};
use tilework_gpui::Checkbox;

const DAY: i64 = 24 * 3_600_000;

pub struct After {
    pub meeting: Row,
    // Those for you. The ones Mordin was sure of are tasks already.
    actions: Vec<Row>,
}

impl After {
    pub fn key(&self) -> String {
        format!("after:{}", key(&self.meeting))
    }

    pub fn ended(&self) -> i64 {
        span_of(&self.meeting).1
    }

    pub fn to_add(&self) -> Vec<Row> {
        let new = |r: &&Row| text(r, "status") == "suggested";
        self.actions.iter().filter(new).cloned().collect()
    }
}

// The meetings whose summary came in the last day.
pub fn after(meetings: &[Row], items: &[Row], now: i64) -> Vec<After> {
    let ready = |m: &&Row| {
        let ended = span_of(m).1;
        let at = parse_times(m.get("field_times")).get("summary").copied();
        ended > 0
            && ended <= now
            && now - at.unwrap_or(ended) < DAY
            && !text(m, "summary").trim().is_empty()
            && meeting_state(m, now) == State::Done
    };
    let mut ended: Vec<&Row> = live(meetings).filter(ready).collect();
    // The actions of a meeting on both calendars belong to work.
    ended.sort_by_key(|m| text(m, "profile") != "work");
    let mut once: Vec<&Row> = Vec::new();
    for m in ended {
        if !once.iter().any(|k| same_event(k, m)) {
            once.push(m);
        }
    }
    let mine = |r: &Row| matches!(text(r, "status"), "suggested" | "open") && text(r, "assignee").trim().is_empty();
    once.into_iter()
        .map(|m| After {
            meeting: m.clone(),
            actions: actions_of(items, m).into_iter().filter(mine).collect(),
        })
        .filter(|a| !a.actions.is_empty() || !list_of(text(&a.meeting, "decisions")).is_empty())
        .collect()
}

impl Home {
    pub(super) fn after_parts(
        &self,
        k: &str,
        now: i64,
        rests: bool,
        c: &Colors,
        cx: &mut Context<Self>,
    ) -> Option<Parts> {
        let hub = self.hub.read(cx);
        let all = after(hub.rows("meetings"), hub.rows("items"), now);
        let a = all.into_iter().find(|a| a.key() == k)?;
        let to_add = a.to_add();
        let some = !a.actions.is_empty();
        let rows = a
            .actions
            .iter()
            .map(|r| self.action(r, &to_add, now, c, cx))
            .collect::<Vec<_>>();
        let label = if to_add.is_empty() {
            "Already in your tasks"
        } else {
            "Are these yours?"
        };
        let over = |id, label: &'static str, look, add: bool, cx: &mut Context<Self>| {
            let (k, rows) = (k.to_owned(), to_add.clone());
            press(id, label, look, rests, cx, move |h, _, cx| {
                let on = |r: &&Row| !add || !h.left.contains(&key(r));
                let (yes, no): (Vec<&Row>, Vec<&Row>) = rows.iter().partition(on);
                let (yes, no) = (yes.into_iter().cloned().collect(), no.into_iter().cloned().collect());
                h.over(&k, yes, no, add, cx);
            })
        };
        let picked = to_add.iter().any(|r| !self.left.contains(&key(r)));
        let mut buttons = Vec::new();
        if to_add.is_empty() {
            buttons.push(over("home-ok", "OK", filled, true, cx));
        } else {
            if picked {
                buttons.push(over("home-add", "Add these to my tasks", filled, true, cx));
            }
            buttons.push(over("home-not-mine", "None are mine", pill, false, cx));
        }
        buttons.push(div().flex_1().into_any_element());
        buttons.push(Self::open_meeting(key(&a.meeting), cx));
        let body = div()
            .children(some.then(|| look::sect(label, "", c)))
            .children(rows)
            .child(foot(buttons));
        Some(Parts {
            later: Some((Vec::new(), None)),
            body: Some(body),
            ends: vec![],
        })
    }

    fn action(&self, r: &Row, to_add: &[Row], now: i64, c: &Colors, cx: &mut Context<Self>) -> AnyElement {
        let k = key(r);
        let new = to_add.iter().any(|x| key(x) == k);
        let end = if new || to_add.is_empty() {
            at_time(r.get("at")).map_or_else(|| "No date".to_owned(), |at| due_when(at, now))
        } else {
            "Already in your tasks".to_owned()
        };
        let row = look::tall(ElementId::Name(format!("home-action-{k}").into()), c)
            .child(look::name(task_title(r), c))
            .child(look::fact(end, c.fg_muted));
        if !new {
            return row.into_any_element();
        }
        let on = !self.left.contains(&k);
        let label = task_title(r);
        let tick = cx.listener(move |h, _: &bool, _, cx| {
            if !h.left.remove(&k) {
                h.left.insert(k.clone());
            }
            cx.notify();
        });
        let tick = Checkbox::new(ElementId::Name(format!("home-tick-{}", key(r)).into()), "", on).on_change(tick);
        div()
            .id(ElementId::Name(format!("home-mine-{label}").into()))
            .flex()
            .items_center()
            .gap(tokens::SPACE_8)
            .aria_label(label)
            .child(tick)
            .child(div().flex_1().min_w_0().child(row))
            .into_any_element()
    }

    // You are done with a meeting: its actions become tasks or go, and it stays away. Undo brings both back.
    pub(super) fn over(&mut self, k: &str, yes: Vec<Row>, no: Vec<Row>, add: bool, cx: &mut Context<Self>) {
        let now = now_ms();
        let said = match (add, yes.len()) {
            (true, 0) => "Read".to_owned(),
            (true, 1) => "Added to your tasks".to_owned(),
            (true, n) => format!("Added {} to your tasks", plural(n, "task")),
            (false, _) => "Your tasks are up to date".to_owned(),
        };
        let (yes, no) = if add { (yes, no) } else { (Vec::new(), yes) };
        let deeds = yes.iter().map(actions::accept).chain(no.iter().map(actions::dismiss));
        let changes: Vec<_> = deeds.flat_map(|d| d.changes).collect();
        let (home, hub, gone) = (cx.weak_entity(), self.hub.downgrade(), k.to_owned());
        let undone = changes.clone();
        let back = move |cx: &mut App| {
            let _ = hub.update(cx, |hub, cx| hub.take_back(undone.clone(), cx));
            let _ = home.update(cx, |h, cx| {
                h.kept.over.remove(&gone);
                h.kept.save(now_ms());
                cx.notify();
            });
        };
        // While it is still in the list, so its words stay.
        self.say_done(k, said, Some(Rc::new(back)), cx);
        self.kept.over.insert(k.to_owned(), now + DAY);
        self.kept.save(now);
        self.left.clear();
        self.hub.update(cx, |hub, cx| hub.apply(&changes, cx));
        cx.notify();
    }
}
