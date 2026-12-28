// The reply under a message: Mordin's draft in a field, to change by hand or in words, and what happens after Send.
use gpui_kit::component::input::{Input, InputState, Textarea};
use gpui_kit::prelude::*;
use gpui_kit::*;
use hubstore::sync::Row;
use serde_json::json;
use tilework_gpui::{Button, IconButton};

use super::super::ask_first::{AskFirst, to_ask};
use super::super::first::sentence;
use super::super::send::{Stage, draft_of, you_decide};
use super::super::{Home, Said};
use super::card::MORDIN;
use crate::hub::look::{boxed, from};
use crate::hub::rows::{key, person};
use crate::shell::away;
use crate::store::UNDO;
use crate::theme::press::{Look, filled, on, pill, press};
use crate::theme::{Colors, kit, tokens};
use crate::time::now_ms;

// Asking Mordin to write the draft another way.
#[derive(Default)]
pub struct Change {
    pub input: Option<Entity<InputState>>,
    // The task it is about, while the field shows.
    pub row: Option<String>,
    busy: bool,
    // Why it did not work, or what changed.
    says: Option<String>,
}

impl Home {
    fn ask_change(&mut self, r: &Row, window: &mut Window, cx: &mut Context<Self>) {
        let k = key(r);
        let change = &mut self.inbox.change;
        change.says = None;
        if change.row.as_ref() == Some(&k) {
            change.row = None;
        } else {
            change.row = Some(k);
            if let Some(input) = &change.input {
                input.update(cx, |i, cx| {
                    i.set_value("", window, cx);
                    i.focus(window, cx);
                });
            }
        }
        cx.notify();
    }

