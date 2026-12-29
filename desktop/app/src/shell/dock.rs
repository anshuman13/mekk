// The foot of the window and the open session that floats over a page. Mordin's pages have his box in place of the foot.
use gpui_kit::prelude::*;
use gpui_kit::*;

use hubstore::sync::text;
use tilework_gpui::split;

use super::{FloatChat, HideChat, Shell, ShowFullChat};
use crate::chat;
use crate::hub::ask::About;
use crate::hub::rows::key;
use crate::settings::prefs::{self, Prefs};
use crate::shell::FindInChat;
use crate::sidebar::{Page, parts};
use crate::theme::kit::Tip as _;
use crate::theme::menu::{self, Entry};
use crate::theme::{Colors, kit, tokens};

pub const FOOT_H: Pixels = px(36.);
const W: Pixels = px(457.);
const MOST_H: Pixels = px(686.);
// The least the session and the files get in the review.
const CHAT_LEAST: Pixels = px(320.);
const REVIEW_LEAST: Pixels = px(360.);
// How many of the last sessions the history has.
const HISTORY: usize = 10;

impl Shell {
    // The chat floats over the page, unless it has the page itself.
    pub(super) fn docked(&self) -> bool {
        self.dock && !matches!(self.page, Page::Chat | Page::Review) && self.page != Page::Away
    }

    // On a page of Mordin his box takes the keys, else the session opens over the page.
    pub(super) fn open_chat(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.page.is_hub() {
            self.talk.update(cx, |t, cx| t.focus_field(window, cx));
        } else {
            self.open_dock(window, cx);
        }
    }

    // What is open on the page, for a question about it.
    pub(super) fn about(&self, cx: &App) -> Option<About> {
        let spot = match self.page {
            Page::Needs => self.home.read(cx).place(),
            Page::Tasks => self.tasks.read(cx).place(cx),
            Page::Meetings => self.meetings.read(cx).place(),
            Page::Wiki => self.wiki.read(cx).place(),
            _ => return None,
        };
        let (kind, table, k) = match (self.page, spot.parts().as_slice()) {
            (Page::Needs, [k]) => match k.split_once(':')? {
                ("task", k) => ("task", "items", k.to_owned()),
                ("after", k) => ("meeting", "meetings", k.to_owned()),
                _ => return None,
            },
            (Page::Tasks, [_, k]) => ("task", "items", (*k).to_owned()),
            (Page::Meetings, ["meeting" | "part", k, ..]) => ("meeting", "meetings", (*k).to_owned()),
            (Page::Wiki, ["page", k]) => ("page", "pages", (*k).to_owned()),
            _ => return None,
        };
        let mut rows = self.hub.read(cx).rows(table).iter();
        let row = rows.find(|r| key(r) == k || text(r, "id") == k)?;
        Some(About {
            what: format!("{kind}:{}", text(row, "id")),
            profile: text(row, "profile").to_owned(),
        })
    }

    pub(super) fn open_dock(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.dock = true;
        self.transcript.update(cx, |t, cx| t.uncover(cx));
        let composer = self.transcript.read(cx).composer.clone();
        composer.update(cx, |c, cx| c.focus(window, cx));
        cx.notify();
    }

    pub(super) fn hide_chat(&mut self, _: &HideChat, window: &mut Window, cx: &mut Context<Self>) {
        self.dock = false;
        self.focus.focus(window, cx);
        cx.notify();
    }

    // The open session goes over the files of its project.
    pub(super) fn float_chat(&mut self, _: &FloatChat, window: &mut Window, cx: &mut Context<Self>) {
        self.sidebar.update(cx, |s, cx| s.open_page(Page::Files, cx));
        self.open_dock(window, cx);
    }

    pub(super) fn show_full_chat(&mut self, _: &ShowFullChat, _: &mut Window, cx: &mut Context<Self>) {
        self.sidebar.update(cx, |s, cx| s.open_page(Page::Chat, cx));
    }

