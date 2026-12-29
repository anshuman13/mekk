// The tabs in the top row. Each has a way of its own through the window, with its own Back and Forward.
use gpui_kit::*;

use super::history::{Place, Trail};
use super::titlebar::Strip;
use super::{CloseOtherTabs, CloseTab, NewTab, NextTab, PrevTab, ReopenTab, Shell};
use crate::sidebar::{Page, RowState, page_icon, row_state, title};
use crate::sketches::rules::sketch_title;
use crate::store::NEW;

const RECENT: usize = 9;

// How a tab or a recent place looks: the state of a session in place of an icon.
#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    pub icon: &'static str,
    pub state: Option<RowState>,
    pub name: SharedString,
    // An open file with text that is not saved.
    pub unsaved: bool,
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
            unsaved: false,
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

// The file a tab shows.
fn file_of(trail: &Trail) -> Option<(&str, &str)> {
    let now = trail.now()?;
    match now.spot.parts().as_slice() {
        ["file", path, ..] => Some((now.chat.as_deref()?, *path)),
        _ => None,
    }
}

impl Shell {
    fn is_unsaved(&self, place: &Place, path: &str, cx: &App) -> bool {
        let chat = place.chat.as_deref().unwrap_or_default();
        self.workspace.read(cx).editor.read(cx).has_unsaved(chat, path)
    }

    // The file of the tab at `i`.
    fn tab_file(&self, i: usize) -> Option<(String, String)> {
        let trail = if i == self.tabs.at {
            &self.trail
        } else {
            &self.tabs.list.get(i)?.trail
        };
        file_of(trail).map(|(chat, path)| (chat.to_owned(), path.to_owned()))
    }

    // Before the editor shows a file: the tab that has it comes to the front. When the file that shows stays open, the new
    // one gets a tab of its own, and else it takes the place of the one before.
    pub(super) fn file_opens(&mut self, path: &str, apart: bool, _: &mut Window, cx: &mut Context<Self>) {
        let file = (self.workspace.read(cx).chat().to_owned(), path.to_owned());
        let has = |s: &Self, i: usize| s.tab_file(i).as_ref() == Some(&file);
        if has(self, self.tabs.at) {
            return;
        }
        let there = (0..self.tabs.list.len()).find(|i| has(self, *i));
        let at = match there {
            Some(i) => i,
            None if apart && self.tab_file(self.tabs.at).is_some() => {
                self.tabs.list.push(Tab::new(Trail::default()));
                self.tabs.list.len() - 1
            }
            None => return,
        };
        self.put_away();
        self.tabs.at = at;
        self.trail = std::mem::take(&mut self.tabs.list[at].trail);
        self.show_strip(cx);
    }

    // The editor closed a file, so its tab goes too. The last tab stays and shows the files.
    pub(super) fn file_shut(&mut self, path: &str, window: &mut Window, cx: &mut Context<Self>) {
        let file = (self.workspace.read(cx).chat().to_owned(), path.to_owned());
        while self.tabs.list.len() > 1
            && let Some(i) = (0..self.tabs.list.len()).find(|i| self.tab_file(*i).as_ref() == Some(&file))
        {
            self.drop_tab(i, window, cx);
        }
    }

    // Whether the file of the tab at `i` has text that is not saved and shows in no other tab, so closing it has to ask.
    fn holds_unsaved(&self, i: usize, cx: &App) -> bool {
        let Some(file) = self.tab_file(i) else { return false };
        let other = (0..self.tabs.list.len()).any(|j| j != i && self.tab_file(j).as_ref() == Some(&file));
        !other && self.workspace.read(cx).editor.read(cx).has_unsaved(&file.0, &file.1)
    }