    // Enter in its field. The new draft is saved on the task, and the field of the reply follows it.
    pub(in crate::hub::home) fn change_draft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let words = self
            .inbox
            .change
            .input
            .as_ref()
            .map(|i| i.read(cx).value().trim().to_owned());
        let Some((words, row)) = words.filter(|w| !w.is_empty()).zip(self.writing.clone()) else {
            return;
        };
        if self.inbox.change.busy || self.inbox.change.row != Some(key(&row)) {
            return;
        }
        self.inbox.change.busy = true;
        self.inbox.change.says = None;
        let draft = self.reply.text(cx).trim().to_owned();
        let api = self.hub.read(cx).api();
        cx.spawn_in(window, async move |this, cx| {
            let ask = row.clone();
            let got = cx.background_spawn(async move { api.hub_change_draft(&ask, &draft, &words) });
            let got = got.await;
            let _ = this.update_in(cx, |h, window, cx| {
                h.inbox.change.busy = false;
                match got {
                    Ok((draft, note)) => {
                        h.edit(&row, json!({ "draft": draft }), cx);
                        if h.writing.as_ref().is_some_and(|w| key(w) == key(&row)) {
                            let base = draft_of(&row).unwrap_or_default();
                            h.reply.put(&draft, &base, window, cx);
                        }
                        h.inbox.change.row = None;
                        h.inbox.change.says = Some(note).filter(|n| !n.is_empty());
                    }
                    Err(why) => h.inbox.change.says = Some(why),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn change_el(&self, r: &Row, c: &Colors) -> Option<Div> {
        let change = &self.inbox.change;
        if change.busy {
            return Some(small("Changing the draft…", c.fg_muted));
        }
        let open = change.row.as_ref() == Some(&key(r));
        let field = change.input.as_ref().filter(|_| open).map(|input| {
            kit::field(c)
                .debug_selector(|| "reply-change".into())
                .child(Input::new(input).appearance(false))
        });
        let says = change.says.clone().map(|says| small(says, c.fg_muted));
        (field.is_some() || says.is_some()).then(|| {
            div()
                .flex()
                .flex_col()
                .gap(tokens::SPACE_8)
                .children(says)
                .children(field)
        })
    }

    pub(in crate::hub::home) fn reply_field(&self) -> Div {
        let field = Textarea::new(&self.reply.input)
            .appearance(false)
            .text_size(tokens::TEXT_READING)
            .line_height(tokens::LINE_READING);
        div()
            .debug_selector(|| "home-reply".into())
            .mx(-tokens::SPACE_8)
            .child(field)
    }

    // The reply to `r` in its box, None for one that nobody can reply to from here.
    // `taken` closes it without a reply.
    pub(super) fn reply_el(
        &self,
        r: &Row,
        taken: Option<AnyElement>,
        rests: bool,
        c: &Colors,
        cx: &mut Context<Self>,
    ) -> Div {
        let k = key(r);
        let going = self.sending(&k);
        let failed = going.and_then(|s| match &s.stage {
            Stage::Failed(why) => Some(format!("{} It is still here.", sentence(why))),
            _ => None,
        });
        let failed = failed.or_else(|| self.failed_why(&k).map(|why| format!("Not sent: {why}")));
        let again = failed.is_some();
        let draft = draft_of(r);
        let typed = self.reply.text(cx).trim().to_owned();
        let changed = draft.as_deref().is_some_and(|d| d.trim() != typed);
        let decide = you_decide(r) && draft.is_some();
        let when = match (&draft, changed) {
            (None, _) => "",
            _ if decide => "suggested by Mordin, you decide",
            (Some(_), true) => "written by Mordin, changed by you",
            _ => "written by Mordin",
        };
        let who = if draft.is_some() { MORDIN } else { "You" };
        let wait = away::mordin_wait(cx);
        let off = rests || wait.is_some();
        let first = to_ask(r, &typed).map(|first| {
            let (row, body) = (r.clone(), typed.clone());
            press("home-ask", first.label(), pill, off, cx, move |h, _, cx| {
                h.ask_first(row.clone(), body.clone(), cx);
            })
        });
        let asked = AskFirst::of(r).and_then(|a| a.asked_line(&typed, now_ms()));
        let change = draft.is_some().then(|| {
            let row = r.clone();
            let ask = on(cx, move |h, window, cx| h.ask_change(&row, window, cx));
            let label = "Ask Mordin to change it";
            IconButton::new("home-change", label, "sparkle")
                .tip(label)
                .disabled(wait.is_some())
                .on_click(move |_, window, cx| ask(window, cx))
        });
        let copy = again.then(|| {
            let copied = typed.clone();
            press("home-copy", "Copy it", Button::quiet, false, cx, move |_, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(copied.clone()));
                cx.emit(Said {
                    text: "Copied".to_owned(),
                    back: None,
                });
            })
        });
        // The draft of the ask is what you have to decide, so nothing asks for a quick Send.
        let look: Look = if decide && !changed { pill } else { filled };
        let label = if again { "Send again" } else { "Send" };
        let send = press(
            "home-send",
            label,
            look,
            off || typed.is_empty(),
            cx,
            |h, window, cx| {
                h.send_written(window, cx);
            },
        );
        boxed(c)
            .child(from(who, "Reply", when, c))
            .children(failed.map(|why| small(why, c.err)))
            .child(self.reply_field())
            .children(asked.map(|line| small(line, c.fg_muted)))
            .children(self.change_el(r, c))
            .children(wait.map(|why| small(why, c.fg_muted)))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(tokens::SPACE_8)
                    .children(change)
                    .children(copy)
                    .children(first)
                    .children(taken)
                    .child(send),
            )
    }

    // What the page says while a reply is on its way.
    pub(in crate::hub::home) fn going_words(&self, r: &Row) -> Option<(String, bool)> {
        let s = self.sending(&key(r))?;
        let to = s.asks.as_ref().map_or_else(|| person(r).to_owned(), |a| a.who.clone());
        Some(match s.stage {
            Stage::Waits if s.asks.is_some() => (
                format!(
                    "Your question goes to {to} in {} seconds: {}",
                    UNDO.as_secs(),
                    s.asks.as_ref().map_or("", |a| a.question.as_str())
                ),
                true,
            ),
            Stage::Waits => (format!("Goes out in {} seconds", UNDO.as_secs()), true),
            _ => ("Sending".into(), false),
        })
    }
}

pub(in crate::hub::home) fn small(text: impl Into<SharedString>, color: Hsla) -> Div {
    div().text_size(tokens::TEXT_META).text_color(color).child(text.into())
}