    pub(super) fn dock_el(&mut self, window: &Window, c: &Colors, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        if !self.docked() {
            return None;
        }
        let view = window.viewport_size();
        let width = W.min(view.width - tokens::SPACE_24);
        self.transcript
            .update(cx, |t, _| (t.room, t.floats, t.beside) = (width, true, false));
        let body = Self::chat_keys(cx).child(self.transcript.clone());
        Some(
            div()
                .id("dock")
                .absolute()
                .right(tokens::SPACE_12)
                .bottom(if self.page.is_hub() { tokens::SPACE_12 } else { FOOT_H })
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

    // With the keys in the chat, its shortcuts come before those of the page.
    fn chat_keys(cx: &mut Context<Self>) -> Div {
        div()
            .size_full()
            .on_action(cx.listener(|s, _: &FindInChat, window, cx| {
                s.close_overlay(window, cx);
                s.open_chat_find(window, cx);
            }))
            .on_action(
                cx.listener(|s, _: &chat::PageUp, window, cx| {
                    s.transcript.update(cx, |t, cx| t.page(true, window, cx))
                }),
            )
            .on_action(cx.listener(|s, _: &chat::PageDown, window, cx| {
                s.transcript.update(cx, |t, cx| t.page(false, window, cx))
            }))
            .on_action(cx.listener(|s, _: &chat::ToLatest, _, cx| s.transcript.update(cx, |t, cx| t.to_latest(cx))))
            .on_action(cx.listener(|s, _: &chat::Allow, _, cx| s.transcript.update(cx, |t, cx| t.allow(false, cx))))
            .on_action(
                cx.listener(|s, _: &chat::AlwaysAllow, _, cx| s.transcript.update(cx, |t, cx| t.allow(true, cx))),
            )
            .on_action(cx.listener(|s, _: &chat::Deny, _, cx| s.transcript.update(cx, |t, cx| t.refuse(cx))))
    }

    // The review: the files of the session, and the session at the right.
    pub(super) fn review_el(&mut self, room: Pixels, cx: &mut Context<Self>) -> AnyElement {
        let most = (room - REVIEW_LEAST).max(CHAT_LEAST);
        let width = px(Prefs::of(cx).review_chat).clamp(CHAT_LEAST, most);
        self.workspace.update(cx, |w, _| w.room = room - width);
        let head = self.transcript.update(cx, |t, cx| {
            (t.room, t.floats, t.beside) = (width, false, true);
            t.header(true, cx)
        });
        let me = cx.weak_entity();
        let chat = Self::chat_keys(cx).child(self.transcript.clone());
        let body = split("review-chat", chat, self.workspace.clone())
            .at_end()
            .size(width)
            .within(CHAT_LEAST, most)
            .on_resize(move |w, _, cx| {
                let width = f32::from(*w);
                let _ = me.update(cx, |s, cx| {
                    let mut prefs = Prefs::of(cx).clone();
                    prefs.review_chat = width;
                    prefs.save(&s.dir);
                    prefs::apply(prefs, cx);
                });
            });
        div()
            .flex()
            .flex_col()
            .size_full()
            .child(head)
            .child(div().flex_1().min_h_0().child(body))
            .into_any_element()
    }

    // The sessions asked or worked on last, the newest first, by day.
    fn history(&self, cx: &mut Context<Self>) -> Vec<Entry> {
        let past = self.sidebar.read(cx).past(HISTORY);
        let mut day = String::new();
        let shell = cx.entity();
        let mut entries: Vec<Entry> = past
            .into_iter()
            .map(|(id, title, on)| {
                let shell = shell.clone();
                let entry = Entry::new(title, "", move |_, cx| {
                    shell.update(cx, |s, cx| s.sidebar.update(cx, |b, cx| b.open_saved(&id, cx)));
                });
                if day == on {
                    return entry;
                }
                day.clone_from(&on);
                entry.group(on)
            })
            .collect();
        let all = Entry::new("All sessions", "", move |_, cx| {
            shell.update(cx, |s, cx| {
                s.sidebar.update(cx, |b, cx| b.open_page(Page::AllChats, cx))
            });
        });
        entries.push(all.apart());
        entries
    }

    pub(super) fn foot_el(&self, c: &Colors, cx: &mut Context<Self>) -> Option<Div> {
        if self.page.is_hub() {
            return None;
        }
        let on = self.docked();
        let hover = c.list_hover;
        let chat = (!matches!(self.page, Page::Chat | Page::Review)).then(|| {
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
                .child("Chat")
                .on_click(cx.listener(|s, _, window, cx| {
                    if s.docked() {
                        s.hide_chat(&HideChat, window, cx);
                    } else {
                        s.open_chat(window, cx);
                    }
                }))
        });
        let foot = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_end()
            .gap(tokens::SPACE_2)
            .h(FOOT_H)
            .pr(tokens::SPACE_8)
            .text_size(tokens::TEXT_SMALL)
            .children(chat)
            .child(menu::icon(
                "foot-history",
                "history",
                "Session history",
                self.history(cx),
            ));
        Some(foot)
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
