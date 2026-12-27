// The line after a switch to another Mac, with the way back to the page and chat of the first one.
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, Window};
use tilework_gpui::{Banner, Button, Tone};

use super::{line, words};
use crate::shell::Shell;
use crate::sidebar::{Listed, Page};
use crate::store::Left;

pub struct NowOn {
    // The first Mac.
    pub name: String,
    pub url: String,
    pub page: Page,
    pub chat: String,
    // The folder of the project whose page showed.
    pub project: String,
    // What it showed, as it may still be away on the way back.
    left: Left,
    listed: Listed,
}

impl Shell {
    // Where the window is, for the way back. The page of what is wrong is no place to come back to.
    // It takes the chats along, so the window has to close after it.
    pub(in crate::shell) fn leaving(&mut self, cx: &mut Context<Self>) -> NowOn {
        let last = self
            .trail
            .last_but(|p| p == Page::Away)
            .filter(|_| self.page == Page::Away);
        let page = last.map_or(self.page, |p| p.page);
        let store = self.store.read(cx);
        let (url, chat) = (store.api().base().to_owned(), store.chat_id().to_owned());
        NowOn {
            name: self.settings.read(cx).mac_name(cx),
            url,
            page,
            chat,
            project: self.sidebar.read(cx).project.clone(),
            left: self.store.update(cx, |s, _| s.leave()),
            listed: self.sidebar.update(cx, |b, _| b.leave()),
        }
    }

    // The first page on the Mac now used: an open chat, file or project is on the one before it.
    pub(in crate::shell) fn arrive(&mut self, from: NowOn, window: &mut Window, cx: &mut Context<Self>) {
        let theirs = matches!(from.page, Page::Chat | Page::Project | Page::Away) || from.page.is_workspace();
        let to = if theirs { Page::AllChats } else { from.page };
        if to == Page::Settings {
            self.show_settings("Macs", window, cx);
        } else {
            self.sidebar.update(cx, |b, cx| b.open_page(to, cx));
        }
        self.follow_page(window, cx);
        self.now_on = Some(from);
        cx.notify();
    }

    pub(in crate::shell) fn come_back(&mut self, to: NowOn, window: &mut Window, cx: &mut Context<Self>) {
        self.store.update(cx, |s, cx| s.bring_back(to.left, cx));
        self.sidebar.update(cx, |b, cx| {
            b.bring_back(to.listed, cx);
            if to.page == Page::Project {
                b.open_project(&to.project, cx);
            } else {
                b.open_page(to.page, cx);
            }
        });
        if to.page == Page::Settings {
            self.show_settings("Macs", window, cx);
        }
    }

    pub(in crate::shell) fn back_to_first(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(url) = self.now_on.as_ref().map(|n| n.url.clone()) else {
            return;
        };
        self.returns = true;
        self.settings.update(cx, |p, cx| p.use_mac(&url, window, cx));
    }

    pub(super) fn now_on_el(&self, cx: &mut Context<Self>) -> Option<Div> {
        let first = self.now_on.as_ref()?;
        let back = cx.listener(|s, _, window, cx| s.back_to_first(window, cx));
        let close = cx.listener(|s, _, _, cx| {
            s.now_on = None;
            cx.notify();
        });
        let mac = self.settings.read(cx).mac_name(cx);
        let banner = Banner::new("now-on", Tone::Neutral, words::now_on_line(&mac))
            .button(Button::new("now-on-back", format!("Back to {}", first.name)).on_click(back))
            .on_close(close);
        Some(line("now-on").child(banner))
    }
}
