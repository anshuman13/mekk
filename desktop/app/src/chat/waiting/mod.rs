// The messages the agent has not read yet: the next one as a line above the box, and all of them on a page of their own
// (`page.rs`). The phone runs the same cases (`shared/fixtures/queue-strip.json`).
pub mod page;

use std::sync::LazyLock;

use gpui_kit::prelude::*;
use gpui_kit::*;
use regex::Regex;
use serde_json::{Value, json};
use tilework_gpui::{Button, IconButton};

use super::account;
use crate::protocol::{ChatEvent, ClientMessage, Sending, SessionInfo};
use crate::shell::frames;
use crate::store::{Changed, Chats, Store};
use crate::theme::menu::{self, Entry};
use crate::theme::{Colors, Theme, kit, tokens};
use crate::time::{meeting_when, now_ms};

static MARK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[(?:Image|File): ([^\]]+)\]").expect("pattern"));

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub id: String,
    // As it was sent.
    pub sent: String,
    // One line without the marks of its files, or the first file's name when it is only files.
    pub text: String,
    pub files: bool,
    pub removable: bool,
    pub sending: Sending,
}

impl Message {
    // It can still be taken from the agent.
    pub fn can_change(&self) -> bool {
        self.removable && self.sending == Sending::Taken
    }

    // Its buttons, by what they send. One on its way has none yet. While the chat compacts there is no turn to stop, so
    // Send now would do nothing.
    pub fn actions(&self, compacting: bool) -> &'static [&'static str] {
        match (self.sending, self.removable, compacting) {
            (Sending::Taken, true, false) => &["remove", "send_now"],
            (Sending::Taken, true, true) => &["remove"],
            (Sending::Taken, false, false) => &["send_now"],
            _ => &[],
        }
    }
}

pub fn waiting(events: &[ChatEvent]) -> Vec<Message> {
    let queued = events.iter().filter_map(|e| match e {
        ChatEvent::User {
            id,
            text,
            queued: true,
            removable,
            sending,
            ..
        } => Some((id, text, *removable, *sending)),
        _ => None,
    });
    queued
        .map(|(id, text, removable, sending)| {
            let file = MARK.captures(text).map(|m| m[1].to_owned());
            let bare = MARK.replace_all(text, " ");
            let mut line = bare.split_whitespace().collect::<Vec<_>>().join(" ");
            if let Some(path) = file.as_ref().filter(|_| line.is_empty()) {
                path.rsplit('/').next().unwrap_or(path).clone_into(&mut line);
            }
            Message {
                id: id.clone(),
                sent: text.clone(),
                text: line,
                files: file.is_some(),
                removable,
                sending,
            }
        })
        .collect()
}

// The message a key acts on: Up takes back the newest that can be, ⌘Enter sends the first.
pub fn acted(events: &[ChatEvent], name: &str, compacting: bool) -> Option<String> {
    let mut all = waiting(events)
        .into_iter()
        .filter(|m| m.actions(compacting).contains(&name));
    let found = if name == "remove" { all.next_back() } else { all.next() };
    found.map(|m| m.id)
}

// What holds the messages back: Send now, or a usage limit until the time in words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Held {
    No,
    Yes,
    Until(String),
    SignIn,
}

impl Held {
    fn of(session: &SessionInfo) -> Self {
        let waits = session.on_account().and_then(|on| on.waits);
        if waits.is_some_and(|w| w.why == "signed_out") {
            return Self::SignIn;
        }
        match session.rest.get("queueHeld").filter(|h| !h.is_null()) {
            None => Self::No,
            Some(h) => match h.get("until").and_then(Value::as_i64) {
                Some(at) => Self::Until(meeting_when(at, now_ms())),
                None => Self::Yes,
            },
        }
    }
}

