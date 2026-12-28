// A meeting before it and while it runs: what to talk about with ticks, then your notes, with its facts in the column
// beside them. Join turns it to On now, and It is over leads to what came out of it.
use std::rc::Rc;

use gpui_kit::component::Sizable;
use gpui_kit::component::input::{Input, Textarea};
use gpui_kit::prelude::*;
use gpui_kit::*;
use hubstore::sync::{Row, text};
use serde_json::json;
use tilework_gpui::{Breadcrumbs, Button, Modal};

use super::deeds::points_for;
use super::groups::{calendar_url, call_url};
use super::rules::{
    Prior, Question, actions_of, display_name, ends, first_name, is_all_day, is_event, is_live_now, is_solo,
    my_actions, open_questions, prior_with, starts, to_review,
};
use super::talk::{self, Point};
use super::text::{NOTES_TEMPLATES, notes_template_chips, to_markdown};
use super::{ACTIONS, AskMordin, Meetings, NOTES, View};
use crate::format::plural;
use crate::hub::ask::rules::prepare;
use crate::hub::look;
use crate::hub::rows::{key, meeting_title, written};
use crate::hub::tasks::parts::task_title;
use crate::hub::undo::Change;
use crate::theme::menu::{self, Entry};
use crate::theme::press::{filled, on, pill, press};
use crate::theme::{Colors, Theme, kit, tokens};
use crate::time::{at_time, clock, day, now_ms, when};

const DIALOG_W: Pixels = px(480.);
// A field's own room at its left, so that its text starts where the page does.
const FIELD_PAD: Pixels = px(-11.);
const MINUTE: i64 = 60_000;
const SOON: i64 = 12 * 60 * MINUTE;

// The last two meetings with the same people or title, and what is still open from them.
pub struct Prep {
    prior: Vec<Prior>,
    questions: Vec<Question>,
    // Points that wait for this meeting.
    points: Vec<Row>,
}

fn minutes(ms: i64) -> String {
    let n = (ms + MINUTE / 2) / MINUTE;
    let (h, m) = (n / 60, n % 60);
    match (usize::try_from(h).unwrap_or(0), usize::try_from(m).unwrap_or(0)) {
        (0, m) => plural(m, "minute"),
        (h, 0) => plural(h, "hour"),
        (h, m) => format!("{} {}", plural(h, "hour"), plural(m, "minute")),
    }
}

// How long it takes and where, "30 minutes, video call".
pub(super) fn length(m: &Row) -> Option<String> {
    let (from, to) = (starts(m)?, ends(m)?);
    (to > from && !is_all_day(m)).then(|| minutes(to - from))
}

impl Meetings {
    fn prep_of(&self, m: &Row, cx: &App) -> Rc<Prep> {
        self.prep.get((self.hub.read(cx).stamp(), key(m)), || {
            let meetings = self.meetings(cx);
            let prior = prior_with(m, meetings, self.items(cx));
            let questions = open_questions(meetings, now_ms())
                .into_iter()
                .filter(|q| prior.iter().any(|p| key(&p.meeting) == key(&q.meeting)))
                .collect();
            Prep {
                points: points_for(m, self.items(cx), meetings),
                prior,
                questions,
            }
        })
    }

    // Points to raise, then the open actions and the open questions of the times before, and your own.
    fn talk_of(&self, m: &Row, cx: &App) -> Vec<Point> {
        let mut found: Vec<(String, String)> = Vec::new();
        if !is_solo(m) {
            let (now, prep) = (now_ms(), self.prep_of(m, cx));
            for r in &prep.points {
                let who = first_name(&display_name(text(r, "people")));
                found.push((task_title(r), format!("To bring up with {who}")));
            }
            let on = |m: &Row| starts(m).map(|s| day(s, now)).unwrap_or_default();
            for p in &prep.prior {
                for r in &p.open {
                    let who = text(r, "assignee").trim();
                    let who = if who.is_empty() {
                        "You".to_string()
                    } else {
                        first_name(&display_name(who))
                    };
                    found.push((task_title(r), format!("{who} promised, {}", on(&p.meeting))));
                }
            }
            for q in prep.questions.iter().filter(|q| !self.is_answered(q)) {
                found.push((q.text.clone(), format!("Open since {}", on(&q.meeting))));
            }
        }
        talk::talk(&found, &self.agenda_of(m))
    }

    // What was written last counts until the row has it, so that two quick ticks both stay.
    fn agenda_of(&self, m: &Row) -> String {
        match &self.agenda {
            Some((k, written)) if *k == key(m) => written.clone(),
            _ => text(m, "agenda").to_string(),
        }
    }

