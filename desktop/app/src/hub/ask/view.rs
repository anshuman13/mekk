// How the conversation draws: the messages by day, what stands under each, and the field at the foot.
use std::rc::Rc;

use gpui_kit::component::input::{Escape, Input, Textarea};
use gpui_kit::prelude::*;
use gpui_kit::*;
use hubstore::sync::{Row, text};
use tilework_gpui::{Button, IconButton};

use super::rules::{ask_text, recipe};
use super::thread::{self, Kind, Reply, job_of, job_title, kind_of, proposal_of, reply_of, sources_of};
use super::{HINT, HINT_ABOUT, Mode, SHOWN, StartSession, Talk, is_question};
use crate::chat::markdown;
use crate::format::capital;
use crate::hub::home::{Go, OpenTask, sentence};
use crate::hub::look;
use crate::hub::rows::{deleted, key, live, meeting_title};
use crate::hub::search::{Open, rules::Kind as Hit};
use crate::hub::tasks::parts::task_title;
use crate::hub::tasks::when::due_when;
use crate::hub::wiki::AskChat;
use crate::sidebar::Page;
use crate::theme::Colors;
use crate::theme::menu::{self, Entry};
use crate::theme::press::{filled, on, pill, press};
use crate::theme::{Theme, kit, tokens};
use crate::time::{at_time, clock, now_ms, whole_day};

const COLUMN: Pixels = px(712.);
const BUBBLE: Pixels = px(560.);
// The most of the window's height the messages have at the foot of another page.
const WITHIN: f32 = 0.4;
const EXAMPLE_H: Pixels = px(52.);
// How many meetings and tasks there are to point to.
const POINTS: usize = 12;
const DAY: i64 = 24 * 3_600_000;

fn line(icon: &str, tone: Hsla, says: impl Into<SharedString>, c: &Colors) -> Div {
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(tokens::SPACE_8)
        .min_h(tokens::H_CONTROL)
        .text_size(tokens::TEXT_META)
        .text_color(c.fg_muted)
        .child(kit::icon(icon, tokens::ICON, tone))
        .child(div().min_w_0().child(says.into()))
}

fn bubble(words: &str, c: &Colors) -> Div {
    div().flex().justify_end().child(
        div()
            .max_w(BUBBLE)
            .px(tokens::SPACE_16)
            .py(tokens::SPACE_12)
            .rounded(tokens::R_CARD)
            .bg(c.background_quiet)
            .text_size(tokens::TEXT_READING)
            .line_height(tokens::LINE_READING)
            .text_color(c.fg_strong)
            .child(words.to_owned()),
    )
}

fn card(c: &Colors) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(tokens::SPACE_4)
        .p(tokens::SPACE_16)
        .rounded(tokens::R_CARD)
        .border_1()
        .border_color(c.border_card)
        .bg(c.surf_card)
        .text_size(tokens::TEXT_SMALL)
}

impl Talk {
    fn button(
        &self,
        id: String,
        label: &'static str,
        r: &Row,
        act: impl Fn(&mut Self, &Row, &mut Window, &mut Context<Self>) + 'static,
        cx: &Context<Self>,
    ) -> AnyElement {
        let r = r.clone();
        press(id, label, Button::quiet, false, cx, move |t, window, cx| {
            act(t, &r, window, cx)
        })
    }

    // What an answer rests on, each a way to it. One whose row is gone is left out.
    fn sources(&self, r: &Row, c: &Colors, cx: &Context<Self>) -> Option<Div> {
        let hub = self.hub.read(cx);
        let profile = text(r, "profile");
        let name = |table: &str, id: &str| {
            let mut rows = hub.rows(table).iter();
            rows.find(|x| text(x, "id") == id && text(x, "profile") == profile && !deleted(x))
        };
        let chips = sources_of(r).into_iter().enumerate().filter_map(|(i, s)| {
            let id = s.id.clone().unwrap_or_default();
            let open = |kind: Hit| {
                Some(Open {
                    kind,
                    profile: profile.to_owned(),
                    id: id.clone(),
                    said: None,
                })
            };
            let (icon, title, hit) = match s.kind.as_str() {
                "task" => ("mark-empty", task_title(name("items", &id)?), open(Hit::Task)),
                "meeting" => ("calendar", meeting_title(name("meetings", &id)?), open(Hit::Meeting)),
                "page" => ("book", text(name("pages", &id)?, "title").to_owned(), open(Hit::Wiki)),
                "finance" => ("graph-line", "Finance".to_owned(), None),
                "link" => ("link-external", s.title.clone(), None),
                _ => return None,
            };
            let url = s
                .url
                .clone()
                .filter(|u| u.starts_with("https://") || u.starts_with("http://"));
            if s.kind == "link" && url.is_none() {
                return None;
            }
            let hover = c.fg_strong;
            Some(
                div()
                    .id(SharedString::from(format!("source-{}-{i}", key(r))))
                    .flex()
                    .items_center()
                    .gap(tokens::SPACE_8)
                    .max_w_full()
                    .cursor_pointer()
                    .text_color(c.fg)
                    .hover(move |d| d.text_color(hover))
                    .child(kit::icon(icon, tokens::ICON, c.fg_muted))
                    .child(kit::cut(if title.is_empty() {
                        url.clone().unwrap_or_default()
                    } else {
                        title
                    }))
                    .on_click(cx.listener(move |_, _, _, cx| match (&hit, &url) {
                        (Some(hit), _) => cx.emit(hit.clone()),
                        (None, Some(url)) => cx.open_url(url),
                        (None, None) => cx.emit(Go(Page::Finance)),
                    })),
            )
        });
        let chips: Vec<_> = chips.collect();
        (!chips.is_empty()).then(|| {
            div()
                .flex()
                .flex_wrap()
                .gap(tokens::SPACE_16)
                .text_size(tokens::TEXT_META)
                .font_weight(FontWeight::MEDIUM)
                .children(chips)
        })
    }

