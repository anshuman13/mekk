// The changes of a turn, one at a time, in the place of the conversation, which stands at the right. All changes lists
// them. The place is the first change you have not decided, so it is the same later and in the other app.
pub mod rules;
mod view;

pub use view::look_line;

use std::time::Duration;

use gpui_kit::*;
use serde_json::{Value, json};

use rules::{Change, changes, next};

use super::composer::ask::{KEPT, STEP};
use crate::diff::Snippet;
use crate::protocol::{ChatEvent, ClientMessage, ReviewFile};
use crate::store::{Changed, Store};
use crate::theme::Rest;
use crate::workspace::editor::{code_lang, grammar};

// How long "is undone" shows.
const UNDO_FOR: Duration = Duration::from_secs(8);

// What was undone last, for Undo.
struct Note {
    text: String,
    at: usize,
    _leaves: Task<()>,
}

pub struct Changes {
    store: Entity<Store>,
    chat: String,
    review: Option<String>,
    // The change on the page. None shows all of them.
    at: Option<usize>,
    // Its lines, drawn from once.
    code: Option<(usize, Snippet)>,
    // The last line of the change was on screen. Keep waits for it.
    seen: bool,
    // The change goes on below the screen, so Go to the end stands in the place of Keep.
    below: bool,
    // Keep just took that place.
    rest: Rest,
    // An answer is on its way to the server.
    going: Option<Task<()>>,
    failed: Option<String>,
    note: Option<Note>,
    // Undo all asks.
    asks: bool,
    keys: FocusHandle,
    scroll: ScrollHandle,
    _sub: Subscription,
}

fn files_of<'a>(store: &'a Store, review: &str) -> Option<&'a [ReviewFile]> {
    let shown = store.chats.shown().iter().find(|e| e.id() == Some(review));
    match store.chats.get(review).or(shown)? {
        ChatEvent::Review { files, .. } => Some(files),
        _ => None,
    }
}

fn code_of(c: &Change) -> Option<Snippet> {
    let lang = grammar(code_lang(&c.file.path));
    let Some(h) = c.hunk else {
        return c.file.lines.as_ref().map(|l| Snippet::new("", &l.join("\n"), lang));
    };
    let side = |lines: &[String]| [&h.before[..], lines, &h.after[..]].concat().join("\n");
    Some(Snippet::new(&side(&h.del), &side(&h.add), lang))
}

impl Changes {
    pub fn new(store: Entity<Store>, cx: &mut Context<Self>) -> Self {
        let sub = cx.subscribe(&store, |w: &mut Self, _, changed: &Changed, cx| {
            if changed.chat() || changed.link || !changed.events.is_empty() {
                w.follow(cx);
            }
        });
        Self {
            store,
            chat: String::new(),
            review: None,
            at: None,
            code: None,
            seen: false,
            below: false,
            rest: Rest::default(),
            going: None,
            failed: None,
            note: None,
            asks: false,
            keys: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            _sub: sub,
        }
    }

    pub fn is_open(&self) -> bool {
        self.review.is_some()
    }

    // Opens the change you stopped at, or all of them once each is decided.
    pub fn show(&mut self, review: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.close(cx);
        self.chat = self.store.read(cx).chat_id().to_owned();
        let Some(files) = files_of(self.store.read(cx), review) else {
            return;
        };
        let at = next(&changes(files), None);
        self.review = Some(review.to_owned());
        self.go(at, cx);
        self.keys.focus(window, cx);
    }

    pub fn close(&mut self, cx: &mut Context<Self>) {
        (self.review, self.at, self.code) = (None, None, None);
        (self.going, self.failed, self.note, self.asks) = (None, None, None, false);
        cx.notify();
    }

    fn follow(&mut self, cx: &mut Context<Self>) {
        let Some(review) = &self.review else { return };
        let store = self.store.read(cx);
        if !store.chats.settled {
            return;
        }
        if store.chat_id() != self.chat || files_of(store, review).is_none() {
            return self.close(cx);
        }
        cx.notify();
    }