// What they wait for, with their number when there are several.
pub fn line(count: usize, held: &Held, compacting: bool) -> String {
    let what = match count {
        0 => return String::new(),
        1 => "Waiting".to_owned(),
        n => format!("{n} waiting"),
    };
    match held {
        Held::Until(time) => format!("{what} until {time}"),
        Held::SignIn => format!("{what} for sign in"),
        Held::Yes => format!("{what} for Send now"),
        Held::No if compacting => format!("{what} for compacting to finish"),
        // One that goes by itself needs no words.
        Held::No if count == 1 => String::new(),
        Held::No => what,
    }
}

// The line above the box.
pub fn next(messages: &[Message]) -> Option<String> {
    messages.first().map(|m| format!("Next: {}", m.text))
}

// The text of a message that was taken back, for the box.
pub struct TakenBack(pub String);

// The line was clicked: all of them are to show.
pub struct ShowAll;

// A key in the box for the message `id`: `name` as in `Message::actions`.
pub struct Ask {
    pub name: &'static str,
    pub id: String,
}

pub struct Waiting {
    store: Entity<Store>,
    chat: String,
    messages: Vec<Message>,
    line: String,
    // When the only one goes, while it waits for the account.
    goes: Option<String>,
    compacting: bool,
    // The message Up took back, until the server says whether the agent had read it.
    taking: Option<(String, String)>,
    _sub: Subscription,
}

impl EventEmitter<TakenBack> for Waiting {}
impl EventEmitter<ShowAll> for Waiting {}

impl Waiting {
    pub fn new(store: Entity<Store>, cx: &mut Context<Self>) -> Self {
        let sub = cx.subscribe(&store, |w: &mut Self, _, changed: &Changed, cx| {
            if changed.chat() || changed.link || !changed.events.is_empty() {
                w.follow(cx);
            }
        });
        Self {
            store,
            chat: String::new(),
            messages: Vec::new(),
            line: String::new(),
            goes: None,
            compacting: false,
            taking: None,
            _sub: sub,
        }
    }

    pub fn shows(&self) -> bool {
        !self.messages.is_empty()
    }

    fn follow(&mut self, cx: &mut Context<Self>) {
        let store = self.store.read(cx);
        let chats = &store.chats;
        if !chats.settled {
            return;
        }
        if self.chat != chats.session.id {
            self.chat.clone_from(&chats.session.id);
            self.taking = None;
        }
        let back = self.taken(chats, store.failure().is_some());
        let session = &chats.session;
        let messages = waiting(&chats.events);
        let compacting = session.compacting == Some(true);
        let held = Held::of(session);
        let line = line(messages.len(), &held, compacting);
        let goes = session.on_account().and_then(|on| account::goes(&on, now_ms()));
        if let Some(text) = back {
            cx.emit(TakenBack(text));
        }
        let goes = match messages.as_slice() {
            [one] if one.can_change() => goes,
            _ => None,
        };
        if messages != self.messages || line != self.line || goes != self.goes || compacting != self.compacting {
            (self.messages, self.line, self.goes, self.compacting) = (messages, line, goes, compacting);
            cx.notify();
        }
    }

    // Lets go of the message being taken back once its fate is known, with its text when it is gone.
    fn taken(&mut self, chats: &Chats, failed: bool) -> Option<String> {
        let (id, _) = self.taking.as_ref()?;
        match chats.get(id) {
            Some(ChatEvent::User { queued: true, .. }) if !failed => None,
            Some(_) => {
                self.taking = None;
                None
            }
            None => self.taking.take().map(|(_, text)| text),
        }
    }

    pub fn act(&mut self, name: &str, id: &str, cx: &mut Context<Self>) {
        match name {
            "remove" => self.remove(id, cx),
            _ => self.send_now(id, cx),
        }
    }

    fn remove(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(ChatEvent::User { text, .. }) = self.store.read(cx).chats.get(id) {
            self.taking = Some((id.to_owned(), text.clone()));
        }
        let msg = ClientMessage::Unqueue { id: id.to_owned() };
        self.store.update(cx, |s, cx| s.send(msg, cx));
    }