    // The answer, with Copy and Open as a session on a right click.
    fn answer_el(&self, r: &Row, words: &str, c: &Colors, cx: &Context<Self>) -> Div {
        let (me, asked, copied) = (cx.weak_entity(), r.clone(), words.to_owned());
        let entries = vec![
            Entry::new("Copy", "copy", move |_, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(copied.clone()));
            }),
            Entry::new("Open as a session", "comment-discussion", move |_, cx| {
                let _ = me.update(cx, |t, cx| {
                    let hub = t.hub.read(cx);
                    let profile = text(&asked, "profile").to_owned();
                    let words = text(&asked, "text");
                    let text = ask_text(words, &profile, hub.rows("items"), hub.rows("meetings"), now_ms());
                    cx.emit(AskChat {
                        text,
                        profile,
                        id: None,
                    });
                });
            }),
        ];
        let body = div()
            .text_size(tokens::TEXT_READING)
            .line_height(tokens::LINE_READING)
            .text_color(c.fg)
            .child(markdown(&format!("answer-{}", key(r)), words));
        let note = Some(text(r, "note")).filter(|n| !n.is_empty()).map(sentence);
        div()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_12)
            .child(menu::on_right_click(
                &format!("answer-{}", key(r)),
                body,
                Rc::new(entries),
            ))
            .children(note.map(|n| div().text_size(tokens::TEXT_META).text_color(c.fg_muted).child(n)))
            .children(self.sources(r, c, cx))
    }

    // Nothing else is asked again while a question runs.
    fn again_el(&self, r: &Row, label: &'static str, cx: &Context<Self>) -> Option<AnyElement> {
        let hub = self.hub.read(cx);
        let busy = thread::running(hub.rows("thread"), hub.unsynced.is_none()).is_some();
        (!busy || text(r, "kind") != "question").then(|| {
            self.button(
                format!("again-{}", key(r)),
                label,
                r,
                |t, r, _, cx| t.apply(&[thread::again(r)], cx),
                cx,
            )
        })
    }

    fn reply_el(&self, r: &Row, c: &Colors, cx: &Context<Self>) -> Div {
        let reached = self.hub.read(cx).unsynced.is_none();
        match reply_of(r, reached, now_ms()) {
            Reply::Working(step) => line("mark-half", c.mark_going, step, c),
            Reply::NotSent => {
                let back = self.button(format!("unsend-{}", key(r)), "Take it back", r, Self::unsend, cx);
                line(
                    "history",
                    c.fg_muted,
                    "Not sent, Mordin does not answer. It goes by itself later.",
                    c,
                )
                .child(back)
            }
            Reply::Waits(until) => line(
                "history",
                c.fg_muted,
                format!("Mordin reads this at {}.", clock(until)),
                c,
            ),
            Reply::Answer(words) => self.answer_el(r, &words, c, cx),
            Reply::Failed(why) => line("warning", c.warn, why, c).children(self.again_el(r, "Try again", cx)),
            Reply::Stopped => line("debug-stop", c.fg_muted, "Stopped", c).children(self.again_el(r, "Go on", cx)),
        }
    }

    fn task_el(&self, r: &Row, c: &Colors, cx: &Context<Self>) -> Option<Div> {
        let items = self.hub.read(cx).rows("items");
        let task = items
            .iter()
            .find(|i| text(i, "id") == text(r, "item_id") && !deleted(i))?
            .clone();
        let now = now_ms();
        let where_ = at_time(task.get("at")).map_or_else(
            || "On your list without a date".to_owned(),
            |at| format!("On your list for {}", due_when(at, now)),
        );
        // Until the task is done or a day old.
        let fresh = text(&task, "status") == "open" && now - thread::at_of(r) < DAY;
        let (said, gone, open) = (r.clone(), task.clone(), task);
        let undo = fresh.then(|| {
            press(
                format!("undo-{}", key(r)),
                "Undo",
                Button::quiet,
                false,
                cx,
                move |t: &mut Self, _, cx| {
                    t.take_off(&said, &gone, cx);
                },
            )
        });
        let open = press(
            format!("open-{}", key(r)),
            "Open",
            Button::quiet,
            false,
            cx,
            move |_: &mut Self, _, cx| {
                cx.emit(OpenTask(open.clone()));
            },
        );
        Some(line("check", c.ok, where_, c).child(open).children(undo))
    }

    fn job_el(&self, r: &Row, c: &Colors, cx: &Context<Self>) -> Div {
        let job = job_of(r);
        let state = text(r, "state");
        let id = |part: &str| format!("{part}-{}", key(r));
        let reached = self.hub.read(cx).unsynced.is_none();
        let out = div().flex().flex_col().gap(tokens::SPACE_16);
        if state == "done" {
            let words = text(r, "answer");
            let made = !text(r, "item_id").is_empty();
            let make = (!made && job.session.is_none())
                .then(|| self.button(id("make"), "Make a task", r, |t, r, _, cx| t.make_task(r, cx), cx));
            let start = job.session.clone().map(|s| {
                press(
                    id("session"),
                    "Start session",
                    pill,
                    false,
                    cx,
                    move |_: &mut Self, _, cx| {
                        cx.emit(StartSession(s.prompt.clone()));
                    },
                )
            });
            let buttons = div().flex().gap(tokens::SPACE_8).children(make).children(start);
            return out.child(self.answer_el(r, words, c, cx)).child(buttons);
        }
        if let ("failed" | "stopped", reply) = (state, reply_of(r, reached, now_ms())) {
            let (icon, tone, says, label) = match reply {
                Reply::Failed(why) => ("warning", c.warn, why, "Try again"),
                _ => ("debug-stop", c.fg_muted, "Stopped".to_owned(), "Go on"),
            };
            return out.child(line(icon, tone, says, c).children(self.again_el(r, label, cx)));
        }
        let waits = state == "waiting";
        let stop = self.button(id("stop"), "Stop", r, |t, r, _, cx| t.apply(&[thread::stop(r)], cx), cx);
        let head = div()
            .flex()
            .items_center()
            .font_weight(FontWeight::MEDIUM)
            .text_color(c.fg_strong)
            .child(kit::cut(job_title(r, &job)).flex_1().min_w_0())
            .child(stop);
        let at = job.steps.iter().position(|s| !s.done);
        let steps = job.steps.iter().enumerate().map(|(i, s)| {
            let (icon, tone) = match (s.done, at == Some(i)) {
                (true, _) => ("pass-filled", c.mark_done),
                (_, true) if waits => ("mark-question", c.fg_strong),
                (_, true) => ("mark-half", c.mark_going),
                _ => ("mark-empty", c.fg_muted),
            };
            let says = match &job.now {
                Some(now) if at == Some(i) && !waits => format!("{} · {now}", s.text),
                _ => s.text.clone(),
            };
            line(icon, tone, says, c)
        });
        let steps: Vec<Div> = steps.collect();
        let alone = steps.is_empty().then(|| match reply_of(r, reached, now_ms()) {
            _ if waits => line("mark-question", c.fg_strong, "Waiting for you", c),
            Reply::NotSent => line("history", c.fg_muted, "Not sent yet, it goes by itself later", c),
            Reply::Waits(until) => line("history", c.fg_muted, format!("Mordin starts at {}", clock(until)), c),
            _ => line(
                "mark-half",
                c.mark_going,
                job.now.clone().unwrap_or_else(|| "Starts soon".into()),
                c,
            ),
        });
        let ask = job.ask.clone().filter(|_| waits).map(|ask| {
            let choices = ask.choices.into_iter().enumerate().map(|(i, choice)| {
                let (r, words) = (r.clone(), choice.clone());
                press(
                    format!("{}-{i}", id("choice")),
                    choice,
                    pill,
                    false,
                    cx,
                    move |t: &mut Self, _, cx| {
                        t.apply(&[thread::answer(&r, &words)], cx);
                    },
                )
            });
            div()
                .flex()
                .flex_col()
                .gap(tokens::SPACE_12)
                .child(look::prose(ask.text, c))
                .child(div().flex().flex_wrap().gap(tokens::SPACE_8).children(choices))
        });
        out.child(card(c).child(head).children(steps).children(alone))
            .children(ask)
    }

    fn routine_el(&self, r: &Row, c: &Colors, cx: &Context<Self>) -> Div {
        let id = |part: &str| format!("{part}-{}", key(r));
        let saved =
            self.hub.read(cx).rows("jobs").iter().find(|j| {
                text(j, "id") == text(r, "item_id") && text(j, "profile") == text(r, "profile") && !deleted(j)
            });
        let open = saved.map(|j| {
            let hit = Open {
                kind: Hit::Job,
                profile: text(j, "profile").to_owned(),
                id: text(j, "id").to_owned(),
                said: None,
            };
            press(
                id("routine"),
                "Open routine",
                Button::quiet,
                false,
                cx,
                move |_: &mut Self, _, cx| {
                    cx.emit(hit.clone());
                },
            )
        });
        let is_run = kind_of(r) == Some(Kind::RoutineRun);
        let state = text(r, "state");
        let made = saved.map(|j| text(j, "name").to_owned()).filter(|n| !n.is_empty());
        let proposal = proposal_of(r);
        let name = if is_run {
            text(r, "text").to_owned()
        } else {
            made.unwrap_or(proposal.name)
        };
        let name = if name.is_empty() { "Routine".to_owned() } else { name };
        let title = div()
            .font_weight(FontWeight::MEDIUM)
            .text_color(c.fg_strong)
            .child(name);
        let failed = || {
            let why = text(r, "error").lines().next().unwrap_or_default().to_owned();
            line(
                "warning",
                c.warn,
                if why.is_empty() {
                    "It gave no reason.".into()
                } else {
                    why
                },
                c,
            )
        };
        let body = card(c).child(title);
        let mut buttons: Vec<AnyElement> = Vec::new();
        let body = if is_run {
            match state {
                "done" => body.child(self.answer_el(r, text(r, "answer"), c, cx)),
                "failed" => {
                    buttons.extend(self.again_el(r, "Try again", cx));
                    body.child(failed())
                }
                "stopped" => {
                    buttons.extend(self.again_el(r, "Go on", cx));
                    body.child(line("debug-stop", c.fg_muted, "Stopped", c))
                }
                _ => body.child(line("mark-half", c.mark_going, "Running again…", c)),
            }
        } else {
            let when = proposal.when.unwrap_or(proposal.schedule);
            let when = [capital(&when), proposal.tells].into_iter().filter(|w| !w.is_empty());
            let body = body.child(div().text_color(c.fg_muted).child(when.collect::<Vec<_>>().join(" · ")));
            match state {
                "proposed" | "stopped" => {
                    let row = r.clone();
                    buttons.push(press(
                        id("start"),
                        "Start",
                        filled,
                        false,
                        cx,
                        move |t: &mut Self, _, cx| {
                            t.apply(&[thread::set(&row, serde_json::json!({ "state": "started" }))], cx);
                        },
                    ));
                    body
                }
                "failed" => body.child(failed()),
                _ => body.child(line("check", c.ok, "Started", c)),
            }
        };
        buttons.extend(open);
        let row =
            (!buttons.is_empty()).then(|| div().flex().gap(tokens::SPACE_8).pt(tokens::SPACE_8).children(buttons));
        body.children(row)
    }

    fn tell_el(&self, r: &Row, c: &Colors, cx: &Context<Self>) -> Div {
        let id = |part: &str| format!("{part}-{}", key(r));
        let says = match text(r, "state") {
            "undone" | "stopped" => "Taken back".to_owned(),
            _ => text(r, "answer").to_owned(),
        };
        let holds = text(r, "state") == "done";
        let undo = holds.then(|| {
            self.button(
                id("untell"),
                "Undo",
                r,
                |t, r, _, cx| t.apply(&[thread::set(r, serde_json::json!({ "state": "undone" }))], cx),
                cx,
            )
        });
        let see = holds.then(|| {
            press(
                id("told"),
                "See what I told you",
                Button::quiet,
                false,
                cx,
                |_: &mut Self, _, cx| {
                    cx.emit(Go(Page::Home));
                    cx.dispatch_action(&crate::shell::ShowTold);
                },
            )
        });
        div()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_8)
            .child(look::prose(says, c))
            .child(div().flex().gap(tokens::SPACE_8).children(undo).children(see))
    }

    fn message_el(&self, r: &Row, c: &Colors, cx: &Context<Self>) -> Div {
        let kind = kind_of(r);
        let words = text(r, "text");
        let said = (kind != Some(Kind::RoutineRun) && !words.is_empty()).then(|| bubble(words, c));
        let under = match kind {
            Some(Kind::Task) => self.task_el(r, c, cx),
            Some(Kind::Job) => Some(self.job_el(r, c, cx)),
            Some(Kind::Routine | Kind::RoutineRun) => Some(self.routine_el(r, c, cx)),
            Some(Kind::Tell) => Some(self.tell_el(r, c, cx)),
            _ => Some(self.reply_el(r, c, cx)),
        };
        div()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_16)
            .children(said)
            .children(under)
    }

    // The messages under each other.
    fn column_el(&self, rows: &[Row], c: &Colors, cx: &Context<Self>) -> Div {
        let now = now_ms();
        let mut all: Vec<(i64, Div)> = Vec::new();
        for r in &rows[rows.len().saturating_sub(self.shown)..] {
            all.push((thread::at_of(r), self.message_el(r, c, cx)));
        }
        for t in &self.taken {
            let at = t.at;
            let back = press(
                format!("back-{at}"),
                "Put it back",
                Button::quiet,
                false,
                cx,
                move |t: &mut Self, _, cx| {
                    t.put_back(at, cx);
                },
            );
            let el = div()
                .flex()
                .flex_col()
                .gap(tokens::SPACE_16)
                .child(bubble(&t.words, c))
                .child(line("discard", c.fg_muted, "Taken off your list", c).child(back));
            all.push((at, el));
        }
        all.sort_by_key(|m| m.0);
        let mut day = String::new();
        let mut column = div()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_24)
            .w_full()
            .max_w(COLUMN)
            .mx_auto()
            .py(tokens::SPACE_24);
        if rows.len() > self.shown {
            let more = press(
                "talk-earlier",
                "Show earlier",
                Button::quiet,
                false,
                cx,
                |t: &mut Self, _, cx| {
                    t.shown += SHOWN;
                    cx.notify();
                },
            );
            column = column.child(div().flex().justify_center().child(more));
        }
        for (at, el) in all {
            let of = whole_day(at, now);
            if of != day && !self.within {
                let name = div()
                    .flex()
                    .justify_center()
                    .text_size(tokens::TEXT_META)
                    .text_color(c.fg_muted)
                    .child(of.clone());
                column = column.child(name);
                day = of;
            }
            column = column.child(el);
        }
        column
    }

    fn thread_el(&mut self, rows: &[Row], c: &Colors, cx: &mut Context<Self>) -> Stateful<Div> {
        if self.seen != rows.len() {
            self.seen = rows.len();
            self.scroll.scroll_to_bottom();
        }
        let column = self.column_el(rows, c, cx);
        // A short conversation stands at the foot, over the field.
        div()
            .id("talk-scroll")
            .flex()
            .flex_col()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .map(|d| {
                if self.within {
                    d.px(tokens::SPACE_16)
                } else {
                    d.flex_1().px(tokens::SPACE_24).child(div().flex_1())
                }
            })
            .child(column)
    }

    // What was said that has the searched words. A press goes back to the conversation.
    fn hits_el(&self, rows: &[Row], c: &Colors, cx: &Context<Self>) -> Stateful<Div> {
        let q = self.search.read(cx).value().trim().to_lowercase();
        let now = now_ms();
        let mut hits = Vec::new();
        for r in rows.iter().rev().filter(|_| !q.is_empty()) {
            for (field, icon) in [("text", "comment"), ("answer", "sparkle")] {
                let line = text(r, field).lines().find(|l| l.to_lowercase().contains(&q));
                if let Some(line) = line {
                    let id = SharedString::from(format!("hit-{field}-{}", key(r)));
                    let place = rows.len() - rows.iter().position(|x| key(x) == key(r)).unwrap_or(0);
                    let el = look::line(id, c)
                        .cursor_pointer()
                        .child(kit::icon(icon, tokens::ICON, c.fg_muted))
                        .child(look::name(line.trim().to_owned(), c))
                        .child(look::fact(whole_day(thread::at_of(r), now), c.fg_muted))
                        .on_click(cx.listener(move |t, _, _, cx| {
                            t.finding = false;
                            t.shown = t.shown.max(place + 1);
                            cx.notify();
                        }));
                    hits.push(el);
                }
            }
        }
        let n = hits.len();
        let says = if q.is_empty() || n > 0 {
            ""
        } else {
            "Nothing was said about it"
        };
        div()
            .id("talk-hits")
            .flex_1()
            .min_h_0()
            .children((!says.is_empty()).then(|| look::nothing("search", says, "", [], c)))
            .children(hits)
    }

    fn side_el(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let entries = [
            (None, "Work and personal"),
            (Some("work"), "Work"),
            (Some("personal"), "Personal"),
        ];
        let now = entries.iter().find(|e| e.0 == self.side).map_or("", |e| e.1);
        let entries = entries.map(|(side, label)| {
            let me = cx.weak_entity();
            Entry::toggle(label, side == self.side, move |_, cx| {
                let _ = me.update(cx, |t, cx| {
                    t.side = side;
                    cx.notify();
                });
            })
        });
        Button::new("talk-side", now)
            .quiet()
            .icon("folder")
            .menu_above(entries.into())
    }

    // What can be put in the text, and what Mordin can be asked for now.
    fn plus_el(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let now = now_ms();
        let hub = self.hub.read(cx);
        let point = |label: String| {
            let (me, words) = (cx.weak_entity(), label.clone());
            Entry::new(label, "", move |window, cx| {
                let (me, words) = (me.clone(), words.clone());
                window.defer(cx, move |window, cx| {
                    let _ = me.update(cx, |t, cx| t.insert(&words, window, cx));
                });
            })
        };
        let mut meetings: Vec<&Row> = live(hub.rows("meetings")).collect();
        meetings.sort_by_key(|m| (at_time(m.get("starts_at")).unwrap_or(0) - now).abs());
        let meetings = meetings.into_iter().take(POINTS).map(|m| point(meeting_title(m)));
        let open = hub
            .rows("items")
            .iter()
            .filter(|r| !deleted(r) && text(r, "status") == "open");
        let tasks = open.take(POINTS).map(|r| point(task_title(r)));
        let r = recipe(hub.rows("meetings"), now);
        let me = cx.weak_entity();
        let (words, profile) = (r.text, r.profile);
        let asks = Entry::new(r.label, "sparkle", move |_, cx| {
            let _ = me.update(cx, |t, cx| {
                let profile = profile.clone().unwrap_or_else(|| t.profile(cx));
                t.ask(&words, &profile, cx);
            });
        });
        let entries = vec![
            Entry::within("Point to a meeting", meetings.collect()).icon("calendar"),
            Entry::within("Point to a task", tasks.collect()).icon("pass"),
            asks.apart(),
        ];
        menu::icon("talk-plus", "add", "Add a meeting or a task", entries)
    }

    // What the text is read as, to change with a press.
    fn reads_el(&self, c: &Colors, cx: &Context<Self>) -> Vec<AnyElement> {
        let typed = self.typed(cx);
        if typed.is_empty() {
            return Vec::new();
        }
        let job = self.job(cx).is_some();
        let mode = self.mode(cx);
        let label = match mode {
            _ if job => "Answer to Mordin",
            Mode::Ask => "Question",
            Mode::Task => "Task",
        };
        let next = if job {
            if is_question(&typed) { Mode::Ask } else { Mode::Task }
        } else if mode == Mode::Ask {
            Mode::Task
        } else {
            Mode::Ask
        };
        let kind = kit::chip("talk-mode", label, false, c).on_click(cx.listener(move |t, _, _, cx| {
            t.mode = Some(next);
            cx.notify();
        }));
        let when = (!job && mode == Mode::Task).then(|| {
            let new = self.read(&typed);
            let words = new.words.clone();
            let off = cx.listener(move |t, _: &ClickEvent, window, cx| {
                t.off.clone_from(&words);
                t.focus_field(window, cx);
                cx.notify();
            });
            crate::hub::tasks::add::when_chip(&new, off, c)
        });
        std::iter::once(kind.into_any_element()).chain(when).collect()
    }

    // `said` stands in the same frame, over the field.
    fn box_el(&self, said: Option<Div>, c: &Colors, cx: &Context<Self>) -> Div {
        let typed = !self.typed(cx).is_empty();
        let listening = self.voice.is_some();
        let hub = self.hub.read(cx);
        let running = thread::running(hub.rows("thread"), hub.unsynced.is_none()).filter(|_| !typed);
        let mic = on(cx, |t: &mut Self, window, cx| {
            if t.voice.take().is_none() {
                t.listen(window, cx);
            }
            cx.notify();
        });
        let (icon, label) = if listening {
            ("mic-filled", "Stop listening")
        } else {
            ("mic", "Speak")
        };
        let mic = IconButton::new("talk-mic", label, icon)
            .on(listening)
            .tip(label)
            .on_click(move |_, window, cx| mic(window, cx));
        let stop = running.is_some();
        let send = div()
            .id("ask-send")
            .debug_selector(|| "ask-send".into())
            .role(Role::Button)
            .aria_label(if stop { "Stop" } else { "Send" })
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(tokens::H_TREE)
            .rounded_full()
            .cursor_pointer()
            .bg(if typed || stop { c.primary } else { c.border })
            .child(kit::icon(
                if stop { "debug-stop" } else { "arrow-up" },
                tokens::ICON,
                if typed || stop { c.on_primary } else { c.fg_muted },
            ))
            .on_click(cx.listener(move |t, _, window, cx| match &running {
                Some(r) => t.apply(&[thread::stop(r)], cx),
                None => t.submit(window, cx),
            }));
        let note = self.note.clone().or_else(|| hub.status()).map(|n| {
            div()
                .px(tokens::SPACE_4)
                .text_size(tokens::TEXT_META)
                .text_color(c.fg_muted)
                .child(sentence(&n))
        });
        let field = Textarea::new(&self.input)
            .appearance(false)
            .text_size(tokens::TEXT_READING)
            .line_height(tokens::LINE_READING);
        let line = || div().flex().items_center().gap(tokens::SPACE_4).px(tokens::SPACE_4);
        let acts = [
            self.plus_el(cx).into_any_element(),
            mic.into_any_element(),
            send.into_any_element(),
        ];
        let reads = self.reads_el(c, cx);
        // At the foot of another page it is one line until something is typed.
        let inner = if self.within {
            let field = line()
                .items_end()
                .child(div().flex_1().min_w_0().child(field))
                .child(line().px_0().flex_none().children(acts));
            div()
                .flex()
                .flex_col()
                .gap(tokens::SPACE_8)
                .p(tokens::SPACE_6)
                .child(field)
                .children((!reads.is_empty()).then(|| line().children(reads)))
        } else {
            let lower = line()
                .child(self.side_el(cx))
                .children(reads)
                .child(div().flex_1())
                .children(acts);
            div()
                .flex()
                .flex_col()
                .gap(tokens::SPACE_12)
                .p(tokens::SPACE_8)
                .pt(tokens::SPACE_12)
                .child(field)
                .child(lower)
        };
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_8)
            .w_full()
            .max_w(COLUMN + tokens::SPACE_48)
            .mx_auto()
            .px(tokens::SPACE_24)
            .pb(tokens::SPACE_16)
            .children(note)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .children(said)
                    .child(inner)
                    .rounded(tokens::R_CARD)
                    .border_1()
                    .border_color(c.border_strong)
                    .bg(c.surf_card),
            )
    }

    fn keys(&self, page: Div, cx: &Context<Self>) -> Stateful<Div> {
        div()
            .id("talk")
            .key_context("Talk")
            .track_focus(&self.focus)
            .on_action(cx.listener(|t, _: &Escape, window, cx| {
                if t.within {
                    t.fold(cx);
                } else if std::mem::take(&mut t.finding) {
                    t.focus_field(window, cx);
                    cx.notify();
                } else {
                    cx.propagate();
                }
            }))
            .child(page)
    }

    // At the foot of another page: the box, which grows up with what was said once you go to it.
    fn within_el(&mut self, rows: &[Row], window: &Window, c: &Colors, cx: &mut Context<Self>) -> Div {
        let rows: Vec<Row> = rows.iter().filter(|r| thread::own(r)).cloned().collect();
        let some = !self.home && self.unfolded && !(rows.is_empty() && self.taken.is_empty());
        let said = some.then(|| {
            let all = press("talk-all", "See all", Button::quiet, false, cx, |_, _, cx| {
                cx.emit(Go(Page::Mordin));
            });
            let fold = look::quiet("talk-fold", "chevron-down", "Close", cx, |t, _, cx| t.fold(cx));
            let acts = div()
                .flex()
                .flex_none()
                .items_center()
                .justify_end()
                .gap(tokens::SPACE_4)
                .px(tokens::SPACE_8)
                .pt(tokens::SPACE_8)
                .child(all)
                .child(fold);
            div()
                .flex()
                .flex_col()
                .min_h_0()
                .max_h(window.viewport_size().height * WITHIN)
                .border_b_1()
                .border_color(c.border_card)
                .child(acts)
                .child(self.thread_el(&rows, c, cx))
        });
        div().flex().flex_col().flex_none().w_full().child(
            self.box_el(said, c, cx)
                .pt(tokens::SPACE_8)
                .on_mouse_down(MouseButton::Left, cx.listener(|t, _, _, cx| t.unfold(cx))),
        )
    }

    // A first conversation: the field in the middle, and what can be written in it.
    fn first_el(&self, c: &Colors, cx: &Context<Self>) -> Div {
        let example =
            |id: &'static str, icon: &'static str, title: &'static str, about: &'static str, words: &'static str| {
                let over = c.background_row_hover;
                div()
                    .id(id)
                    .flex()
                    .items_center()
                    .gap(tokens::SPACE_12)
                    .min_h(EXAMPLE_H)
                    .px(tokens::SPACE_12)
                    .rounded(tokens::R_CONTROL)
                    .text_size(tokens::TEXT_SMALL)
                    .cursor_pointer()
                    .hover(move |d| d.bg(over))
                    .child(kit::icon(icon, tokens::ICON_ROW, c.fg_muted))
                    .child(look::two(title, about, c))
                    .on_click(cx.listener(move |t, _, window, cx| {
                        t.input.update(cx, |i, cx| {
                            i.set_value(words, window, cx);
                            i.focus(window, cx);
                        });
                        t.keep(cx);
                    }))
            };
        let examples = div()
            .w_full()
            .max_w(COLUMN + tokens::SPACE_48)
            .mx_auto()
            .px(tokens::SPACE_24)
            .child(example(
                "talk-ask",
                "search",
                "Ask what was decided",
                "Mordin reads your meetings, mail and Slack",
                "What was decided about ",
            ))
            .child(example(
                "talk-task",
                "pass",
                "Write a task",
                "Such as: call the bank tomorrow at 10",
                "Call the bank tomorrow at 10",
            ))
            .child(example(
                "talk-job",
                "sparkle",
                "Give Mordin a job",
                "It looks something up and comes back",
                "Can you look up ",
            ));
        div()
            .flex()
            .flex_col()
            .flex_1()
            .justify_center()
            .child(self.box_el(None, c, cx))
            .child(examples)
    }
}

