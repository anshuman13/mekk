// The morning brief, the first of what needs you until you start the day.
use gpui_kit::prelude::*;
use gpui_kit::*;
use hubstore::sync::text;
use serde_json::Value;

use super::first::Need;
use super::inbox::{BRIEF, Parts, fault_words, foot, is_fault, need_of, plain, small};
use super::rules::{Line, last_read, left, lines, nothing_waits};
use super::today::{Today, span_of};
use super::trouble::CALENDAR;
use super::{Home, OpenTask};
use crate::hub::look;
use crate::hub::rows::meeting_title;
use crate::hub::tasks::actions::{Deed, due_patch};
use crate::hub::tasks::parts::task_title;
use crate::hub::undo::Change;
use crate::theme::press::{filled, press};
use crate::theme::{Colors, kit, tokens};
use crate::time::{at_hour, at_time, clock, day_start, now_ms};
use tilework_gpui::Button;

const NOON: i8 = 12;
// How long the brief is waited for.
const BRIEF_WAIT: i64 = 15_000;
const NOTICE_W: Pixels = px(220.);

impl Home {
    // The things of today's brief, until each is handled.
    pub(super) fn brief_lines(t: &Today) -> Vec<Line> {
        lines(t.briefs.iter().map(|b| text(b, "rows")))
    }

    // A brief of today with something in it, or a quiet one in the morning.
    pub(super) fn has_brief(&self, t: &Today) -> bool {
        // An older hub gives no lines, though it has things to say.
        let quiet = t.briefs.iter().all(|b| matches!(text(b, "rows"), "" | "[]"));
        let now = now_ms();
        !t.briefs.is_empty()
            && (!Self::brief_lines(t).is_empty() || (quiet && !t.day.is_empty() && now < at_hour(now, 0, NOON)))
    }

    // What of it still waits.
    pub(super) fn brief_left(&self, t: &Today, cx: &App) -> Vec<Line> {
        let titles = self.waiting_titles(cx);
        let open = |l: &Line| {
            if let Some(task) = l.key.strip_prefix("task:") {
                return t.tasks.contains_key(task) || self.item(&l.key, cx).is_some_and(|r| need_of(&r).is_some());
            }
            if l.key.starts_with("chat:") {
                return titles.iter().any(|(chat, _)| l.key == format!("chat:{chat}"));
            }
            true
        };
        left(&Self::brief_lines(t), open, &titles)
    }

    pub(super) fn brief_says(&self, t: &Today, cx: &App) -> String {
        if !self.brief_left(t, cx).is_empty() {
            return String::new();
        }
        let meetings = t.all.iter().map(|m| (meeting_title(m), span_of(m).0));
        nothing_waits(meetings, now_ms())
    }

    pub(super) fn brief_parts(&self, t: &Today, now: i64, c: &Colors, cx: &mut Context<Self>) -> Parts {
        // What ended in the night stands under what needs you today.
        let (ended, first): (Vec<Line>, Vec<Line>) = self
            .brief_left(t, cx)
            .into_iter()
            .partition(|l| l.key.starts_with("failed:") || l.key.starts_with("built:"));
        let mut body = div().children(self.not_read(now, c, cx));
        for (label, lines) in [("First", first), ("Since yesterday", ended)] {
            if lines.is_empty() {
                continue;
            }
            body = body.child(look::sect(label, "", c));
            for l in lines {
                body = body.child(self.brief_row(l, t, now, c, cx));
            }
        }
        let start = press("home-start", "Start the day", filled, false, cx, |h, _, cx| {
            let before = h.kept.started;
            let home = cx.weak_entity();
            let back = move |cx: &mut App| {
                let _ = home.update(cx, |h, cx| {
                    h.kept.started = before;
                    h.kept.save(now_ms());
                    cx.notify();
                });
            };
            h.say_done(BRIEF, "Have a good day".into(), Some(std::rc::Rc::new(back)), cx);
            h.start(cx);
        });
        Parts {
            body: Some(body.child(foot([start]))),
            ..Parts::default()
        }
    }

    // A thing and why it matters today. One that waits here opens beside the list, a task on its own page.
    fn brief_row(&self, l: Line, t: &Today, now: i64, c: &Colors, cx: &mut Context<Self>) -> AnyElement {
        let task = l.key.strip_prefix("task:").and_then(|k| t.tasks.get(k)).cloned();
        let card = self.card_key(&l, cx);
        let icon = match &task {
            Some(_) => "mark-empty",
            None if l.key.starts_with("built:") => "rocket",
            None if l.key.starts_with("failed:") => "error",
            None => "comment",
        };
        // The free time Mordin found for it, until it has it.
        let slot = l.slot.filter(|s| s.0 > now);
        let slot = slot
            .zip(task.clone())
            .filter(|(s, r)| at_time(r.get("at")) != Some(s.0));
        let keep = slot.map(|((from, to), row)| {
            let name = task_title(&row);
            let label = format!("Keep {} for it", clock(from));
            press(
                format!("home-keep-{}", l.key),
                label,
                Button::quiet,
                false,
                cx,
                move |h, _, cx| {
                    let patch = Value::Object(due_patch(Some(from), now_ms()));
                    let deed = Deed {
                        said: format!("{} to {} is kept for {name}", clock(from), clock(to)),
                        changes: vec![Change::new("items", &row, patch)],
                    };
                    h.act(deed, cx);
                },
            )
        });
        let line = div()
            .debug_selector(|| format!("home-brief-{}", l.key))
            .flex_1()
            .min_w_0()
            .child(
                look::tall(ElementId::Name(format!("home-brief-{}", l.key).into()), c)
                    .cursor_pointer()
                    .child(kit::icon(icon, tokens::ICON, c.fg_muted))
                    .child(look::two(l.title.clone(), l.why.clone(), c))
                    .on_click(cx.listener(move |h, _, window, cx| {
                        let listed = h.listed(&h.now(cx), cx).is_some_and(|(keys, _)| keys.contains(&card));
                        match &task {
                            _ if listed => h.choose(Some(card.clone()), window, cx),
                            Some(row) => cx.emit(OpenTask(row.clone())),
                            None => {}
                        }
                    })),
            );
        div()
            .flex()
            .items_center()
            .gap(tokens::SPACE_8)
            .child(line)
            .children(keep)
            .into_any_element()
    }

    // The day begins, and its brief leaves the list.
    fn start(&mut self, cx: &mut Context<Self>) {
        let now = now_ms();
        self.kept.started = day_start(now);
        self.kept.save(now);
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
        self.start(cx);
        self.inbox.later = false;
        self.choose(None, window, cx);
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
        Some(div().pt(tokens::SPACE_16).child(notice).children(line))
    }

    // Gives what the brief names its place there. A chat on another Mac and what ended wait because the brief has them.
    pub(super) fn by_brief(&self, needs: &mut Vec<Need>, t: &Today, cx: &App) {
        for l in Self::brief_lines(t) {
            let key = self.card_key(&l, cx);
            if let Some(kind) = self
                .other_kind(&l.key, cx)
                .filter(|_| !needs.iter().any(|n| n.key == key))
            {
                needs.push(plain(key.clone(), kind, 0));
            }
            if let Some(need) = needs.iter_mut().find(|x| x.key == key) {
                need.brief = Some(l.n);
            }
        }
    }
}
