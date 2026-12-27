// Tells the server that the open chat is on screen, so its mark clears on every device. Only the server compares times.
use gpui_kit::{AppContext, Context, EventEmitter, Task};

use super::Store;
use crate::protocol::ClientMessage;
use crate::shell::wake;

// A row's marks changed on the server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Marked {
    pub row: String,
    pub unseen: bool,
    pub failed: bool,
}

impl EventEmitter<Marked> for Store {}

// The pinned and the muted sessions, after a change on some device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kept {
    pub pins: Vec<String>,
    pub mutes: Vec<String>,
}

impl EventEmitter<Kept> for Store {}

impl Store {
    // A chat opened, or its turn ended.
    pub fn look(&mut self, cx: &mut Context<Self>) {
        let session = self.chats.session.session_id.clone().filter(|id| !id.is_empty());
        let Some(id) = session.filter(|_| self.fresh.is_none() && self.chats.settled && wake::watching(cx)) else {
            return;
        };
        self.looked = Some(id.clone());
        let api = self.api.clone();
        cx.background_spawn(async move {
            if let Err(e) = api.mark_seen(&id) {
                log::warn!("seen: {e}");
            }
        })
        .detach();
    }

    pub(super) fn watched(&mut self, on: bool, cx: &mut Context<Self>) {
        self.say_front(cx);
        if on {
            self.look_again(cx);
        }
    }

    // Tells the server whether the user looks at the open chat, so one they left can notify. One word at a time, so the
    // last one counts.
    pub(super) fn say_front(&mut self, cx: &mut Context<Self>) {
        let on = self.fresh.is_none() && wake::watching(cx);
        self.stream.set_front(on);
        // A new link hears it once more, as it may have changed while the stream opened.
        if !self.linked {
            self.front = None;
            return;
        }
        if self.front.replace(on) == Some(on) {
            return;
        }
        let before = std::mem::replace(&mut self.fronts, Task::ready(()));
        let (api, cid, chat) = (self.api.clone(), self.stream.cid.clone(), self.chat_id().to_owned());
        self.fronts = cx.background_spawn(async move {
            before.await;
            if let Err(e) = api.cmd(&cid, &chat, &ClientMessage::Front { on }) {
                log::warn!("front: {e}");
            }
        });
    }

    // The chat came back on screen: the server hears it once per chat, and again when there is a mark to clear.
    fn look_again(&mut self, cx: &mut Context<Self>) {
        let open = self.chats.live.iter().find(|c| c.id == self.chat_id());
        if self.looked != self.chats.session.session_id || open.is_some_and(|c| c.unseen) {
            self.look(cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::{Api, StreamEvent};
    use gpui_kit::TestAppContext;

    #[gpui_kit::test]
    fn the_server_hears_when_you_leave_the_chat(cx: &mut TestAppContext) {
        cx.executor().allow_parking();
        let store = cx.update(|cx| {
            gpui_kit::init(cx);
            wake::stand(true, true, cx);
            wake::showing_chat(true, cx);
            // A port nothing listens on.
            Store::connect(Api::new("http://127.0.0.1:9"), "c1", cx)
        });
        store.update(cx, |s, cx| {
            s.unplug();
            s.take(StreamEvent::Link(true), cx);
        });
        let front = |cx: &mut TestAppContext| {
            cx.run_until_parked();
            store.read_with(cx, |s, _| s.front)
        };
        assert_eq!(front(cx), Some(true));
        // Another app is in front.
        cx.update(|cx| wake::stand(true, false, cx));
        assert_eq!(front(cx), Some(false));
        cx.update(|cx| wake::stand(true, true, cx));
        assert_eq!(front(cx), Some(true));
        cx.update(|cx| wake::stand(false, false, cx));
        assert_eq!(front(cx), Some(false));
        cx.update(|cx| wake::stand(true, true, cx));
        // A page without the chat beside it.
        cx.update(|cx| wake::showing_chat(false, cx));
        assert_eq!(front(cx), Some(false));
        cx.update(|cx| wake::showing_chat(true, cx));
        store.update(cx, |s, cx| s.new_in("/repo", cx));
        assert_eq!(front(cx), Some(false));
    }
}
