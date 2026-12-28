// The page beside the list: the head with what can be done at once, the words, and the answers of each kind.
use std::rc::Rc;

use gpui_kit::component::input::Textarea;
use gpui_kit::prelude::*;
use gpui_kit::*;
use hubstore::sync::{Row, text};
use tilework_gpui::Button;

use super::super::first::{FULL, focus_of, later};
use super::super::send::can_reply;
use super::super::today::Today;
use super::super::{Home, OpenMeeting, OpenTask};
use super::card::Card;
use super::needs::{BRIEF, need_of, unsure};
use super::reply::small;
use crate::chat::{answered_line, decided_line};
use crate::hub::look;
use crate::hub::rows::key;
use crate::hub::tasks::actions::{self, Deed, Shift};
use crate::hub::tasks::old::{self, Answer};
use crate::needs::{Ask, Call};
use crate::protocol::ClientMessage;
use crate::shell::away;
use crate::store;
use crate::theme::menu::{self, Entry};
use crate::theme::press::{filled, pill, press};
use crate::theme::{Colors, Theme, tokens};
use crate::time::{clock, now_ms, week_day};

const NEXT_WEEK_HOUR: i64 = 8 * 3_600_000;

// Closes it without a reply, as it was solved in another way.
pub(in crate::hub::home) const TAKEN_CARE: &str = "Taken care of";

pub(in crate::hub::home) fn foot(buttons: impl IntoIterator<Item = AnyElement>) -> Div {
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(tokens::SPACE_8)
        .pt(tokens::SPACE_24)
        .children(buttons)
}

// What one thing has at its head and under its words.
#[derive(Default)]
pub(in crate::hub::home) struct Parts {
    pub ends: Vec<AnyElement>,
    // What Later puts off, and by when it is needed. None for what cannot wait.
    pub later: Option<(Vec<Row>, Option<i64>)>,
    pub body: Option<Div>,
}

impl Home {
    // Writes what an answer does. The page says so with its Undo.
    pub(in crate::hub::home) fn act_on(&mut self, k: &str, deed: Deed, cx: &mut Context<Self>) {
        self.hub.update(cx, |hub, cx| hub.apply(&deed.changes, cx));
        let (hub, changes) = (self.hub.downgrade(), deed.changes);
        let back = move |cx: &mut App| {
            let _ = hub.update(cx, |hub, cx| hub.take_back(changes.clone(), cx));
        };
        self.say_done(k, deed.said, Some(Rc::new(back)), cx);
    }

    fn deed_button(
        id: &'static str,
        label: &'static str,
        look: crate::theme::press::Look,
        rests: bool,
        (k, r): (&str, &Row),
        deed: impl Fn(&Row, &[Row]) -> Deed + 'static,
        cx: &Context<Self>,
    ) -> AnyElement {
        let (k, r) = (k.to_owned(), r.clone());
        press(id, label, look, rests, cx, move |h, _, cx| {
            let deed = deed(&r, h.hub.read(cx).rows("items"));
            h.act_on(&k, deed, cx);
        })
    }

    fn later_el(&self, card: &Card, rows: Vec<Row>, by: Option<i64>, cx: &Context<Self>) -> AnyElement {
        let home = cx.weak_entity();
        let now = now_ms();
        let mut times = later(now, by);
        if by.is_none() {
            let monday = Shift::NextWeek.at(now).map(crate::time::day_start);
            times.extend(monday.map(|at| ("Next week".to_owned(), at + NEXT_WEEK_HOUR)));
        }
        let entries = times.into_iter().map(|(label, at)| {
            let (home, k, name, rows) = (home.clone(), card.key.clone(), card.title.clone(), rows.clone());
            let note = if label == "Next week" {
                week_day(at, now)
            } else {
                clock(at)
            };
            Entry::new(label, "history", move |_, cx| {
                let _ = home.update(cx, |h, cx| h.put_off(&k, &name, &rows, (at, by), cx));
            })
            .note(note)
        });
        menu::icon("home-later", "history", "Later", entries.collect()).into_any_element()
    }