    pub(super) fn agenda_landed(&mut self, cx: &App) {
        let landed = self
            .agenda
            .as_ref()
            .is_some_and(|(k, written)| self.find(k, cx).is_none_or(|m| text(&m, "agenda") == written));
        if landed {
            self.agenda = None;
        }
    }

    fn write_agenda(&mut self, m: &Row, agenda: String, cx: &mut Context<Self>) {
        self.agenda = Some((key(m), agenda.clone()));
        let edit = [Change::new("meetings", m, json!({ "agenda": agenda }))];
        self.hub.update(cx, |h, cx| h.apply(&edit, cx));
        cx.notify();
    }

    pub(super) fn add_talk(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(m) = self.open_key().and_then(|k| self.find(k, cx)) else {
            return;
        };
        if let Some(agenda) = talk::add(&self.agenda_of(&m), &self.talking.text(cx)) {
            self.write_agenda(&m, agenda, cx);
        }
        self.talking.clear(window, cx);
    }

    fn point_el(&self, m: &Row, i: usize, p: &Point, cx: &mut Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        let (id, done, of, words) = (format!("talk-{i}"), p.done, m.clone(), p.text.clone());
        let tick = on(cx, move |p: &mut Self, _, cx| {
            let agenda = talk::tick(&p.agenda_of(&of), &words, !done);
            p.write_agenda(&of, agenda, cx);
        });
        let row = look::tall(SharedString::from(id.clone()), &c)
            .debug_selector({
                let id = id.clone();
                || id
            })
            .cursor_pointer()
            .child(kit::pick_mark(done, true, &c))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if done { c.fg_muted } else { c.fg_strong })
                    .child(p.text.clone()),
            )
            .children((!p.meta.is_empty()).then(|| look::fact(p.meta.clone(), c.fg_muted)))
            .on_click(move |_, window, cx| tick(window, cx));
        let to = self.raise_to(m, None, cx);
        let mut entries: Vec<Entry> = self.said_menu(&p.text, m, &to, cx).iter().cloned().collect();
        if p.own {
            let (of, words) = (m.clone(), p.text.clone());
            entries.push(
                self.entry(
                    "Take it away",
                    "close",
                    move |p, _, cx| {
                        let agenda = talk::remove(&p.agenda_of(&of), &words);
                        p.write_agenda(&of, agenda, cx);
                    },
                    cx,
                )
                .apart(),
            );
        }
        menu::on_right_click(&id, row, Rc::new(entries))
    }

    fn talk_el(&self, m: &Row, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let rows: Vec<AnyElement> = self
            .talk_of(m, cx)
            .iter()
            .enumerate()
            .map(|(i, p)| self.point_el(m, i, p, cx))
            .collect();
        let adding = self.talk_open || !self.talking.text(cx).trim().is_empty();
        let new = adding.then(|| {
            let away = look::quiet("talk-away", "close", "Take it away", cx, |p, window, cx| {
                p.talking.clear(window, cx);
                p.talk_open = false;
                p.focus.focus(window, cx);
                cx.notify();
            });
            look::tall("talk-new", &c)
                .child(kit::pick_mark(false, true, &c))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .ml(-tokens::SPACE_8)
                        .child(Input::new(&self.talking.input).appearance(false).small()),
                )
                .child(away)
        });
        let add = look::round("talk-add", "add", "Add a point", cx, |p, window, cx| {
            p.talk_open = true;
            p.talking.input.update(cx, |i, cx| i.focus(window, cx));
            cx.notify();
        });
        div()
            .flex()
            .flex_col()
            .child(look::sect("Talk about", "", &c).child(div().flex_1()).child(add))
            .children(rows)
            .children(new)
    }

    // Shows a part that is empty, with the focus in its field.
    pub(super) fn open_part(&mut self, part: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.opened.insert(part.to_string());
        let field = if part == NOTES {
            self.notes.input.focus_handle(cx)
        } else {
            self.action.input.focus_handle(cx)
        };
        field.focus(window, cx);
        cx.notify();
    }

    // The notes, which save by themselves, with headings to start from while they are empty.
    pub(super) fn notes_el(&self, m: &Row, headed: bool, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let clash = self.notes.line(
            "meeting-notes-line",
            text(m, "notes"),
            &written(m, "notes", now_ms()),
            cx.listener(|p, pick, window, cx| p.settle_notes(*pick, window, cx)),
            &c,
            cx,
        );
        let chips = self.notes.text(cx).trim().is_empty().then(|| {
            let picks = Default::default();
            let chip = |k: &'static str| {
                let label = NOTES_TEMPLATES.iter().find(|t| t.0 == k).map_or(k, |t| t.1);
                press(
                    format!("template-{k}"),
                    label,
                    |b| b.icon("add"),
                    false,
                    cx,
                    move |p: &mut Self, window, cx| p.use_template(k, window, cx),
                )
            };
            let chips = notes_template_chips(m, &picks).into_iter().map(|(k, _)| chip(k));
            div().flex().pt(tokens::SPACE_12).gap(tokens::SPACE_8).children(chips)
        });
        let saved = self.saved.is_some().then(|| look::fact("Saved", c.fg_muted));
        let head = look::sect(if headed { "Notes" } else { "" }, "", &c)
            .child(div().flex_1())
            .children(saved)
            .children(self.unmade_el(m, cx));
        let field = Textarea::new(&self.notes.input)
            .appearance(false)
            .text_size(tokens::TEXT_READING)
            .line_height(tokens::LINE_READING);
        div()
            .flex()
            .flex_col()
            .child(head)
            .child(div().mx(FIELD_PAD).text_color(c.fg).child(field))
            .children(clash)
            .children(chips)
    }

    // The tasks of the meeting that are yours or wait for a yes, and the field that adds one.
    pub(super) fn mine_el(&self, m: &Row, waiting: bool, cx: &mut Context<Self>) -> Option<Div> {
        let c = Theme::of(cx).c;
        let all = actions_of(self.items(cx), m);
        let mut rows: Vec<AnyElement> = Vec::new();
        let yours = my_actions(&all).into_iter().filter(super::after::rules::is_mine);
        let waits = to_review(&all).into_iter().filter(|_| waiting);
        for r in yours.chain(waits) {
            rows.push(self.task_line(&r, m, cx));
        }
        let adding = self.opened.contains(ACTIONS) || !self.action.text(cx).trim().is_empty();
        if adding {
            let field = Input::new(&self.action.input).appearance(false).small();
            rows.push(
                look::tall("action-field", &c)
                    .child(look::ring(false, &c))
                    .child(div().flex_1().min_w_0().ml(-tokens::SPACE_8).child(field))
                    .into_any_element(),
            );
        }
        self.sect_el("Your tasks", rows, cx)
    }

    // A task of the meeting. It opens on Tasks.
    pub(super) fn task_line(&self, r: &Row, m: &Row, cx: &mut Context<Self>) -> AnyElement {
        let (c, now) = (Theme::of(cx).c, now_ms());
        let id = format!("action-{}", key(r));
        let done = text(r, "status") == "done";
        let waits = matches!(text(r, "status"), "suggested" | "unassigned");
        let due = at_time(r.get("at")).filter(|_| !done).map(|a| when(a, now));
        let open = r.clone();
        let accept = waits.then(|| {
            let yes = r.clone();
            press(
                format!("accept-{}", key(r)),
                "Add to my tasks",
                pill,
                false,
                cx,
                move |p: &mut Self, _, cx| {
                    cx.stop_propagation();
                    p.run(super::deeds::accept(&yes), cx);
                },
            )
        });
        let row = look::tall(SharedString::from(id.clone()), &c)
            .cursor_pointer()
            .child(self.done_check(&id, r, &c, cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if done { c.fg_muted } else { c.fg_strong })
                    .child(task_title(r)),
            )
            .children(due.map(|d| look::fact(d, c.fg_muted)))
            .children(accept)
            .on_click(cx.listener(move |_, _, _, cx| cx.emit(crate::hub::home::OpenTask(open.clone()))));
        menu::on_right_click(&id, row, self.action_menu(r, m, cx))
    }

    // Mordin does not answer: the notes stay on this Mac until it does.
    pub(super) fn kept_el(&self, cx: &mut Context<Self>) -> Option<Div> {
        let c = Theme::of(cx).c;
        self.hub.read(cx).refused()?;
        let hub = self.hub.clone();
        let retry =
            kit::button("meeting-retry", "Retry", &c).on_click(move |_, _, cx| hub.update(cx, |hub, cx| hub.sync(cx)));
        let line = kit::notice(&c)
            .child(kit::icon("warning", tokens::ICON, c.warn))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_color(c.fg_strong)
                    .child("Your notes are kept here and sent when Mordin answers."),
            )
            .child(retry);
        Some(div().flex_none().px(tokens::SPACE_8).pt(tokens::SPACE_8).child(line))
    }

    // The path over a meeting, its menu, and what can be done at the right.
    pub(super) fn meeting_head(
        &self,
        title: String,
        entries: Vec<Entry>,
        ends: Vec<AnyElement>,
        cx: &mut Context<Self>,
    ) -> Div {
        let c = Theme::of(cx).c;
        let path = Breadcrumbs::new("meetings-path").step(
            "Meetings",
            on(cx, |p: &mut Self, window, cx| p.up_to(&View::List, window, cx)),
        );
        let more = (!entries.is_empty()).then(|| menu::more("meeting-more", entries));
        look::page_head(&c)
            .child(kit::icon("calendar", tokens::ICON, c.fg_muted))
            .child(div().min_w_0().child(path.here(title)))
            .children(more)
            .child(div().flex_1())
            .children(ends)
    }

    pub(super) fn under_title(strong: String, rest: String, c: &Colors) -> Div {
        div()
            .flex()
            .flex_wrap()
            .gap(tokens::SPACE_6)
            .pt(tokens::SPACE_4)
            .text_size(tokens::TEXT_SMALL)
            .text_color(c.fg_muted)
            .child(div().font_weight(FontWeight::MEDIUM).text_color(c.fg).child(strong))
            .children((!rest.is_empty()).then(|| div().child(format!("\u{b7}  {rest}"))))
    }

    // The page's own column with the side column beside it, or under it where there is little room.
    pub(super) fn columns(main: Div, side: Option<Div>, narrow: bool) -> Div {
        div()
            .flex()
            .w_full()
            .when(narrow, |d| d.flex_col())
            .gap(tokens::SPACE_48)
            .max_w(look::TEXT_W + px(348.) + tokens::SPACE_48)
            .mx_auto()
            .px(tokens::SPACE_48)
            .pt(tokens::SPACE_24)
            .pb(tokens::SPACE_48)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .max_w(look::TEXT_W)
                    .child(main),
            )
            .children(side)
    }

    fn on_now(&self, m: &Row, now: i64) -> bool {
        self.joined.contains(&key(m)) || (is_live_now(m, now) && !is_all_day(m) && !is_event(m))
    }

    fn before_menu(&self, m: &Row, cx: &Context<Self>) -> Vec<Entry> {
        let of = m.clone();
        let mut out = vec![self.entry(
            "Copy as a list to talk about",
            "copy",
            move |p, _, cx| {
                let words = talk::list_text(&meeting_title(&of), &p.talk_of(&of, cx));
                p.copy(words, "List", cx);
            },
            cx,
        )];
        if let Some(url) = calendar_url(m) {
            let link = url.clone();
            out.push(self.entry("Open the calendar", "calendar", move |_, _, cx| cx.open_url(&url), cx));
            out.push(self.entry(
                "Copy link",
                "link",
                move |p, _, cx| p.copy(link.clone(), "Link", cx),
                cx,
            ));
        }
        let md = to_markdown(m, &actions_of(self.items(cx), m));
        out.push(self.entry(
            "Copy as text",
            "copy",
            move |p, _, cx| p.copy(md.clone(), "Meeting", cx),
            cx,
        ));
        out.push(self.entry(
            "Add a task",
            "add",
            |p, window, cx| p.open_part(ACTIONS, window, cx),
            cx,
        ));
        if self.is_series(m, cx) {
            let of = m.clone();
            let like = move |p: &mut Self, window: &mut Window, cx: &mut Context<Self>| p.open_series(&of, window, cx);
            out.push(self.entry("All meetings like this", "history", like, cx));
        }
        out.extend(self.delete_notes_entry(cx));
        out
    }

    pub(super) fn delete_notes_entry(&self, cx: &Context<Self>) -> Option<Entry> {
        (!self.notes.text(cx).trim().is_empty()).then(|| {
            let ask = |p: &mut Self, _: &mut Window, cx: &mut Context<Self>| {
                p.deleting = true;
                cx.notify();
            };
            self.entry("Delete my notes", "trash", ask, cx).danger().apart()
        })
    }

    pub(super) fn deleting_el(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.deleting {
            return None;
        }
        let close = cx.listener(|p: &mut Self, _: &ClickEvent, _, cx| {
            p.deleting = false;
            cx.notify();
        });
        let modal = Modal::new(
            "notes-delete",
            "Delete your notes for this meeting?",
            cx.listener(|p, _, _, cx| {
                p.deleting = false;
                cx.notify();
            }),
        )
        .width(DIALOG_W)
        .focus(&self.focus)
        .button(Button::new("notes-keep", "Cancel").on_click(close))
        .button(
            Button::new("notes-delete-yes", "Delete")
                .danger()
                .on_click(cx.listener(|p, _, window, cx| p.delete_notes(window, cx))),
        );
        Some(modal.into_any_element())
    }

    // The question about the microphone of the room, while the meeting runs.
    fn mic_el(&self, m: &Row, cx: &mut Context<Self>) -> Option<Div> {
        let asks = !text(m, "room").trim().is_empty() && m.get("room_me").is_none_or(serde_json::Value::is_null);
        asks.then(|| {
            let c = Theme::of(cx).c;
            let answer = |id: &'static str, label: &'static str, me: i64| {
                let of = m.clone();
                press(id, label, pill, false, cx, move |p: &mut Self, _, cx| {
                    let edit = [Change::new("meetings", &of, json!({ "room_me": me }))];
                    p.hub.update(cx, |h, cx| h.apply(&edit, cx));
                    p.say("Saved", cx);
                })
            };
            kit::notice(&c)
                .mt(tokens::SPACE_16)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_color(c.fg_strong)
                        .child("Are you in the meeting room, on its microphone?"),
                )
                .child(answer("room-no", "No", 0))
                .child(answer("room-yes", "Yes", 1))
        })
    }

    // The meeting before it is over.
    pub(super) fn before_page(&mut self, m: Row, narrow: bool, cx: &mut Context<Self>) -> Div {
        let (c, now, k) = (Theme::of(cx).c, now_ms(), key(&m));
        let runs = self.on_now(&m, now);
        let call = call_url(&m, now);
        let mut ends_el: Vec<AnyElement> = Vec::new();
        if runs {
            if let Some(url) = call {
                ends_el.push(press(
                    "meeting-call",
                    "Open the call",
                    pill,
                    false,
                    cx,
                    move |_, _, cx| {
                        cx.open_url(&url);
                    },
                ));
            }
            ends_el.push(press(
                "meeting-over",
                "It is over",
                filled,
                false,
                cx,
                move |p, window, cx| {
                    p.save_typed(cx);
                    p.over.insert(k.clone());
                    p.enter(window, cx);
                },
            ));
        } else {
            let of = m.clone();
            ends_el.push(press(
                "meeting-ready",
                "Get me ready",
                |b| pill(b).icon("sparkle"),
                false,
                cx,
                move |p, _, cx| {
                    p.save_typed(cx);
                    cx.emit(AskMordin {
                        words: prepare(&of),
                        profile: Some(text(&of, "profile").to_string()),
                    });
                },
            ));
            if let Some(url) = call {
                ends_el.push(press("meeting-join", "Join", filled, false, cx, move |p, _, cx| {
                    p.joined.insert(k.clone());
                    cx.open_url(&url);
                    cx.notify();
                }));
            }
        }
        let head = self.meeting_head(meeting_title(&m), self.before_menu(&m, cx), ends_el, cx);
        let kept = self.kept_el(cx);
        let last = self.prep_of(&m, cx).prior.first().map(|p| p.meeting.clone());
        let fields = self.notes.input.focus_handle(cx);
        self.page.set(vec![("page".to_string(), Some(fields))], None);
        let list = self.page.view(cx.processor(move |p: &mut Self, _: usize, _, cx| {
            let now = now_ms();
            let (strong, rest) = if runs {
                let end = ends(&m)
                    .filter(|_| !is_all_day(&m))
                    .map(|e| format!("ends at {}", clock(e)));
                ("On now".to_string(), end.unwrap_or_default())
            } else {
                let from = starts(&m).unwrap_or(now);
                let strong = if from - now < SOON {
                    format!("In {}", minutes((from - now).max(MINUTE)))
                } else {
                    super::side::when_line(&m, now)
                };
                let video = call_url(&m, now).map(|_| "video call".to_string());
                let rest: Vec<String> = length(&m).into_iter().chain(video).collect();
                (strong, rest.join(", "))
            };
            let main = div()
                .flex()
                .flex_col()
                .child(look::title(meeting_title(&m), &c))
                .child(Self::under_title(strong, rest, &c))
                .children(if runs { p.mic_el(&m, cx) } else { None })
                .child(p.talk_el(&m, cx))
                .child(p.notes_el(&m, true, cx))
                .children(p.mine_el(&m, true, cx));
            let side = p.side_el(&m, last.as_ref(), narrow, cx);
            Self::columns(main, Some(side), narrow).into_any_element()
        }));
        look::page()
            .child(head)
            .children(kept)
            .child(div().flex_1().min_h_0().child(list))
    }
}
