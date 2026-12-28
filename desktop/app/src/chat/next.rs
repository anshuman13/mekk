// The line above the box after the last answer in the open chat: the next chat that waits, with Open. The app never opens
// it by itself.
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::above;
use crate::protocol::LiveChat;
use crate::sidebar::next_waiting;
use crate::store::Store;
use crate::theme::{Colors, kit};

pub fn next(store: &Store) -> Option<&LiveChat> {
    let here = store.answered().filter(|_| store.chats.asks.is_empty())?;
    next_waiting(&store.chats.live, here)
}

pub fn title(chat: &LiveChat) -> &str {
    if chat.title.is_empty() {
        "New session"
    } else {
        &chat.title
    }
}

pub fn line(store: &Entity<Store>, c: &Colors, cx: &App) -> Option<Div> {
    let chat = next(store.read(cx))?;
    let (id, store) = (chat.id.clone(), store.clone());
    let open = kit::button("next-open", "Open", c)
        .debug_selector(|| "next-open".into())
        .on_click(move |_, _, cx| store.update(cx, |s, cx| s.open(&id, cx)));
    let line = above::says(format!("Next: {}", title(chat)), c).child(open);
    Some(above::over_box(line))
}