    // Change it brings the words back to the box, Remove drops them.
    fn menu(&self, message: &Message, cx: &Context<Self>) -> Vec<Entry> {
        if !message.actions(self.compacting).contains(&"remove") {
            return Vec::new();
        }
        let (this, id) = (cx.entity(), message.id.clone());
        let change = Entry::new("Change it", "", move |_, cx| this.update(cx, |w, cx| w.remove(&id, cx)));
        let (this, id) = (cx.entity(), message.id.clone());
        let drop = Entry::new("Remove", "", move |_, cx| {
            this.update(cx, |w, cx| {
                w.store
                    .update(cx, |s, cx| s.send(ClientMessage::Unqueue { id: id.clone() }, cx))
            });
        });
        vec![change, drop]
    }

    fn send_now(&mut self, id: &str, cx: &mut Context<Self>) {
        let msg = ClientMessage::SendNow { id: id.to_owned() };
        self.store.update(cx, |s, cx| s.send(msg, cx));
    }

    // One that waits for the account: when it goes, and the way to have it back in the box.
    fn for_account(&self, message: &Message, goes: &str, c: &Colors, cx: &Context<Self>) -> Div {
        let id = message.id.clone();
        let back = Button::new("waiting-take-back", "Take it back")
            .quiet()
            .on_click(cx.listener(move |w, _, _, cx| {
                cx.stop_propagation();
                w.remove(&id, cx);
            }));
        let hover = c.list_hover;
        let card = div()
            .id("waiting-next")
            .debug_selector(|| "waiting-next".into())
            .flex()
            .items_center()
            .gap(tokens::SPACE_12)
            .px(kit::ROW_PAD)
            .py(tokens::SPACE_8)
            .rounded(tokens::R_CARD)
            .border_1()
            .border_color(c.border_card)
            .cursor_pointer()
            .hover(move |d| d.bg(hover))
            .child(kit::lines(message.text.clone(), Some(goes.to_owned()), c))
            .child(back)
            .on_click(cx.listener(|_, _, _, cx| cx.emit(ShowAll)));
        div().px(tokens::SPACE_16).pb(tokens::SPACE_8).child(card)
    }

    pub fn bridge_state(&self) -> Value {
        json!({
            "next": next(&self.messages),
            "line": self.line,
            "goes": self.goes,
            "messages": self.messages.iter().map(|m| &m.text).collect::<Vec<_>>(),
        })
    }
}

impl Render for Waiting {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        frames::drew("waiting", cx);
        let c = Theme::of(cx).c;
        let Some((first, next)) = self.messages.first().zip(next(&self.messages)) else {
            return div();
        };
        if let Some(goes) = &self.goes {
            return self.for_account(first, goes, &c, cx);
        }
        let says = match first.sending {
            Sending::Late => "Sending…".to_owned(),
            _ => self.line.clone(),
        };
        let (id, compacting) = (first.id.clone(), self.compacting);
        let send = first.actions(compacting).contains(&"send_now").then(|| {
            let id = id.clone();
            IconButton::new("waiting-send-now", "Send now", "send")
                .tip("Send now")
                .on_click(cx.listener(move |w, _, _, cx| {
                    cx.stop_propagation();
                    w.send_now(&id, cx);
                }))
        });
        let line = super::above::says(next, &c)
            .id("waiting-next")
            .debug_selector(|| "waiting-next".into())
            .cursor_pointer()
            .children((!says.is_empty()).then(|| div().flex_none().text_color(c.fg_muted).child(says)))
            .children(send)
            .children(
                Some(self.menu(first, cx))
                    .filter(|m| !m.is_empty())
                    .map(|m| menu::more("waiting-more", m)),
            )
            .on_click(cx.listener(|_, _, _, cx| cx.emit(ShowAll)));
        super::above::over_box(line)
    }
}