// What was said lately, in the page of Home.
pub struct Lately {
    talk: Entity<Talk>,
    _sub: Subscription,
}

impl Lately {
    pub fn new(talk: Entity<Talk>, cx: &mut Context<Self>) -> Self {
        let sub = cx.observe(&talk, |_, _, cx| cx.notify());
        Self { talk, _sub: sub }
    }
}

impl Render for Lately {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = Theme::of(cx).c;
        self.talk.update(cx, |t, cx| {
            let rows = t.lately(cx);
            t.column_el(&rows, &c, cx).py(tokens::SPACE_8)
        })
    }
}

impl Talk {
    fn lately(&self, cx: &App) -> Vec<Row> {
        let (hub, now) = (self.hub.read(cx), now_ms());
        let rows = thread::messages(hub.rows("thread"), hub.rows("items"), None);
        rows.into_iter().filter(|r| thread::lately(r, now)).cloned().collect()
    }

    // Changes with each new message and each answer. None when nothing was said lately.
    pub fn lately_mark(&self, cx: &App) -> Option<String> {
        let rows = self.lately(cx);
        let last = rows.last().map(|r| format!("{} {}", rows.len(), text(r, "state")));
        last.or_else(|| (!self.taken.is_empty()).then(String::new))
    }
}

impl Render for Talk {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = Theme::of(cx).c;
        let hub = self.hub.read(cx);
        let reading = hub.reading();
        let rows = thread::messages(hub.rows("thread"), hub.rows("items"), self.side());
        let rows: Vec<Row> = rows.into_iter().cloned().collect();
        let hint = if self.about().is_some() { HINT_ABOUT } else { HINT };
        if self.hint != hint {
            self.hint = hint;
            self.input.update(cx, |i, cx| i.set_placeholder(hint, window, cx));
        }
        let foot = self.within.then(|| self.within_el(&rows, window, &c, cx));
        let find = (!self.finding && !rows.is_empty()).then(|| {
            look::quiet("talk-find", "search", "Search in what was said", cx, |t, window, cx| {
                t.finding = true;
                t.search.update(cx, |i, cx| {
                    i.set_value("", window, cx);
                    i.focus(window, cx);
                });
                cx.notify();
            })
        });
        if let Some(foot) = foot {
            return self.keys(foot, cx);
        }
        let head = look::head("sparkle", "Mordin", &c).children(find);
        let page = look::page().child(head);
        let page = if self.finding {
            let close = look::quiet("talk-find-close", "close", "Close search", cx, |t, window, cx| {
                t.finding = false;
                t.focus_field(window, cx);
                cx.notify();
            });
            let field = kit::field(&c)
                .px(tokens::SPACE_8)
                .gap(tokens::SPACE_4)
                .child(kit::icon("search", tokens::ICON, c.fg_muted))
                .child(div().flex_1().child(Input::new(&self.search).appearance(false)))
                .child(close);
            page.child(div().flex_none().p(tokens::SPACE_8).child(field))
                .child(self.hits_el(&rows, &c, cx))
        } else if reading {
            page.child(
                div()
                    .flex_1()
                    .px(tokens::SPACE_24)
                    .child(kit::loading_lines("talk-loading", 4)),
            )
        } else if rows.is_empty() && self.taken.is_empty() {
            page.child(self.first_el(&c, cx))
        } else {
            page.child(self.thread_el(&rows, &c, cx))
                .child(self.box_el(None, &c, cx))
        };
        self.keys(page, cx).size_full()
    }
}