    fn files<'a>(&self, cx: &'a App) -> &'a [ReviewFile] {
        let review = self.review.as_deref().unwrap_or_default();
        files_of(self.store.read(cx), review).unwrap_or_default()
    }

    fn can(&self, cx: &App) -> bool {
        self.store.read(cx).chats.session.read_only != Some(true)
    }

    // To a change, or to all of them.
    fn go(&mut self, at: Option<usize>, cx: &mut Context<Self>) {
        let code = at.and_then(|i| changes(self.files(cx)).get(i).and_then(code_of).map(|s| (i, s)));
        (self.seen, self.below, self.rest) = (code.is_none(), false, Rest::default());
        (self.at, self.code, self.failed) = (at, code, None);
        self.scroll.set_offset(point(px(0.), px(0.)));
        cx.notify();
    }

    fn waits(&self) -> bool {
        self.at.is_some() && !self.seen
    }

    // After each layout: whether the end is on screen.
    fn look(&mut self, cx: &mut Context<Self>) {
        if !self.waits() || self.scroll.bounds().size.height <= px(0.) {
            return;
        }
        let ended = self.scroll.max_offset().y + self.scroll.offset().y <= px(1.);
        if ended {
            self.seen = true;
            if self.below {
                self.rest.start(cx);
            }
        } else if self.below {
            return;
        }
        self.below = !ended;
        cx.notify();
    }

    fn scroll_by(&self, by: Pixels, cx: &mut Context<Self>) {
        let mut at = self.scroll.offset();
        at.y = (at.y - by).max(-self.scroll.max_offset().y).min(px(0.));
        self.scroll.set_offset(at);
        cx.notify();
    }

    fn to_end(&self, cx: &mut Context<Self>) {
        self.scroll_by(self.scroll.max_offset().y, cx);
    }

    // The keys of the page. A button with the focus gets Enter and Space itself.
    fn key(&mut self, e: &KeyDownEvent, window: &Window, cx: &mut Context<Self>) -> bool {
        let (key, m) = (e.keystroke.key.as_str(), e.keystroke.modifiers);
        let back = m == Modifiers::shift() && key == "space";
        if self.asks || (m.modified() && !back) {
            return false;
        }
        if key == "escape" {
            self.close(cx);
            return true;
        }
        if self.at.is_none() || (matches!(key, "enter" | "space") && !self.keys.is_focused(window)) {
            return false;
        }
        let end = self.scroll.max_offset().y;
        let by = match key {
            "enter" if e.is_held => return false,
            "enter" if self.waits() => end,
            "enter" => {
                self.decide("keep", cx);
                return true;
            }
            "space" if back => -self.turn(),
            "space" => self.turn(),
            "up" => -STEP,
            "down" => STEP,
            "home" => -end,
            _ => return false,
        };
        self.scroll_by(by, cx);
        true
    }

    // How far a page of the change goes.
    fn turn(&self) -> Pixels {
        (self.scroll.bounds().size.height - KEPT).max(STEP)
    }

    // Page Up, Page Down and End are actions of the chat, which has them where no change is open.
    fn page(&self, by: Pixels, cx: &mut Context<Self>) {
        if self.at.is_none() || self.asks {
            return cx.propagate();
        }
        self.scroll_by(by, cx);
    }

    // From all of them to the one you are at, or the first once each is decided.
    fn resume(&mut self, cx: &mut Context<Self>) {
        let at = next(&changes(self.files(cx)), None);
        self.go(at.or(Some(0)), cx);
    }

    // Sends an answer and goes on once the server has done it. What it could not do is said, and you stay.
    fn send(
        &mut self,
        action: &'static str,
        on: Option<(String, usize)>,
        done: impl FnOnce(&mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        let Some(id) = self.review.clone().filter(|_| self.going.is_none() && self.can(cx)) else {
            return;
        };
        let (file, hunk) = on.unzip();
        let msg = ClientMessage::Review { id, action, file, hunk };
        let reply = self.store.update(cx, |s, cx| s.tell_chat(self.chat.clone(), msg, cx));
        self.failed = None;
        self.going = Some(cx.spawn(async move |this, cx| {
            let got = reply.await;
            let _ = this.update(cx, |w, cx| {
                w.going = None;
                match got {
                    Ok(()) => done(w, cx),
                    Err(why) => w.failed = Some(why),
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn place(&self, at: usize, cx: &App) -> Option<(String, usize)> {
        let all = changes(self.files(cx));
        all.get(at).map(|c| (c.file.path.clone(), c.k))
    }

    // Keep or Undo it. Both lead to the next one, and the last one back to the chat.
    fn decide(&mut self, action: &'static str, cx: &mut Context<Self>) {
        if action == "keep" && (self.waits() || self.rest.now(cx)) {
            return;
        }
        let Some(at) = self.at else { return };
        let Some(on) = self.place(at, cx) else { return };
        let name = changes(self.files(cx))[at].name();
        self.send(
            action,
            Some(on),
            move |w, cx| match next(&changes(w.files(cx)), Some(at)) {
                Some(to) => {
                    w.go(Some(to), cx);
                    w.note = None;
                    if action == "undo" {
                        w.say(format!("{name} is undone"), at, cx);
                    }
                }
                None => w.close(cx),
            },
            cx,
        );
    }

    fn say(&mut self, text: String, at: usize, cx: &mut Context<Self>) {
        let leaves = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(UNDO_FOR).await;
            let _ = this.update(cx, |w, cx| {
                w.note = None;
                cx.notify();
            });
        });
        self.note = Some(Note {
            text,
            at,
            _leaves: leaves,
        });
    }

    // The change that was just undone waits for you again.
    fn take_back(&mut self, cx: &mut Context<Self>) {
        let Some(at) = self.note.as_ref().map(|n| n.at) else {
            return;
        };
        let on = self.place(at, cx);
        self.send(
            "back",
            on,
            move |w, cx| {
                w.note = None;
                w.go(Some(at), cx);
            },
            cx,
        );
    }

    // Keep all or Undo all. What can only be kept still waits after Undo all.
    fn decide_all(&mut self, action: &'static str, cx: &mut Context<Self>) {
        self.asks = false;
        self.send(action, None, |w, cx| w.close(cx), cx);
    }

    pub fn bridge_state(&self, cx: &App) -> Value {
        let all = changes(self.files(cx));
        json!({
            "open": self.is_open(),
            "at": self.at,
            "waits": self.waits(),
            "changes": all.iter().map(|c| json!([c.name(), c.file.path, c.state()])).collect::<Vec<_>>(),
            "failed": self.failed,
            "note": self.note.as_ref().map(|n| &n.text),
            "asks": self.asks,
        })
    }
}