    // Takes the file of a closed tab out of the editor, unless another tab shows it.
    fn let_go(&mut self, file: Option<(String, String)>, cx: &mut Context<Self>) {
        let Some((chat, path)) = file else { return };
        let other = (0..self.tabs.list.len()).any(|i| self.tab_file(i).is_some_and(|(c, p)| c == chat && p == path));
        if !other && self.workspace.read(cx).chat() == chat {
            let editor = self.workspace.read(cx).editor.clone();
            editor.update(cx, |e, cx| e.close_all(&path, cx));
        }
    }

    fn look_of(&self, place: &Place, cx: &App) -> Option<Look> {
        let file = |path: &str| Look {
            icon: "file",
            state: None,
            name: path.rsplit('/').next().unwrap_or(path).to_owned().into(),
            unsaved: self.is_unsaved(place, path, cx),
        };
        if let ["file", path, ..] = place.spot.parts().as_slice() {
            return Some(file(path));
        }
        let own = match (place.page, place.spot.parts().as_slice()) {
            (Page::Sketches, ["sketch", path]) => {
                Some(sketch_title(path.rsplit('/').next().unwrap_or(path)).to_owned())
            }
            (Page::Deploy, ["place", name]) => self.deploy.read(cx).place_name(name),
            _ => None,
        };
        if let Some(name) = own {
            return Some(Look {
                icon: page_icon(place.page),
                state: None,
                name: name.into(),
                unsaved: false,
            });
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
                unsaved: false,
            });
        }
        if !matches!(place.page, Page::Chat | Page::Review) {
            return Some(Look {
                icon: page_icon(place.page),
                state: None,
                name: match place.page {
                    Page::Away => "No answer".into(),
                    page => title(page).into(),
                },
                unsaved: false,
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
            unsaved: false,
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
            side: Some(self.sidebar.read(cx)).filter(|s| s.shown).map(|s| s.wide),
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

    // A file with text that is not saved is asked about first. The text of another session's file stays kept with it.
    pub(super) fn close_tab(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        if i >= self.tabs.list.len() {
            return;
        }
        let file = self.tab_file(i);
        let here = file.as_ref().is_some_and(|f| f.0 == self.workspace.read(cx).chat());
        if here && self.holds_unsaved(i, cx) {
            self.pick_tab(i, window, cx);
            return self.let_go_shown(file, cx);
        }
        if self.tabs.list.len() < 2 {
            return self.let_go_shown(file, cx);
        }
        self.drop_tab(i, window, cx);
        self.let_go(file, cx);
    }

    fn let_go_shown(&mut self, file: Option<(String, String)>, cx: &mut Context<Self>) {
        if let Some((_, path)) = file {
            let editor = self.workspace.read(cx).editor.clone();
            editor.update(cx, |e, cx| e.close_all(&path, cx));
        }
    }

    fn drop_tab(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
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

    // Closes the tabs beside `i` that `goes` names by place. A pinned one stays, and a file that is not saved.
    fn close_all(&mut self, i: usize, goes: impl Fn(usize) -> bool, window: &mut Window, cx: &mut Context<Self>) {
        let kept: Vec<bool> = (0..self.tabs.list.len()).map(|at| self.holds_unsaved(at, cx)).collect();
        let gone = |at: usize, tab: &Tab| at != i && !tab.pinned && !kept[at] && goes(at);
        if gone(self.tabs.at, &self.tabs.list[self.tabs.at]) {
            self.pick_tab(i, window, cx);
        }
        self.put_away();
        let shown = self.tabs.at;
        let mut files = vec![];
        for (at, tab) in std::mem::take(&mut self.tabs.list).into_iter().enumerate() {
            if gone(at, &tab) {
                files.push(file_of(&tab.trail).map(|(chat, path)| (chat.to_owned(), path.to_owned())));
                self.tabs.closed.push(tab);
                continue;
            }
            if at == shown {
                self.tabs.at = self.tabs.list.len();
            }
            self.tabs.list.push(tab);
        }
        self.trail = std::mem::take(&mut self.tabs.list[self.tabs.at].trail);
        for file in files {
            self.let_go(file, cx);
        }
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
