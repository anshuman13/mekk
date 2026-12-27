// The tabs in the top row. Each has a way of its own through the window, with its own Back and Forward.
use gpui_kit::*;

use super::history::{Place, Trail};
use super::titlebar::Strip;
use super::{CloseOtherTabs, CloseTab, NewTab, NextTab, PrevTab, ReopenTab, Shell};
use crate::sidebar::{Page, RowState, page_icon, row_state, title};
use crate::store::NEW;

const RECENT: usize = 9;

// How a tab or a recent place looks: the state of a session in place of an icon.
#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    pub icon: &'static str,
    pub state: Option<RowState>,
    pub name: SharedString,
}

// What a tab shows in the row.
#[derive(Debug, Clone, PartialEq)]
pub struct Shown {
    pub look: Look,
    // It stands first with only its icon, and closing the others leaves it.
    pub pinned: bool,
}

pub struct Tab {
    trail: Trail,
    look: Look,
    pinned: bool,
}

impl Tab {
    fn new(trail: Trail) -> Self {
        let look = Look {
            icon: "comment",
            state: None,
            name: "New session".into(),
        };
        Self {
            trail,
            look,
            pinned: false,
        }
    }
}

pub struct Tabs {
    // The trail of the one that shows is the window's own, and its place here is empty.
    list: Vec<Tab>,
    at: usize,
    closed: Vec<Tab>,
    // The places seen last, in any tab, with the newest first.
    recent: Vec<(Look, Place)>,
}

impl Default for Tabs {
    fn default() -> Self {
        Self {
            list: vec![Tab::new(Trail::default())],
            at: 0,
            closed: Vec::new(),
            recent: Vec::new(),
        }
    }
}

impl Shell {
    fn look_of(&self, place: &Place, cx: &App) -> Option<Look> {
        let file = |path: &str| Look {
            icon: "file",
            state: None,
            name: path.rsplit('/').next().unwrap_or(path).to_owned().into(),
        };
        if let ["file", path, ..] = place.spot.parts().as_slice() {
            return Some(file(path));
        }
        if place.page.in_settings() {
            let group = match place.spot.parts().first() {
                Some(group) if place.page == Page::Settings => (*group).to_owned(),
                _ => title(place.page).to_owned(),
            };
            return Some(Look {
                icon: page_icon(Page::Settings),
                state: None,
                name: format!("Settings › {group}").into(),
            });
        }
        if place.page != Page::Chat {
            return Some(Look {
                icon: page_icon(place.page),
                state: None,
                name: match place.page {
                    Page::Project => "Sessions".into(),
                    Page::Away => "No answer".into(),
                    page => title(page).into(),
                },
            });
        }
        let id = place.chat.as_deref()?;
        let store = self.store.read(cx);
        let chat = store.chats.live.iter().find(|c| c.id == id);
        if chat.is_none() && id != NEW {
            return None;
        }
        let name = chat.map(|c| c.title.as_str()).filter(|t| !t.is_empty());
        Some(Look {
            icon: "comment",
            state: chat.and_then(row_state),
            name: name.unwrap_or("New session").to_owned().into(),
        })
    }

    // The top row as the window is now.
    pub(super) fn show_strip(&mut self, cx: &mut Context<Self>) {
        let at = self.tabs.at;
        for i in 0..self.tabs.list.len() {
            let trail = if i == at { &self.trail } else { &self.tabs.list[i].trail };
            let look = trail.now().and_then(|place| self.look_of(place, cx));
            if let Some(look) = look {
                self.tabs.list[i].look = look;
            }
        }
        if let Some(now) = self.trail.now().cloned() {
            let recent = &mut self.tabs.recent;
            recent.retain(|(_, place)| !place.same(&now));
            recent.insert(0, (self.tabs.list[at].look.clone(), now));
            recent.truncate(RECENT + 1);
        }
        let strip = Strip {
            tabs: self
                .tabs
                .list
                .iter()
                .map(|t| Shown {
                    look: t.look.clone(),
                    pinned: t.pinned,
                })
                .collect(),
            at,
            back: self.trail.has(true),
            forward: self.trail.has(false),
            recent: self.tabs.recent.iter().skip(1).map(|(look, _)| look.clone()).collect(),
            closed: !self.tabs.closed.is_empty(),
        };
        self.titlebar.update(cx, |t, cx| t.show(strip, cx));
    }

    // Puts the trail that shows back in its tab.
    fn put_away(&mut self) {
        let at = self.tabs.at;
        self.tabs.list[at].trail = std::mem::take(&mut self.trail);
    }

    fn take_tab(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.tabs.at = at;
        self.trail = std::mem::take(&mut self.tabs.list[at].trail);
        if let Some(place) = self.trail.now().cloned() {
            self.show_place(&place, window, cx);
        }
        self.show_strip(cx);
    }

    pub(super) fn pick_tab(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        if i != self.tabs.at && i < self.tabs.list.len() {
            self.close_overlay(window, cx);
            self.put_away();
            self.take_tab(i, window, cx);
        }
    }

