// The morning brief, which Home shows until you start the day, and the cards that only the brief has.
use gpui_kit::prelude::*;
use gpui_kit::*;
use hubstore::sync::{Row, text};
use serde_json::Value;

use super::first::{Kind, Need, REFUSED};
use super::list::lined;
use super::rules::{Line, last_read, left, lines, nothing_waits};
use super::today::{Today, span_of};
use super::top::{fault_words, foot, is_fault, plain, press, small, words};
use super::trouble::CALENDAR;
use super::{Home, OpenTask, View};
use crate::hub::rows::meeting_title;
use crate::hub::tasks::actions::{Deed, due_patch};
use crate::hub::tasks::parts::task_title;
use crate::hub::undo::Change;
use crate::theme::Colors;
use crate::theme::press::edged;
use crate::theme::{Theme, keys, kit, tokens};
use crate::time::{at_hour, at_time, clock, day_start, now_ms};
use tilework_gpui::Button;

const HELLO: &str = "Good morning";
const NOON: i8 = 12;
// How long the brief is waited for.
const BRIEF_WAIT: i64 = 15_000;
const NOTICE_W: Pixels = px(220.);

impl Home {
    // The things of today's brief, until each is handled.
    pub(super) fn brief_lines(t: &Today) -> Vec<Line> {
        lines(t.briefs.iter().map(|b| text(b, "rows")))
    }

    // The brief as Home shows it until you start the day. None when the day has begun or there is no brief.
    pub(super) fn brief_page(&self, t: &Today, order: &[String], now: i64, cx: &mut Context<Self>) -> Option<Div> {
        let refused = order.first().is_some_and(|k| k == REFUSED);
        if t.briefs.is_empty() || refused || self.kept.started == day_start(now) {
            return None;
        }
        let all = Self::brief_lines(t);
        if all.is_empty() {
            // An older hub gives no lines, though it has things to say.
            let quiet = t.briefs.iter().all(|b| matches!(text(b, "rows"), "" | "[]"));
            let shows = quiet && order.is_empty() && !t.day.is_empty() && now < at_hour(now, 0, NOON);
            return shows.then(|| Self::quiet_page(t, now, cx));
        }
        let left = left(
            &all,
            |l| order.contains(&self.card_key(l, cx)),
            &self.waiting_titles(cx),
        );
        if left.is_empty() {
            return None;
        }
        let c = Theme::of(cx).c;
        let rows = left.iter().enumerate().map(|(i, l)| {
            let card = self.card_key(l, cx);
            let row = keys::stop(kit::row(("home-brief", i), &c), &c, cx)
                .debug_selector(|| format!("home-brief-{i}"))
                .mx(-kit::ROW_PAD)
                .rounded(tokens::R_ROW)
                .child(two_lines(l, &c))
                .child(kit::icon("chevron-right", tokens::ICON, c.fg_muted))
                .on_click(cx.listener(move |h, _, window, cx| h.start(Some(card.clone()), window, cx)));
            lined(row, &c)
        });
        let rows: Vec<AnyElement> = rows.collect();
        let start = press("home-start", "Start", Button::primary, false, cx, |h, window, cx| {
            h.start(None, window, cx);
        });
        let page = div()
            .flex()
            .flex_col()
            .child(hello(&c))
            .children(self.not_read(now, &c, cx))
            .children(rows)
            .child(foot([start]));
        Some(page)
    }

    // While Home is read: the day is not started and has a brief, or it is morning and nothing was ever read here.
    pub(super) fn greets(&self, t: &Today, now: i64, cx: &App) -> bool {
        let hub = self.hub.read(cx);
        let blank = hub.synced_at.is_none() && hub.rows("items").is_empty() && hub.rows("briefs").is_empty();
        let brief = !Self::brief_lines(t).is_empty();
        self.kept.started != day_start(now) && (brief || (blank && now < at_hour(now, 0, NOON)))
    }

    fn quiet_page(t: &Today, now: i64, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let meetings = t.all.iter().map(|m| (meeting_title(m), span_of(m).0));
        let all = press("home-all", "All of today", edged, false, cx, |h, window, cx| {
            h.start(None, window, cx);
            h.show(View::Today, window, cx);
        });
        words(HELLO, nothing_waits(meetings, now), &c)
            .pt(tokens::SPACE_4)
            .child(foot([all]))
    }

    // The day begins, with the card `first` on top when one was clicked.
    fn start(&mut self, first: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let now = now_ms();
        self.kept.started = day_start(now);
        self.kept.save(now);
        self.chosen = first;
        self.show(View::Now, window, cx);
        // The message of the morning goes from the other devices.
        let api = self.hub.read(cx).api();
        cx.background_spawn(async move {
            if let Err(e) = api.morning_opened() {
                log::warn!("the message of the morning stays on the other devices: {e}");
            }
        })
        .detach();
    }

