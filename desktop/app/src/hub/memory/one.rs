// What stands beside the list: a suggestion with its answers, two memories that disagree, one that may be out of date, a
// memory with where it came from, or what an answer did.
use gpui_kit::prelude::*;
use gpui_kit::*;
use hubstore::sync::{Row, num, text};
use serde_json::{Value, json};
use tilework_gpui::Button;

use super::ask::{Ask, from, keep_both, keep_one, restored, retired, still_true};
use super::rules::{retired_line, told_to};
use super::write::Form;
use super::{Memory, OpenSession};
use crate::hub::look;
use crate::hub::pair::{did, foot, quiet, quote};
use crate::hub::rows::key;
use crate::hub::undo::Change;
use crate::hub::wiki::claims::{chat_of, state};
use crate::hub::wiki::rules::contest_of;
use crate::theme::dialog::Dialog;
use crate::theme::menu::{self, Entry};
use crate::theme::press::{filled, pill, press};
use crate::theme::{Colors, Theme, dialog, tokens};
use crate::time::now_ms;

// What `from` says of a memory you wrote on this page.
const BY_YOU: &str = "Written by you";
type Act = Box<dyn Fn(&mut Memory, &mut Context<Memory>)>;

pub const TWO: &str = "These two say different things";

// "Every new work session is told this, in all folders", or why none is.
fn told_line(f: &Row, facts: &[Row]) -> String {
    let told = told_to(f, facts);
    if told.starts_with("Every") {
        format!("Every new {} session is told this, in all folders.", text(f, "profile"))
    } else {
        told.replacen("No new chat", "No new session", 1)
    }
}

impl Memory {
    fn pin(&mut self, f: &Row, cx: &mut Context<Self>) {
        let (to, said) = if num(f, "pinned") > 0 {
            (Value::Null, "No longer on top of the list")
        } else {
            (json!(now_ms()), "On top of the list")
        };
        self.answer(vec![Change::new("facts", f, json!({ "pinned": to }))], said, cx);
    }

