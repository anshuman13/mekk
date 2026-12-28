// A message you send while the Mac does not answer. It waits in a line over the box and goes when the Mac is back, also when
// another session shows by then. Its text is in the drafts, so after a restart it is back in the box of its session.
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::{Composer, message, shell_command};
use crate::chat::above;
use crate::shell::away::{self, Away};
use crate::theme::{Colors, kit};

pub(super) struct Parked {
    // Chat ids are of one Mac.
    mac: String,
    chat: String,
    key: String,
    id: String,
    text: String,
}

impl Composer {
    // A command for the terminal, a new session and what goes with a page beside the session need the Mac now.
    pub(super) fn parks(&self, text: &str, cx: &App) -> bool {
        let store = self.store.read(cx);
        store.fresh().is_none()
            && !store.chat_id().is_empty()
            && shell_command(text).is_none()
            && self.reads.is_none()
            && !self.design.read(cx).takes_box(cx)
    }

    pub(super) fn park(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.text(cx).trim().to_owned();
        if text.is_empty() || self.files.hold(&self.key) || !self.parks(&text, cx) {
            return;
        }
        self.voice = None;
        self.past = None;
        // One waits for each session: what you add goes with it.
        let before = self.parked.iter().position(|p| p.key == self.key);
        let before = before.map(|i| self.parked.remove(i));
        let text = before
            .as_ref()
            .map_or(text.clone(), |p| format!("{}\n\n{text}", p.text));
        let id = uuid::Uuid::new_v4().to_string();
        self.drafts.update(cx, |d, cx| {
            if let Some(before) = &before {
                d.landed(&before.id);
            }
            d.send(&self.key, &id, &text);
            d.save_soon(cx);
        });
        let store = self.store.read(cx);
        self.parked.push(Parked {
            mac: store.api().base().to_owned(),
            chat: store.chat_id().to_owned(),
            key: self.key.clone(),
            id,
            text,
        });
        self.clear(window, cx);
        cx.notify();
    }

    // Undo: the text is back in the box.
    pub fn unpark(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(i) = self.parked.iter().position(|p| p.key == self.key) {
            let id = self.parked.remove(i).id;
            self.sent(&id, false, window, cx);
            cx.notify();
        }
    }

    // Sends what waited. What does not arrive is back in the box of its session.
    pub(super) fn go_parked(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let store = self.store.read(cx);
        if self.parked.is_empty() || !store.linked || !store.chats.settled {
            return;
        }
        let (mac, open) = (store.api().base().to_owned(), store.chat_id().to_owned());
        for p in std::mem::take(&mut self.parked) {
            if p.mac != mac {
                self.sent(&p.id, false, window, cx);
                continue;
            }
            let live = self.store.read(cx).chats.live.iter().find(|l| l.id == p.chat);
            let running = live.is_some_and(|l| l.running);
            let Some(msg) = message(&p.text, running, false, p.id.clone()) else {
                self.sent(&p.id, false, window, cx);
                continue;
            };
            self.drafts.update(cx, |d, _| d.remember(&p.text));
            let sent = self.store.update(cx, |s, cx| match p.chat == open {
                true => s.say(&p.id, &p.text, msg, cx),
                false => s.post_in(p.chat.clone(), msg, cx),
            });
            cx.spawn_in(window, async move |this, cx| {
                let ok = sent.await;
                let _ = this.update_in(cx, |c, window, cx| c.sent(&p.id, ok, window, cx));
            })
            .detach();
        }
        cx.notify();
    }

    // The line over the box.
    pub fn parked_line(this: &Entity<Self>, c: &Colors, cx: &App) -> Option<Div> {
        let me = this.read(cx);
        let waits = me.parked.iter().find(|p| p.key == me.key)?;
        let when = match away::now(cx) {
            Away::Mac(mac) => format!("Goes when {mac} is back"),
            _ => "Sending…".to_owned(),
        };
        let this = this.clone();
        let undo = kit::button("parked-undo", "Undo", c)
            .debug_selector(|| "parked-undo".into())
            .on_click(move |_, window, cx| this.update(cx, |b, cx| b.unpark(window, cx)));
        let text = waits.text.split_whitespace().collect::<Vec<_>>().join(" ");
        let line = above::says(format!("Next: {text}"), c)
            .child(div().flex_none().text_color(c.fg_muted).child(when))
            .child(undo);
        Some(above::over_box(line.debug_selector(|| "parked-line".into())))
    }
}
