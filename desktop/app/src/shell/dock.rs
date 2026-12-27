// The foot of the window and the chat that floats over a page: the open session, or Mordin's own box on his pages.
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::{HideChat, Shell, ShowFullChat};
use crate::chat;
use crate::shell::FindInChat;
use crate::sidebar::{Page, parts};
use crate::theme::kit::Tip as _;
use crate::theme::menu::{self, Entry};
use crate::theme::{Colors, kit, tokens};

pub const FOOT_H: Pixels = px(36.);
const W: Pixels = px(457.);
const MOST_H: Pixels = px(686.);
const HEAD_H: Pixels = px(46.);
// How many of the last sessions the history has.
const HISTORY: usize = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dock {
    Chat,
    // The box that starts a question to Mordin.
    Ask,
}

impl Shell {
    // What floats over the page, None when the chat has the page or is closed.
    pub(super) fn docked(&self) -> Option<Dock> {
        self.dock.filter(|_| self.page != Page::Chat && self.page != Page::Away)
    }

    // What the chat's button opens here: on a page of Mordin his last answer or a new question, else the session.
    fn fitting(&self, cx: &App) -> Dock {
        let store = self.store.read(cx);
        let asked = store.box_session().cwd.as_deref().is_some_and(crate::sidebar::is_ask);
        if !self.page.is_hub() || asked && store.fresh().is_none() {
            Dock::Chat
        } else {
            Dock::Ask
        }
    }

    // Another page may belong to the other of the two.
    pub(super) fn fit_dock(&mut self, cx: &App) {
        if self.dock.is_some() {
            self.dock = Some(self.fitting(cx));
        }
    }

    pub(super) fn open_dock(&mut self, dock: Option<Dock>, window: &mut Window, cx: &mut Context<Self>) {
        let dock = dock.unwrap_or_else(|| self.fitting(cx));
        self.dock = Some(dock);
        match dock {
            Dock::Ask => self.ask.update(cx, |a, cx| a.focus(window, cx)),
            Dock::Chat => {
                self.transcript.update(cx, |t, cx| t.uncover(cx));
                let composer = self.transcript.read(cx).composer.clone();
                composer.update(cx, |c, cx| c.focus(window, cx));
            }
        }
        cx.notify();
    }

    pub(super) fn hide_chat(&mut self, _: &HideChat, window: &mut Window, cx: &mut Context<Self>) {
        self.dock = None;
        self.focus.focus(window, cx);
        cx.notify();
    }

    pub(super) fn show_full_chat(&mut self, _: &ShowFullChat, _: &mut Window, cx: &mut Context<Self>) {
        self.sidebar.update(cx, |s, cx| s.open_page(Page::Chat, cx));
    }