    // One more tab after the one that shows, at `place` or at a new session.
    fn add_tab(&mut self, tab: Tab, window: &mut Window, cx: &mut Context<Self>) {
        self.close_overlay(window, cx);
        self.put_away();
        let at = self.tabs.list.len();
        self.tabs.list.push(tab);
        self.take_tab(at, window, cx);
    }

    pub(super) fn close_tab(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.tabs.list.len() < 2 || i >= self.tabs.list.len() {
            return;
        }
        self.put_away();
        let shown = self.tabs.at;
        let gone = self.tabs.list.remove(i);
        self.tabs.closed.push(gone);
        let at = if i < shown || shown == self.tabs.list.len() {
            shown - 1
        } else {
            shown
        };
        if i == shown {
            self.take_tab(at, window, cx);
        } else {
            self.tabs.at = at;
            self.trail = std::mem::take(&mut self.tabs.list[at].trail);
            self.show_strip(cx);
        }
    }

    // Closes the tabs beside `i` that `goes` names by place. A pinned one stays.
    fn close_all(&mut self, i: usize, goes: impl Fn(usize) -> bool, window: &mut Window, cx: &mut Context<Self>) {
        let gone = |at: usize, tab: &Tab| at != i && !tab.pinned && goes(at);
        if gone(self.tabs.at, &self.tabs.list[self.tabs.at]) {
            self.pick_tab(i, window, cx);
        }
        self.put_away();
        let shown = self.tabs.at;
        for (at, tab) in std::mem::take(&mut self.tabs.list).into_iter().enumerate() {
            if gone(at, &tab) {
                self.tabs.closed.push(tab);
                continue;
            }
            if at == shown {
                self.tabs.at = self.tabs.list.len();
            }
            self.tabs.list.push(tab);
        }
        self.trail = std::mem::take(&mut self.tabs.list[self.tabs.at].trail);
        self.show_strip(cx);
    }

    pub(super) fn close_others(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.close_all(i, |_| true, window, cx);
    }

    pub(super) fn close_after(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.close_all(i, |at| at > i, window, cx);
    }

    // Pinned tabs stand first, in the order they were pinned.
    pub(super) fn pin_tab(&mut self, i: usize, cx: &mut Context<Self>) {
        self.put_away();
        let mut tab = self.tabs.list.remove(i);
        tab.pinned = !tab.pinned;
        let to = self.tabs.list.iter().filter(|t| t.pinned).count();
        self.tabs.list.insert(to, tab);
        self.tabs.at = match self.tabs.at {
            at if at == i => to,
            at => {
                let without = if at > i { at - 1 } else { at };
                if without >= to { without + 1 } else { without }
            }
        };
        self.trail = std::mem::take(&mut self.tabs.list[self.tabs.at].trail);
        self.show_strip(cx);
    }

    pub(super) fn copy_tab(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        let trail = if i == self.tabs.at {
            &self.trail
        } else {
            &self.tabs.list[i].trail
        };
        let mut tab = Tab::new(Trail::default());
        if let Some(place) = trail.now().cloned() {
            tab.trail.see(place, None);
        }
        self.add_tab(tab, window, cx);
    }

    pub(super) fn go_recent(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        // The first one is the place that shows.
        if let Some((_, place)) = self.tabs.recent.get(i + 1).cloned() {
            self.show_place(&place, window, cx);
        }
    }

    pub(super) fn new_tab(&mut self, _: &NewTab, window: &mut Window, cx: &mut Context<Self>) {
        self.add_tab(Tab::new(Trail::default()), window, cx);
        self.new_chat(&super::NewChat, window, cx);
    }

    pub(super) fn close_this_tab(&mut self, _: &CloseTab, window: &mut Window, cx: &mut Context<Self>) {
        self.close_tab(self.tabs.at, window, cx);
    }

    pub(super) fn close_other_tabs(&mut self, _: &CloseOtherTabs, window: &mut Window, cx: &mut Context<Self>) {
        self.close_others(self.tabs.at, window, cx);
    }

    pub(super) fn reopen_tab(&mut self, _: &ReopenTab, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(tab) = self.tabs.closed.pop() {
            // It comes back as the last one.
            let tab = Tab { pinned: false, ..tab };
            self.add_tab(tab, window, cx);
        }
    }

    pub(super) fn next_tab(&mut self, _: &NextTab, window: &mut Window, cx: &mut Context<Self>) {
        self.pick_tab((self.tabs.at + 1) % self.tabs.list.len(), window, cx);
    }

    pub(super) fn prev_tab(&mut self, _: &PrevTab, window: &mut Window, cx: &mut Context<Self>) {
        let n = self.tabs.list.len();
        self.pick_tab((self.tabs.at + n - 1) % n, window, cx);
    }

    // A file or folder of `chat` got another path, or none when it was deleted.
    pub(super) fn file_moved(&mut self, chat: &str, from: &str, to: Option<&str>) {
        self.trail.moved(chat, from, to);
        for tab in &mut self.tabs.list {
            tab.trail.moved(chat, from, to);
        }
    }
}