    fn chat_parts(&mut self, k: &str, call: &Call, rests: bool, c: &Colors, cx: &mut Context<Self>) -> Parts {
        let row = call.row.clone();
        let open = press(
            "home-chat",
            "Open the session",
            Button::quiet,
            false,
            cx,
            move |h, _, cx| {
                h.needs.update(cx, |n, cx| n.open(&row, cx));
            },
        );
        let wait = away::answer_wait(cx);
        let off = rests || wait.is_some();
        let answer = |id: &'static str, label: &str, look, line: String, msg: ClientMessage, cx: &mut Context<Self>| {
            let (call, k) = (call.clone(), k.to_owned());
            press(id, label.to_owned(), look, off, cx, move |h, _, cx| {
                h.answer(&k, &call, line.clone(), msg.clone(), cx);
            })
        };
        let mut own = None;
        let buttons = match &call.ask {
            Ask::Pick { id, question, options } => {
                let ids = ["home-pick", "home-other"];
                let picks = options.iter().zip(ids).map(|(option, name)| {
                    let msg = ClientMessage::Answer {
                        id: id.clone(),
                        answers: [(question.clone(), option.clone())].into(),
                    };
                    answer(name, option, pill, answered_line([option.as_str()]), msg, cx)
                });
                let picks: Vec<AnyElement> = picks.collect();
                own = Some((id.clone(), question.clone()));
                picks
            }
            Ask::Allow { id, title } => {
                let mut decide = |allow: bool, name, label, look| {
                    let msg = ClientMessage::Permission {
                        id: id.clone(),
                        allow,
                        always: false,
                        note: None,
                        read: false,
                        changes: None,
                    };
                    answer(name, label, look, decided_line("", title, allow, false), msg, cx)
                };
                vec![
                    decide(true, "home-allow", "Allow", filled),
                    decide(false, "home-deny", "Deny", pill),
                ]
            }
            Ask::Open => {
                let row = call.row.clone();
                let label = if call.plan {
                    "Read the plan"
                } else {
                    "Answer in the session"
                };
                vec![press("home-read", label, filled, rests, cx, move |h, _, cx| {
                    h.needs.update(cx, |n, cx| n.open(&row, cx));
                })]
            }
        };
        let own = own.map(|(id, question)| {
            let (call, k) = (call.clone(), k.to_owned());
            let empty = self.words.read(cx).value().trim().is_empty();
            let send = press("home-words", "Send", filled, off || empty, cx, move |h, window, cx| {
                let words = h.words.read(cx).value().trim().to_owned();
                h.words.update(cx, |w, cx| w.set_value("", window, cx));
                let msg = ClientMessage::Answer {
                    id: id.clone(),
                    answers: [(question.clone(), words.clone())].into(),
                };
                h.answer(&k, &call, answered_line([words.as_str()]), msg, cx);
            });
            look::boxed(c)
                .child(
                    div()
                        .mx(-tokens::SPACE_8)
                        .child(Textarea::new(&self.words).appearance(false)),
                )
                .child(div().flex().justify_end().child(send))
        });
        let body = div()
            .children(call.ask.id().and_then(|id| self.why_not(id, c, cx)))
            .child(foot(buttons))
            .children(own)
            .children(
                wait.filter(|_| call.ask.id().is_some())
                    .map(|w| small(w, c.fg_muted).pt(tokens::SPACE_12)),
            );
        Parts {
            ends: vec![open],
            later: Some((Vec::new(), None)),
            body: Some(body),
        }
    }

    // Why the last answer did not arrive.
    pub(in crate::hub::home) fn why_not(&self, id: &str, c: &Colors, cx: &App) -> Option<Div> {
        let why = self.store.read(cx).not_sent(id)?;
        Some(small(format!("Not sent: {why}"), c.err).pt(tokens::SPACE_8))
    }

    // It goes out once its Undo is over.
    fn answer(&mut self, k: &str, call: &Call, line: String, msg: ClientMessage, cx: &mut Context<Self>) {
        let Some(id) = call.ask.id().map(str::to_owned) else {
            return;
        };
        let said = if line.starts_with("Answered: ") {
            format!("Answered, {} goes on", call.title)
        } else {
            line.clone()
        };
        let store = self.store.downgrade();
        let undone = id.clone();
        let back = move |cx: &mut App| {
            let _ = store.update(cx, |s, cx| s.take_back(&undone, cx));
        };
        // Before the answer is held, as the session leaves the list then.
        self.say_done(k, said, Some(Rc::new(back)), cx);
        self.store.update(cx, |s, cx| {
            s.hold(&id, call.chat.clone(), line, store::Go::Chat(msg), cx);
        });
    }

    fn old_parts(&self, k: &str, r: &Row, rests: bool, cx: &Context<Self>) -> Parts {
        let row = Rc::new(r.clone());
        let days = old::DAYS.into_iter().map(|(label, shift)| {
            let (home, row, k) = (cx.weak_entity(), row.clone(), k.to_owned());
            Entry::new(label, "calendar", move |_, cx| {
                let deed = Answer::Another(shift).deed(std::slice::from_ref(&row), now_ms());
                let _ = home.update(cx, |h, cx| h.act_on(&k, deed, cx));
            })
        });
        let day = menu::choose("home-old-day", days.collect())
            .none("Another day")
            .into_any_element();
        let say = |answer: Answer| move |r: &Row, _: &[Row]| answer.deed(std::slice::from_ref(r), now_ms());
        let of = (k, r);
        let body = foot([
            Self::deed_button(
                "home-old-today",
                "Do it today",
                filled,
                rests,
                of,
                say(Answer::Today),
                cx,
            ),
            day,
            Self::deed_button("home-old-drop", "Drop it", pill, rests, of, say(Answer::Drop), cx),
            div().flex_1().into_any_element(),
            Self::open_task(r, cx),
        ]);
        Parts {
            ends: vec![],
            later: Some((vec![r.clone()], None)),
            body: Some(body),
        }
    }

    fn open_task(r: &Row, cx: &Context<Self>) -> AnyElement {
        let row = r.clone();
        press(
            "home-task",
            "Open the task",
            Button::quiet,
            false,
            cx,
            move |_, _, cx| {
                cx.emit(OpenTask(row.clone()));
            },
        )
    }

    fn task_parts(&self, k: &str, r: &Row, rests: bool, c: &Colors, cx: &mut Context<Self>) -> Parts {
        if old::waits(r) {
            return self.old_parts(k, r, rests, cx);
        }
        let of = (k, r);
        if let Some(why) = unsure(r).filter(|_| self.sending(&key(r)).is_none()) {
            let _ = why;
            let body = foot([
                Self::deed_button(
                    "home-done",
                    "Done",
                    filled,
                    rests,
                    of,
                    |r, rows| actions::done(r, rows, now_ms()),
                    cx,
                ),
                Self::deed_button(
                    "home-not-done",
                    "Not done",
                    pill,
                    rests,
                    of,
                    |r, _| actions::not_done(r),
                    cx,
                ),
                div().flex_1().into_any_element(),
                Self::open_task(r, cx),
            ]);
            return Parts {
                later: Some((vec![r.clone()], None)),
                body: Some(body),
                ends: vec![],
            };
        }
        let mut ends = Vec::new();
        let url = text(r, "source_url").to_owned();
        if crate::hub::tasks::rules::is_link(&url) && !url.contains("session=") {
            let label = if text(r, "source") == "slack" {
                "Open in Slack"
            } else {
                "Open it"
            };
            ends.push(look::quiet("home-open", "link-external", label, cx, move |_, _, cx| {
                cx.open_url(&url);
            }));
        }
        let by = focus_of(r).and_then(|f| f.by);
        let later = Some((vec![r.clone()], by));
        // Someone asked, and Mordin did not write an answer: is it yours at all?
        let found = text(r, "status") == "suggested" && super::super::send::draft_of(r).is_none();
        if found {
            let write = (can_reply(r) && self.writing.is_none()).then(|| {
                let row = r.clone();
                press(
                    "home-write",
                    "Write a reply",
                    Button::quiet,
                    false,
                    cx,
                    move |h, window, cx| {
                        h.open_reply(&row, window, cx);
                        let focus = h.reply.input.clone();
                        gpui_kit::Focusable::focus_handle(&focus, cx).focus(window, cx);
                    },
                )
            });
            let written = self.writing.as_ref().is_some_and(|w| key(w) == key(r));
            let body = div()
                .child(foot(
                    [
                        Self::deed_button(
                            "home-add",
                            "Add to my tasks",
                            filled,
                            rests,
                            of,
                            |r, _| actions::accept(r),
                            cx,
                        ),
                        Self::deed_button(
                            "home-not-mine",
                            "Not mine",
                            pill,
                            rests,
                            of,
                            |r, _| actions::dismiss(r),
                            cx,
                        ),
                    ]
                    .into_iter()
                    .chain(write),
                ))
                .children(written.then(|| self.reply_el(r, None, rests, c, cx)));
            return Parts {
                ends,
                later,
                body: Some(body),
            };
        }
        let done = |r: &Row, rows: &[Row]| actions::done(r, rows, now_ms());
        let taken = Self::deed_button("home-without", TAKEN_CARE, pill, rests, of, done, cx);
        let body = if can_reply(r) {
            self.reply_el(r, Some(taken), rests, c, cx)
        } else {
            foot([taken, Self::open_task(r, cx)])
        };
        Parts {
            ends,
            later,
            body: Some(body),
        }
    }

    fn full_parts(&self, now: i64, c: &Colors, cx: &App) -> Option<Parts> {
        let full = self.hub.read(cx).full(now)?;
        let rows = full.waits.iter().enumerate().map(|(i, w)| {
            let since = w.since.map(|t| format!("since {}", clock(t)));
            let end = since.or_else(|| w.due.map(|t| format!("due {}", clock(t))));
            look::tall(("home-wait", i), c)
                .child(look::name(w.what.clone(), c))
                .children(end.map(|t| look::fact(t, c.fg_muted)))
        });
        let body = div().child(look::sect("What waits", "", c)).children(rows);
        Some(Parts {
            body: (!full.waits.is_empty()).then_some(body),
            ..Parts::default()
        })
    }

    fn parts(&mut self, k: &str, t: &Today, now: i64, rests: bool, cx: &mut Context<Self>) -> Option<Parts> {
        let c = Theme::of(cx).c;
        let c = &c;
        if k == BRIEF {
            return Some(self.brief_parts(t, now, c, cx));
        }
        if k == FULL {
            return self.full_parts(now, c, cx);
        }
        if let Some(call) = self.call(k, cx) {
            return Some(self.chat_parts(k, &call, rests, c, cx));
        }
        if let Some(r) = self.setup.read(cx).rows().iter().find(|r| r.id == k).cloned() {
            let act = self.setup.update(cx, |s, cx| s.act_el(&r, None, c, cx));
            return Some(Parts {
                later: Some((Vec::new(), None)),
                body: Some(act.pt(tokens::SPACE_24)),
                ends: vec![],
            });
        }
        if let Some(parts) = self.other_parts(k, rests, c, cx) {
            return Some(parts);
        }
        if let Some(b) = self.batch_of(k) {
            return Some(Parts {
                body: Some(self.sent_el(b, c, cx)),
                ..Parts::default()
            });
        }
        if k.starts_with("same:") {
            return self.same_parts(k, now, rests, c, cx);
        }
        if k.starts_with("after:") {
            return self.after_parts(k, now, rests, c, cx);
        }
        let row = self.item(k, cx)?;
        Some(self.task_parts(k, &row, rests, c, cx))
    }

    // Opens the field of the reply for the one that shows, once this frame is drawn.
    fn ready_reply(&self, k: &str, window: &mut Window, cx: &mut Context<Self>) {
        if k.starts_with("same:") {
            return self.ready_all(k, now_ms(), window, cx);
        }
        let Some(r) = self.item(k, cx) else { return };
        let open = self.writing.as_ref().is_some_and(|w| key(w) == key(&r));
        let draft = super::super::send::draft_of(&r);
        let wants = can_reply(&r) && !old::waits(&r) && need_of(&r).is_some() && !self.is_going(k);
        if !wants || (!open && draft.is_none() && text(&r, "status") == "suggested") {
            return;
        }
        let draft = draft.unwrap_or_default();
        if open && self.reply.base() == draft {
            return;
        }
        cx.defer_in(window, move |h, window, cx| {
            if open {
                h.reply.follow(&draft, window, cx);
            } else {
                h.open_reply(&r, window, cx);
            }
        });
    }

    pub(super) fn pane(
        &mut self,
        k: Option<String>,
        t: &Today,
        now: i64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let c = Theme::of(cx).c;
        let frame = |ends: Vec<AnyElement>, card: &Card, more: Option<Div>, scroll: &ScrollHandle| {
            let said = (!card.said.is_empty()).then(|| look::prose(card.said.clone(), &c).pt(tokens::SPACE_24));
            let why = (!card.why.is_empty()).then(|| look::prose(card.why.clone(), &c).text_color(c.fg_muted));
            let column = look::column()
                .child(look::title(card.title.clone(), &c))
                .child(look::by(&card.who, &card.by, &c))
                .children(said)
                .children(why.map(|w| w.pt(tokens::SPACE_12)))
                .children(more);
            div()
                .flex()
                .flex_col()
                .size_full()
                .child(look::head(card.icon, card.path.clone(), &c).children(ends))
                .child(
                    div()
                        .id("needs-body")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .track_scroll(scroll)
                        .child(column),
                )
        };
        if let Some(done) = &self.inbox.done {
            let icon = ("check", c.ok);
            let next = done.next.clone();
            let more = self.done_el(done.said.clone(), icon, next, done.back.is_some(), cx);
            return frame(vec![], &done.card.clone(), Some(more), &self.inbox.body);
        }
        let shown = k.and_then(|k| Some((self.card(&k, t, cx)?, k)));
        let Some((card, k)) = shown else { return div() };
        let going = self.is_going(&k).then(|| self.item(&k, cx)).flatten();
        if let Some((words, undo)) = going.and_then(|r| self.going_words(&r)) {
            let next = self.going_next(&k, cx);
            let more = self.done_el(words, ("send", c.fg_muted), next, undo, cx);
            return frame(vec![], &card, Some(more), &self.inbox.body);
        }
        self.ready_reply(&k, window, cx);
        // Its buttons rest for a moment when it came up by itself.
        let rests = self.rest.of(&k, cx);
        let Some(parts) = self.parts(&k, t, now, rests, cx) else {
            return div();
        };
        let mut ends = parts.ends;
        if let Some((rows, by)) = parts.later {
            ends.push(self.later_el(&card, rows, by, cx));
        }
        frame(ends, &card, parts.body, &self.inbox.body)
    }

    pub(in crate::hub::home) fn open_meeting(k: String, cx: &Context<Self>) -> AnyElement {
        press(
            "home-meeting",
            "Open the meeting",
            Button::quiet,
            false,
            cx,
            move |_, _, cx| {
                cx.emit(OpenMeeting(k.clone()));
            },
        )
    }
}
