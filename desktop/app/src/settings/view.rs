// The page of the open group of Settings, one column in the middle. The groups stand in the window's own list (`side.rs`).
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::{CONTEXT, Settings};
use crate::theme::{Theme, keys, kit};

impl Render for Settings {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = Theme::of(cx).c;
        let unread = self.unread().cloned().map(|e| {
            let retry =
                kit::button("st-retry", "Retry", &c).on_click(cx.listener(|s, _, window, cx| s.load(window, cx)));
            crate::theme::failed(cx, format!("Could not load these settings: {e}"), Some(retry), &c)
        });
        let (page, asks) = match self.group {
            "Notifications" => (self.notices_el(window, cx), None),
            "Accounts" => (self.accounts_el(&c, cx), self.accounts_asks(cx)),
            "Models" => (self.models_el(&c, cx), self.models_asks(cx)),
            "Macs" => (self.macs_el(&c, cx), self.macs_asks(cx)),
            _ => (self.general_el(cx), None),
        };
        let scroll = self.scroll.show(&self.shows(), true);
        let tone = if self.note_ok { c.fg_strong } else { c.err };
        let note = self.note.clone().map(|n| {
            let close = kit::icon_button("st-note-close", "Close", "close", &c).on_click(cx.listener(|s, _, _, cx| {
                s.note = None;
                cx.notify();
            }));
            kit::note(n, tone, vec![close], &c)
        });
        let page = kit::page(self.group, page.children(unread)).track_scroll(scroll);
        keys::over(div().id("settings-page"), CONTEXT, Some(scroll))
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::back))
            .size_full()
            .child(kit::noted(page, note))
            .children(asks)
    }
}