    fn ask_el(&self, c: &Colors) -> Div {
        div()
            .flex()
            .flex_col()
            .size_full()
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .h(HEAD_H)
                    .pl(tokens::SPACE_16)
                    .pr(tokens::SPACE_8)
                    .border_b_1()
                    .border_color(c.border)
                    .child(
                        div()
                            .flex_1()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(c.fg_strong)
                            .child("Ask Mordin"),
                    )
                    .child(close(c)),
            )
            .child(div().flex_1())
            .child(self.ask.clone())
    }

    pub(super) fn dock_el(&mut self, window: &Window, c: &Colors, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let dock = self.docked()?;
        let view = window.viewport_size();
        let width = W.min(view.width - tokens::SPACE_24);
        if dock == Dock::Chat {
            self.transcript.update(cx, |t, _| (t.room, t.floats) = (width, true));
        }
        let body = match dock {
            Dock::Ask => self.ask_el(c),
            // With the keys in the chat, its shortcuts come before those of the page.
            Dock::Chat => div()
                .size_full()
                .on_action(cx.listener(|s, _: &FindInChat, window, cx| {
                    s.close_overlay(window, cx);
                    s.open_chat_find(window, cx);
                }))
                .on_action(cx.listener(|s, _: &chat::PageUp, window, cx| {
                    s.transcript.update(cx, |t, cx| t.page(true, window, cx))
                }))
                .on_action(cx.listener(|s, _: &chat::PageDown, window, cx| {
                    s.transcript.update(cx, |t, cx| t.page(false, window, cx))
                }))
                .on_action(cx.listener(|s, _: &chat::ToLatest, _, cx| s.transcript.update(cx, |t, cx| t.to_latest(cx))))
                .on_action(cx.listener(|s, _: &chat::Allow, _, cx| s.transcript.update(cx, |t, cx| t.allow(false, cx))))
                .on_action(
                    cx.listener(|s, _: &chat::AlwaysAllow, _, cx| s.transcript.update(cx, |t, cx| t.allow(true, cx))),
                )
                .on_action(cx.listener(|s, _: &chat::Deny, _, cx| s.transcript.update(cx, |t, cx| t.refuse(cx))))
                .child(self.transcript.clone()),
        };
        Some(
            div()
                .id("dock")
                .absolute()
                .right(tokens::SPACE_12)
                .bottom(FOOT_H)
                .w(width)
                .h(MOST_H.min(view.height - px(90.)))
                .flex()
                .flex_col()
                .overflow_hidden()
                .rounded(tokens::R_CARD)
                .border_1()
                .border_color(c.border_strong)
                .bg(c.surf_card)
                .shadow_lg()
                .occlude()
                .child(body),
        )
    }

    // The sessions asked or worked on last, the newest first, by day.
    fn history(&self, cx: &mut Context<Self>) -> Vec<Entry> {
        let hub = self.page.is_hub();
        let past = self.sidebar.read(cx).past(hub, HISTORY);
        let mut day = String::new();
        let shell = cx.entity();
        let mut entries: Vec<Entry> = past
            .into_iter()
            .map(|(id, title, on)| {
                let shell = shell.clone();
                let entry = Entry::new(title, "", move |window, cx| {
                    shell.update(cx, |s, cx| {
                        if hub {
                            s.store.update(cx, |s, cx| s.open_saved(&id, cx));
                            s.open_dock(Some(Dock::Chat), window, cx);
                        } else {
                            s.sidebar.update(cx, |b, cx| b.open_saved(&id, cx));
                        }
                    });
                });
                if day == on {
                    return entry;
                }
                day.clone_from(&on);
                entry.group(on)
            })
            .collect();
        if !hub {
            let all = Entry::new("All sessions", "", move |_, cx| {
                shell.update(cx, |s, cx| {
                    s.sidebar.update(cx, |b, cx| b.open_page(Page::AllChats, cx))
                });
            });
            entries.push(all.apart());
        }
        entries
    }

    pub(super) fn foot_el(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let hub = self.page.is_hub();
        let on = self.docked().is_some();
        let hover = c.list_hover;
        let chat = (self.page != Page::Chat).then(|| {
            div()
                .id("foot-chat")
                .debug_selector(|| "foot-chat".into())
                .flex()
                .items_center()
                .gap(tokens::SPACE_6)
                .h(tokens::H_CONTROL)
                .px(tokens::SPACE_8)
                .rounded_full()
                .font_weight(FontWeight::MEDIUM)
                .text_color(c.fg_muted)
                .cursor_pointer()
                .when(on, |d| d.bg(c.list_selected).text_color(c.fg_strong))
                .hover(move |d| d.bg(hover))
                .child(kit::icon("comment", tokens::ICON, c.fg_muted))
                .child(if hub { "Ask Mordin" } else { "Chat" })
                .on_click(cx.listener(|s, _, window, cx| {
                    if s.docked().is_some() {
                        s.hide_chat(&HideChat, window, cx);
                    } else {
                        s.open_dock(None, window, cx);
                    }
                }))
        });
        let name = if hub { "Asked before" } else { "Session history" };
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_end()
            .gap(tokens::SPACE_2)
            .h(FOOT_H)
            .pr(tokens::SPACE_8)
            .text_size(tokens::TEXT_SMALL)
            .children(chat)
            .child(menu::icon("foot-history", "history", name, self.history(cx)))
    }
}

pub fn close(c: &Colors) -> Stateful<Div> {
    parts::act("dock-close", "close", c)
        .size(tokens::H_CONTROL)
        .debug_selector(|| "dock-close".into())
        .tip("Close")
        .on_click(|_, window, cx| window.dispatch_action(Box::new(HideChat), cx))
}

// What the chat has at the end of its header while it floats.
pub fn buttons(c: &Colors) -> [AnyElement; 2] {
    let full = parts::act("dock-full", "screen-full", c)
        .size(tokens::H_CONTROL)
        .debug_selector(|| "dock-full".into())
        .tip("Open as a page")
        .on_click(|_, window, cx| window.dispatch_action(Box::new(ShowFullChat), cx));
    [full.into_any_element(), close(c).into_any_element()]
}