    fn more_of(&self, f: &Row, cx: &Context<Self>) -> Vec<Entry> {
        let entry = |label: &'static str, icon: &'static str, act: Act| {
            let me = cx.weak_entity();
            Entry::new(label, icon, move |_, cx| {
                let _ = me.update(cx, |m, cx| act(m, cx));
            })
        };
        let mut out = Vec::new();
        if state(f) != Some("retired") && state(f) != Some("proposed") && !self.away(cx) {
            let label = if num(f, "pinned") > 0 {
                "Take it from the top"
            } else {
                "Keep it on top"
            };
            let row = f.clone();
            out.push(entry(label, "pinned", Box::new(move |m, cx| m.pin(&row, cx))));
        }
        if let Some(chat) = chat_of(f).map(str::to_owned) {
            out.push(entry(
                "Open the session it came from",
                "comment",
                Box::new(move |_, cx| cx.emit(OpenSession(chat.clone()))),
            ));
        }
        let words = text(f, "text").to_owned();
        out.push(entry(
            "Copy",
            "copy",
            Box::new(move |m, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(words.clone()));
                m.answer(Vec::new(), "Copied", cx);
            }),
        ));
        out
    }

    // The memory in large words, where it came from, and the words it was made of.
    fn memory_el(f: &Row, c: &Colors) -> Div {
        let mut source = from(f, now_ms());
        if source.words.as_deref() == Some(BY_YOU) {
            source.head = source.head.replacen("From Memory", BY_YOU, 1);
            source.words = None;
        }
        let words = source.words.map(|w| match w.strip_prefix("Before: ") {
            Some(old) => div()
                .child(look::sect("Before", "", c))
                .child(look::prose(old.to_owned(), c).text_color(c.fg_muted)),
            None => quote(w.trim_matches(['"', '“', '”']), c).mt(tokens::SPACE_16),
        });
        look::column()
            .pt(tokens::SPACE_24)
            .child(look::title(text(f, "text").to_owned(), c))
            .child(quiet(source.head, c).pt(tokens::SPACE_4))
            .children(words)
    }

    fn edit_button(k: String, off: bool, cx: &Context<Self>) -> AnyElement {
        press("memory-edit", "Edit", pill, off, cx, move |m: &mut Self, window, cx| {
            m.start(Form::Words(k.clone()), window, cx);
        })
    }

    fn forget_button(f: &Row, off: bool, cx: &Context<Self>) -> AnyElement {
        let row = f.clone();
        press("memory-forget", "Forget", pill, off, cx, move |m: &mut Self, _, cx| {
            m.forgetting = Some(row.clone());
            cx.notify();
        })
    }

    fn ask_el(&self, ask: &Ask, c: &Colors, cx: &mut Context<Self>) -> Div {
        let now = now_ms();
        let off = self.away(cx) || self.rest.now(cx);
        let settle = |id: &'static str,
                      label: &'static str,
                      look: crate::theme::press::Look,
                      changes: Vec<Change>,
                      said: (&'static str, bool),
                      cx: &Context<Self>| {
            let ask = ask.clone();
            press(id, label, look, off, cx, move |m: &mut Self, _, cx| {
                m.settle_ask(&ask, changes.clone(), said, cx);
            })
        };
        match ask {
            Ask::Suggested { fact, old } => {
                let decide = |id: &'static str, label: &'static str, yes: bool, cx: &Context<Self>| {
                    let ask = ask.clone();
                    let look = if yes { filled } else { pill };
                    press(id, label, look, off, cx, move |m: &mut Self, _, cx| {
                        m.decide(&ask, yes, cx)
                    })
                };
                let old = old.as_ref().map(|old| {
                    div()
                        .child(look::sect("In place of", "", c))
                        .child(look::prose(text(old, "text").to_owned(), c).text_color(c.fg_muted))
                });
                Self::memory_el(fact, c)
                    .children(old)
                    .child(look::prose("May every new session remember this?", c).pt(tokens::SPACE_16))
                    .child(foot([
                        decide("memory-yes", "Yes", true, cx),
                        Self::edit_button(key(fact), off, cx),
                        decide("memory-no", "No", false, cx),
                    ]))
            }
            Ask::Disagree { new, old } => {
                let keep = |id: &'static str, f: &Row, other: &Row, cx: &Context<Self>| {
                    let changes = keep_one(f, other, now);
                    let button = settle(
                        id,
                        "Keep this one",
                        pill,
                        changes,
                        ("Settled, it is not asked again", true),
                        cx,
                    );
                    look::boxed(c)
                        .mx(px(0.))
                        .mt(px(0.))
                        .flex_1()
                        .min_w(px(200.))
                        .child(look::prose(text(f, "text").to_owned(), c))
                        .child(quiet(from(f, now).head, c))
                        .child(div().flex_1())
                        .child(div().flex().pt(tokens::SPACE_4).child(button))
                };
                let (first, second) = (keep("memory-keep-old", old, new, cx), keep("memory-keep", new, old, cx));
                let ids = (key(new), key(old));
                let again = press(
                    "memory-again",
                    "Write it again",
                    pill,
                    off,
                    cx,
                    move |m: &mut Self, window, cx| {
                        m.start(Form::Again(ids.0.clone(), ids.1.clone()), window, cx);
                    },
                );
                let both = settle(
                    "memory-both",
                    "Keep both",
                    pill,
                    vec![keep_both(new, old)],
                    ("Settled, it is not asked again", true),
                    cx,
                );
                look::column()
                    .pt(tokens::SPACE_24)
                    .child(look::title(TWO, c))
                    .child(quiet("Both are told to every session now", c).pt(tokens::SPACE_4))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(tokens::SPACE_12)
                            .mx(-tokens::SPACE_16)
                            .pt(tokens::SPACE_24)
                            .child(first)
                            .child(second),
                    )
                    .child(foot([again, both]))
            }
            Ask::Old { fact, why } => {
                let still = settle(
                    "memory-true",
                    "Still true",
                    filled,
                    vec![still_true(fact, now)],
                    ("Every new session is told this", true),
                    cx,
                );
                Self::memory_el(fact, c)
                    .child(quiet(why.clone(), c).pt(tokens::SPACE_16))
                    .child(look::prose("Is this still true?", c).pt(tokens::SPACE_8))
                    .child(foot([
                        still,
                        Self::edit_button(key(fact), off, cx),
                        Self::forget_button(fact, off, cx),
                    ]))
            }
        }
    }

    fn told_el(&self, f: &Row, c: &Colors, cx: &mut Context<Self>) -> Div {
        let off = self.away(cx) || self.rest.now(cx);
        let el = Self::memory_el(f, c);
        if state(f) == Some("retired") {
            let row = f.clone();
            let back = press(
                "memory-restore",
                "Bring it back",
                pill,
                off,
                cx,
                move |m: &mut Self, _, cx| {
                    m.filter = super::Filter::All;
                    m.answer(vec![restored(&row, now_ms())], "Every new session is told this", cx);
                },
            );
            return el
                .child(quiet(retired_line(f, now_ms()).replace("Retired", "Forgotten"), c).pt(tokens::SPACE_16))
                .child(foot([back]));
        }
        let right = contest_of(f).map(|_| {
            let row = f.clone();
            press(
                "memory-right",
                "It is right",
                pill,
                off,
                cx,
                move |m: &mut Self, _, cx| {
                    let changes = vec![Change::new("facts", &row, json!({ "contested": null }))];
                    m.answer(changes, "Every new session is told this", cx);
                },
            )
        });
        // What is typed waits for the Mac, so Edit works without it.
        let edit = Self::edit_button(key(f), false, cx);
        let buttons = [edit, Self::forget_button(f, off, cx)].into_iter().chain(right);
        el.child(look::prose(told_line(f, self.facts(cx)), c).pt(tokens::SPACE_16))
            .child(foot(buttons))
    }

    fn done_el(&self, c: &Colors, cx: &mut Context<Self>) -> Option<Div> {
        let done = self.answered.as_ref()?;
        let more = !self.asks(cx).is_empty();
        let next = more.then(|| press("memory-next", "Next", pill, false, cx, |m: &mut Self, _, cx| m.next(cx)));
        let undo = press(
            "memory-undo",
            "Undo",
            Button::quiet,
            false,
            cx,
            |m: &mut Self, _, cx| {
                m.close_note(true, cx);
            },
        );
        Some(
            look::column()
                .pt(tokens::SPACE_24)
                .child(look::title(done.title.clone(), c))
                .child(did(done.said, done.yes, c))
                .child(foot(next.into_iter().chain([undo]))),
        )
    }

    pub(super) fn pane_el(&self, cx: &mut Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        let shows = self.shows(cx);
        if self.answered.is_none() && shows.as_ref().is_some_and(|k| k.starts_with("folder:")) {
            return self.folder.clone().into_any_element();
        }
        let asks = self.asks(cx);
        let ask = asks.iter().find(|a| Some(a.id()) == shows);
        let fact = shows.as_ref().and_then(|k| self.fact(k, cx));
        let (name, body, more) = if let Some(done) = self.done_el(&c, cx) {
            ("Waits for you", done, None)
        } else if let Some(ask) = ask {
            let more = match ask {
                Ask::Suggested { fact, .. } | Ask::Old { fact, .. } => Some(self.more_of(fact, cx)),
                Ask::Disagree { .. } => None,
            };
            ("Waits for you", self.ask_el(ask, &c, cx), more)
        } else if let Some(f) = &fact {
            ("Memory", self.told_el(f, &c, cx), Some(self.more_of(f, cx)))
        } else {
            return crate::theme::nothing("Choose a memory", "", None, &c).into_any_element();
        };
        let id = shows.unwrap_or_default();
        let scroll = self.scroll.show(&id, true).clone();
        look::page()
            .child(look::head("lightbulb", name, &c).children(more.map(|m| menu::more("memory-more", m))))
            .child(
                div()
                    .id("memory-one")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&scroll)
                    .child(body),
            )
            .into_any_element()
    }

    pub(super) fn question_el(&self, cx: &mut Context<Self>) -> Option<Dialog> {
        let f = self.forgetting.clone()?;
        let ask = dialog::dialog(
            "memory-forget-ask",
            "Forget this?",
            "",
            "Forget",
            cx.listener(move |m, _, _, cx| {
                m.forgetting = None;
                m.at = None;
                m.answer(
                    vec![retired(&f, now_ms())],
                    "Forgotten. You find it with the filter",
                    cx,
                );
            }),
            cx.listener(|m, _, _, cx| {
                m.forgetting = None;
                cx.notify();
            }),
        );
        Some(ask.deletes())
    }

    pub(super) fn one_state(&self, cx: &App) -> Value {
        let k = self.shows(cx).unwrap_or_default();
        self.fact(k.trim_start_matches("old:"), cx).map_or(Value::Null, |f| {
            let source = from(&f, now_ms());
            json!({
                "text": text(&f, "text"),
                "state": state(&f),
                "from": source.head,
                "words": source.words,
                "told": told_to(&f, self.facts(cx)),
            })
        })
    }
}