    // Opened from the message of the morning, which can come before the brief itself.
    pub fn go(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.start(None, window, cx);
        self.going = Some(now_ms());
        self.hub.update(cx, |hub, cx| hub.sync(cx));
        self.read_others(cx);
    }

    pub(super) fn awaits_brief(&mut self, t: &Today, now: i64, cx: &App) -> bool {
        let Some(since) = self.going else { return false };
        let hub = self.hub.read(cx);
        let read = hub.synced_at.is_some_and(|at| at >= since) || hub.unsynced.is_some();
        if read || !Self::brief_lines(t).is_empty() || now - since > BRIEF_WAIT {
            self.going = None;
        }
        self.going.is_some()
    }

    // What could not be read, so it may be missing from the brief, with the button that mends it.
    fn not_read(&self, now: i64, c: &Colors, cx: &mut Context<Self>) -> Option<Div> {
        let r = self.setup.read(cx).rows().iter().find(|r| is_fault(r))?.clone();
        let calendar = r.id.strip_prefix(CALENDAR).zip(self.checked(&r, cx));
        let (head, line) = match calendar {
            Some((profile, at)) => (
                last_read(profile, at, now),
                "A meeting made since then is missing here.".to_owned(),
            ),
            None => fault_words(&r, None),
        };
        let act = self.setup.update(cx, |s, cx| s.act_quiet(&r, c, cx));
        let notice = kit::notice(c)
            .child(kit::icon("error", tokens::ICON_ROW, c.err))
            .child(div().flex_1().min_w(NOTICE_W).text_color(c.fg_strong).child(head))
            .child(act);
        let line = (!line.is_empty()).then(|| small(line, c.fg_muted).pt(tokens::SPACE_6));
        Some(div().pb(tokens::SPACE_12).child(notice).children(line))
    }

    // Gives what the brief names its place there. A task that is only due today, a chat on another Mac and what ended
    // are cards because the brief has them.
    pub(super) fn by_brief(&self, needs: &mut Vec<Need>, t: &Today, cx: &App) {
        for l in Self::brief_lines(t) {
            let key = self.card_key(&l, cx);
            let due = l.key.strip_prefix("task:").and_then(|k| t.tasks.get(k));
            // One that has its time is planned.
            let open = due.filter(|r| l.slot.is_none_or(|s| at_time(r.get("at")) != Some(s.0)));
            let kind = open.map(|_| Kind::Due).or_else(|| self.other_kind(&l.key, cx));
            if let Some(kind) = kind.filter(|_| !needs.iter().any(|n| n.key == key)) {
                needs.push(plain(key.clone(), kind, 0));
            }
            if let Some(need) = needs.iter_mut().find(|x| x.key == key) {
                need.brief = Some(l.n);
            }
        }
    }

    // A task of the brief that is due today.
    pub(super) fn due_top(&self, r: &Row, l: &Line, now: i64, rests: bool, c: &Colors, cx: &mut Context<Self>) -> Div {
        let title = task_title(r);
        let later = self.later("home-later", Vec::new(), title.clone(), vec![r.clone()], None, cx);
        let slot = l.slot.filter(|s| s.0 > now);
        let look = if slot.is_some() { Button::quiet } else { Button::primary };
        let row = r.clone();
        let open = press("home-task", "Open", look, rests, cx, move |_, _, cx| {
            cx.emit(OpenTask(row.clone()));
        });
        let keep = slot.map(|(from, to)| {
            let (row, name) = (r.clone(), title.clone());
            let label = format!("Keep {} for it", clock(from));
            press("home-keep", label, Button::primary, rests, cx, move |h, _, cx| {
                let patch = Value::Object(due_patch(Some(from), now_ms()));
                let deed = Deed {
                    said: format!("{} to {} is kept for {name}", clock(from), clock(to)),
                    changes: vec![Change::new("items", &row, patch)],
                };
                h.act(deed, cx);
            })
        });
        words(title, l.why.clone(), c).child(foot(later.into_iter().chain([open]).chain(keep)))
    }
}

pub(super) fn hello(c: &Colors) -> Div {
    kit::item_title(HELLO, c).pt(tokens::SPACE_4).pb(tokens::SPACE_8)
}

// A thing and why it matters today, in full.
fn two_lines(l: &Line, c: &Colors) -> Div {
    let why = (!l.why.is_empty()).then(|| small(l.why.clone(), c.fg_muted));
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .py(tokens::SPACE_4)
        .child(div().text_color(c.fg_strong).child(l.title.clone()))
        .children(why)
}
