// The Sessions section: the project folders, each with its sessions, then its files, changes, sketches and what goes live.
use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::*;

use super::folders::{is_ask, is_default};
use super::projects::{self, Group};
use super::rules::{self, Mark, NeedsRow, RowState};
use super::{ListClicked, OpenSelected, Page, Sidebar, Stand, live_of, now, parts, row_menu};
use crate::format::capital;
use crate::net::SavedSession;
use crate::protocol::LiveChat;
use crate::theme::kit::Tip as _;
use crate::theme::menu::{self, Entry};
use crate::theme::{Colors, Theme, kit, tokens};
use crate::time::{day_word, now_ms, stamp};

// The line at the left of the sessions of a folder.
const LINE_X: Pixels = px(44.);

struct ChatRow<'a> {
    chat: &'a SavedSession,
    live: Option<&'a LiveChat>,
    // How many chats it started.
    under: usize,
    // Another chat started it.
    started: bool,
    menu: row_menu::Menu,
}

pub(super) fn last_used(chat: &SavedSession, live: Option<&LiveChat>) -> f64 {
    live.map_or(0.0, |l| l.last_active as f64).max(chat.last_modified)
}

impl Sidebar {
    // Every chat that waits for you, longest first.
    pub fn waiting<'a>(&'a self, cx: &'a App) -> Vec<NeedsRow<'a>> {
        let rows = self.needs_you(cx).into_iter();
        rows.filter(|(_, state)| *state == RowState::Needs)
            .map(|(row, _)| row)
            .collect()
    }

    // The project folders with their last sessions.
    pub(super) fn folders_shown<'a>(&'a self, live: &[(&'a str, &'a LiveChat)]) -> Vec<Group<'a>> {
        // The questions to Mordin stand in his history.
        let all = self.saved.iter().chain(&self.new).filter(|s| !is_ask(&s.cwd));
        let all: Vec<&SavedSession> = all.collect();
        let mut groups = projects::groups(&all, |cwd| self.places.home(cwd), |s| self.stand(s, live));
        groups.iter_mut().for_each(Group::shorten);
        groups
    }

    // The name of the project a folder belongs to.
    pub fn project_of<'a>(&'a self, cwd: &'a str) -> &'a str {
        projects::name(self.places.home(cwd))
    }

    fn stand(&self, chat: &SavedSession, live: &[(&str, &LiveChat)]) -> Stand {
        let open = live_of(live, &chat.session_id);
        Stand {
            pinned: self.pins.contains(&chat.session_id),
            stopped: Mark::of(Some(chat), open).state == Some(RowState::Failed),
            last: last_used(chat, open),
        }
    }

    // Every chat of a project, the last used first.
    pub(super) fn in_project<'a>(&'a self, cwd: &str, cx: &'a App) -> Vec<(&'a SavedSession, Option<RowState>, f64)> {
        let live = self.live_rows(cx);
        let saved: Vec<&SavedSession> = self.saved.iter().collect();
        let groups = projects::groups(&saved, |cwd| self.places.home(cwd), |s| self.stand(s, &live));
        let rows = groups.into_iter().filter(|g| g.cwd == cwd).flat_map(|g| g.rows);
        let mut rows: Vec<_> = rows
            .map(|r| {
                let open = live_of(&live, &r.chat.session_id);
                let state = Mark::of(Some(r.chat), open).state;
                (r.chat, state, last_used(r.chat, open))
            })
            .collect();
        rows.sort_by(|a, b| b.2.total_cmp(&a.2));
        rows
    }

    // The last sessions, or questions to Mordin, with the day each was used: its id, name and day.
    pub fn past(&self, asked: bool, most: usize) -> Vec<(String, String, String)> {
        let mut rows: Vec<&SavedSession> = self.saved.iter().collect();
        rows.retain(|s| s.parent_id.is_none() && is_ask(&s.cwd) == asked);
        rows.sort_by(|a, b| b.last_modified.total_cmp(&a.last_modified));
        let named = |s: &SavedSession| if s.title.is_empty() { "New session" } else { &s.title }.to_owned();
        rows.truncate(most);
        rows.into_iter()
            .map(|s| {
                (
                    s.session_id.clone(),
                    named(s),
                    capital(&day_word(s.last_modified as i64, now_ms())),
                )
            })
            .collect()
    }

    // The page with every chat of a project.
    pub fn open_project(&mut self, cwd: &str, cx: &mut Context<Self>) {
        cwd.clone_into(&mut self.project);
        self.open_page(Page::Project, cx);
    }

    pub(super) fn group_open(&self, g: &Group, now: f64, cx: &App) -> bool {
        let live = &self.store.read(cx).chats.live;
        let busy = live.iter().any(|l| self.places.home(&l.cwd) == g.cwd);
        let folded = self.folds.get(g.cwd).copied();
        !folded.unwrap_or_else(|| projects::idle(busy, g.last(), now))
    }

    // Lies over the cursor's row and scrolls the list just enough to show it after an arrow key.
    fn revealer(&self) -> impl IntoElement + use<> {
        let (reveal, scroll) = (self.reveal.clone(), self.scroll.clone());
        let place = move |row: Bounds<Pixels>, window: &mut Window, _: &mut App| {
            let view = scroll.bounds();
            let by = if row.top() < view.top() {
                view.top() - row.top()
            } else {
                (view.bottom() - row.bottom()).min(px(0.))
            };
            if reveal.take() && by != px(0.) {
                scroll.set_offset(scroll.offset() + point(px(0.), by));
                window.refresh();
            }
        };
        canvas(place, |_, (), _, _| {}).absolute().inset_0()
    }

    // What the header of the open session can do with it; a session without a message is not saved yet.
    pub fn open_menu(&self, cx: &App) -> Option<row_menu::Menu> {
        let live = self.live_rows(cx);
        let id = self.store.read(cx).chat_id();
        let row = live.iter().find(|(_, c)| c.id == id).map_or(id, |(row, _)| *row);
        let chat = self.saved.iter().find(|s| s.session_id == row)?;
        Some(self.menu(chat, &live))
    }

    fn menu(&self, chat: &SavedSession, live: &[(&str, &LiveChat)]) -> row_menu::Menu {
        let id = &chat.session_id;
        let busy = |id: &str| live_of(live, id).is_some_and(rules::busy);
        row_menu::Menu {
            id: id.clone(),
            title: chat.title.clone(),
            pinned: self.pins.contains(id),
            muted: self.mutes.contains(id),
            busy: !projects::at_rest(chat, &self.saved, busy),
            build: projects::started(chat, &self.saved),
        }
    }

    // The row the arrow keys are on.
    pub(super) fn with_cursor(&self, row: Stateful<Div>, cursor: bool, c: &Colors) -> Stateful<Div> {
        row.when(cursor, |d| kit::at(d, Some(&self.focus), c).child(self.revealer()))
    }

    // As Enter on the row, so the chat takes the keys.
    fn clicked(id: String, cx: &Context<Self>) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
        cx.listener(move |s, _, window, cx| {
            s.focus.focus(window, cx);
            s.cursor = Some(id.clone());
            window.dispatch_action(Box::new(OpenSelected), cx);
        })
    }

    // Opens the page with every chat that waits.
    pub fn open_waiting(&mut self, cx: &mut Context<Self>) {
        self.open_page(Page::Needs, cx);
    }

    fn chat_row(&self, row: ChatRow, viewing: Option<&str>, focused: bool, cx: &Context<Self>) -> AnyElement {
        let ChatRow {
            chat,
            live,
            under,
            started,
            menu,
        } = row;
        let c = Theme::of(cx).c;
        let mark = Mark::of(Some(chat), live);
        let id = chat.session_id.clone();
        let on = viewing == Some(id.as_str()) && self.page == Page::Chat;
        let cursor = focused && self.cursor.as_deref() == Some(id.as_str());
        let name = if chat.title.is_empty() {
            "New session"
        } else {
            &chat.title
        };
        let left = parts::SESSION + if started { tokens::SPACE_12 } else { px(0.) };
        // The sessions it started, behind an arrow after its title.
        let fold = (under > 0).then(|| {
            let fold_id = id.clone();
            div()
                .id(SharedString::from(format!("fold-{id}")))
                .flex_none()
                .child(parts::fold(self.unfolded.contains(&id), &c))
                .on_click(cx.listener(move |s, _, _, cx| {
                    cx.stop_propagation();
                    if let Some(i) = s.unfolded.iter().position(|x| *x == fold_id) {
                        s.unfolded.remove(i);
                    } else {
                        s.unfolded.push(fold_id.clone());
                    }
                    cx.notify();
                }))
        });
        let line = parts::place_row(format!("chat-{id}"), None, name.to_owned(), on, &c)
            .ml(left)
            .pl(tokens::SPACE_6)
            .when(mark.news() && !on, |d| d.text_color(c.fg))
            .children(fold);
        let line = self
            .with_cursor(line, cursor, &c)
            .on_click(Self::clicked(id.clone(), cx));
        let state = mark.state.map(|state| {
            let since = stamp(last_used(chat, live) as i64, now_ms());
            div()
                .id(SharedString::from(format!("sign-{id}")))
                .child(parts::sign(state, &c))
                .tip(format!("{} since {since}", state.says()))
        });
        // Without a session there is nothing to rename, pin or archive.
        if self.new.iter().any(|n| n.session_id == id) {
            return line.children(state).into_any_element();
        }
        let entries = menu.entries(&cx.entity());
        let end = menu::button(&menu.id, entries.clone()).of(menu.title.clone());
        let end = end.in_place_of(div().children(state));
        menu::on_right_click(&menu.id, line.child(end), entries)
    }

    // A project's row, which folds what is in it. Over its end while you point at it: a new session in it, and its menu.
    fn project_row(&self, g: &Group, open: bool, c: &Colors, cx: &Context<Self>) -> AnyElement {
        let (key, start) = (g.cwd.to_owned(), g.cwd.to_owned());
        let entries = Rc::new(self.project_menu(g, cx));
        let new = parts::act(SharedString::from(format!("group-new-{key}")), "add", c)
            .tip("New session in this folder")
            .on_click(cx.listener(move |s, _, _, cx| {
                cx.stop_propagation();
                s.new_in(&start, cx);
            }));
        // A folded project only tells that a session in it stopped.
        let sign = (!open && g.stopped).then(|| parts::sign(RowState::Failed, c));
        let end = div()
            .absolute()
            .right(tokens::SPACE_4)
            .flex()
            .items_center()
            .opacity(0.)
            .group_hover(kit::ROW_GROUP, |s| s.opacity(1.))
            .child(new)
            .child(
                div()
                    .capture_any_mouse_down(cx.listener(|s, _, _, cx| s.opens_places(cx)))
                    .child(menu::button(&format!("project-{key}"), entries.clone()).of(g.name.to_owned())),
            );
        let hover = c.list_hover;
        let row = div()
            .id(SharedString::from(format!("group-{key}")))
            .group(kit::ROW_GROUP)
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .gap(tokens::SPACE_6)
            .h(tokens::H_NAV)
            .mx(parts::EDGE)
            .px(tokens::SPACE_8)
            .rounded(tokens::R_CONTROL)
            .text_size(tokens::TEXT_SMALL)
            .font_weight(FontWeight::MEDIUM)
            .text_color(c.fg_muted)
            .cursor_pointer()
            .hover(move |d| d.bg(hover))
            .child(parts::icon("folder", tokens::ICON, c.fg_muted))
            .child(kit::cut(g.name.to_owned()).min_w_0())
            .child(parts::fold(open, c))
            .child(div().flex_1())
            .children(sign)
            .child(end)
            .on_click(cx.listener(move |s, _, _, cx| {
                s.folds.insert(key.clone(), open);
                cx.notify();
            }));
        let row = row.on_mouse_down(MouseButton::Right, cx.listener(|s, _, _, cx| s.opens_places(cx)));
        menu::on_right_click(&format!("project-{}", g.cwd), row, entries)
    }

    // The files, changes, sketches and what goes live of a folder. They follow the open session, so another folder opens
    // its last one with them.
    fn place_rows(&self, g: &Group, c: &Colors, cx: &Context<Self>) -> Vec<Stateful<Div>> {
        let here = self.store.read(cx).box_session().cwd.as_deref();
        let here = here.is_some_and(|cwd| self.places.home(cwd) == g.cwd);
        let dirty = self.places.repo(g.cwd).map_or(0, |r| r.dirty as usize);
        let rows = [
            ("folder", "Files", Page::Files, 0),
            ("source-control", "Changes", Page::Changes, dirty),
            ("paintcan", "Sketches", Page::Sketches, 0),
            ("rocket", "Going live", Page::Deploy, 0),
        ];
        let rows = rows.into_iter().filter(|r| self.deploys || r.2 != Page::Deploy);
        rows.map(|(icon, name, page, n)| {
            let on = here && (self.page == page || page == Page::Files && self.page == Page::Search);
            let last = g.rows.first().map(|r| r.chat.session_id.clone());
            let key = format!("{}-{}", page.name(), g.cwd);
            parts::place_row(key.clone(), Some(icon), name, on, c)
                .ml(parts::UNDER)
                .pl(tokens::SPACE_6)
                .children((n > 0).then(|| parts::count(n, c)))
                .debug_selector(move || key.clone())
                .on_click(cx.listener(move |s, _, _, cx| {
                    if let Some(id) = last.as_ref().filter(|_| !here) {
                        s.open_saved(id, cx);
                    }
                    s.go(page, cx);
                    if matches!(page, Page::Files | Page::Changes) {
                        cx.emit(ListClicked(page));
                    }
                }))
        })
        .collect()
    }

    // The folder of a project and its worktrees: each starts a chat there.
    fn project_menu(&self, g: &Group, cx: &Context<Self>) -> Vec<Entry> {
        let dirty = |n: u32| (n > 0).then(|| format!("{n} uncommitted"));
        let repo = self.places.repo(g.cwd);
        let branch = repo.map(|r| r.branch.clone()).filter(|b| !is_default(b));
        let note = [branch, repo.and_then(|r| dirty(r.dirty))];
        let note = note.into_iter().flatten().collect::<Vec<_>>().join(" · ");
        let folder = Self::starts(format!("New session in {}", g.name), "folder", g.cwd, cx).note(note);
        let trees = self.places.trees_of(g.cwd).into_iter().enumerate().map(|(i, w)| {
            let note = dirty(w.dirty).or_else(|| w.merged.map(|_| "Merged".to_owned()));
            let name = projects::name(&w.name).to_owned();
            let entry = Self::starts(name, "git-branch", &w.cwd, cx).note(note.unwrap_or_default());
            if i == 0 { entry.apart() } else { entry }
        });
        let (bar, cwd) = (cx.entity(), g.cwd.to_owned());
        let all = Entry::new(format!("All sessions in {}", g.name), "history", move |_, cx| {
            bar.update(cx, |s, cx| s.open_project(&cwd, cx));
        });
        std::iter::once(folder).chain(trees).chain([all.apart()]).collect()
    }

    // A line of a menu that starts a chat in a folder.
    fn starts(label: String, icon: &'static str, cwd: &str, cx: &Context<Self>) -> Entry {
        let (bar, cwd) = (cx.entity(), cwd.to_owned());
        Entry::new(label, icon, move |_, cx| bar.update(cx, |s, cx| s.new_in(&cwd, cx)))
    }

    // Behind the plus: a session here, in a project without sessions, or in any other folder.
    fn new_menu(&self, cx: &Context<Self>) -> Vec<Entry> {
        let (bar, other) = (cx.entity(), cx.entity());
        let here = Entry::new("New session here", "add", move |_, cx| {
            bar.update(cx, |s, cx| s.new_here(cx));
        });
        let unused = self.places.unused(&self.saved).into_iter().enumerate().map(|(i, r)| {
            let entry = Self::starts(projects::name(&r.cwd).to_owned(), "folder", &r.cwd, cx);
            if i == 0 { entry.apart() } else { entry }
        });
        let folder = Entry::new("Other folder…", "new-folder", move |_, cx| {
            other.update(cx, |_, cx| {
                parts::pick_folder(cx, |s: &mut Self, cwd, cx| s.new_in(&cwd, cx));
            });
        });
        std::iter::once(here.note("⌘N"))
            .chain(unused)
            .chain([folder.apart()])
            .collect()
    }

    pub(super) fn sessions_section(&self, focused: bool, c: &Colors, cx: &Context<Self>) -> Div {
        let open = !self.sessions_folded;
        let head = parts::fold_head("sessions-fold", "Sessions", open, c)
            .child(div().flex_1())
            .child(
                div()
                    .capture_any_mouse_down(cx.listener(|s, _, _, cx| s.opens_places(cx)))
                    .opacity(0.)
                    .group_hover(kit::ROW_GROUP, |s| s.opacity(1.))
                    .child(menu::icon("projects-new", "add", "New session", self.new_menu(cx))),
            )
            .on_click(cx.listener(|s, _, _, cx| {
                s.sessions_folded = !s.sessions_folded;
                cx.notify();
            }));
        let mut list = parts::rows().child(head);
        if !open {
            return list;
        }
        if self.saved.is_empty() {
            return list.child(self.nothing_el(c, cx));
        }
        let now = now();
        let viewing = self.viewing(cx);
        let live = self.live_rows(cx);
        for g in &self.folders_shown(&live) {
            let open = self.group_open(g, now, cx);
            list = list.child(self.project_row(g, open, c, cx));
            if !open {
                continue;
            }
            let mut kids = parts::rows().relative().child(
                div()
                    .absolute()
                    .left(LINE_X)
                    .top_0()
                    .bottom_0()
                    .w(tokens::LINE)
                    .bg(c.border),
            );
            let row_of = |chat, under, started| ChatRow {
                chat,
                live: live_of(&live, &chat.session_id),
                under,
                started,
                menu: self.menu(chat, &live),
            };
            for row in &g.rows {
                let first = row_of(row.chat, row.under.len(), false);
                kids = kids.child(self.chat_row(first, viewing.as_deref(), focused, cx));
                for u in projects::under(row, &self.unfolded, |id| self.calls(id, &live)) {
                    kids = kids.child(self.chat_row(row_of(u, 0, true), viewing.as_deref(), focused, cx));
                }
            }
            list = list.child(kids).children(self.place_rows(g, c, cx));
        }
        list
    }

    // Without saved chats: they are on their way, there are none, or they did not load.
    fn nothing_el(&self, c: &Colors, cx: &Context<Self>) -> Div {
        if self.failed {
            let retry = kit::button("sessions-retry", "Retry", c).on_click(cx.listener(|s, _, _, cx| s.load_saved(cx)));
            return parts::nothing("The sessions could not be loaded.", crate::theme::again(cx, retry), c);
        }
        if !self.read {
            return kit::loading_lines("sessions-loading", 6)
                .px(tokens::SPACE_16)
                .py(tokens::SPACE_12);
        }
        let new = kit::primary("sessions-first", "New session", "", c)
            .font_weight(FontWeight::NORMAL)
            .debug_selector(|| "sessions-first".into())
            .on_click(cx.listener(|s, _, _, cx| s.new_here(cx)));
        parts::nothing("No sessions yet", Some(new), c)
    }

    // These are archived no longer, before the server's list says so.
    // Without `ids` all of them.
    pub(super) fn unlist(&mut self, ids: Option<&[String]>) {
        if let Some(bin) = &mut self.bin {
            bin.retain(|b| ids.is_some_and(|ids| !ids.contains(&b.session_id)));
        }
    }

    // These are archived no longer or deleted, before the server's list says so. Without `ids` every archived one.
    pub(super) fn gone(&mut self, ids: Option<&[String]>, deleted: bool) {
        self.unlist(ids);
        if let Some(ids) = ids.filter(|_| deleted) {
            self.saved.retain(|s| !ids.contains(&s.session_id));
        }
    }

    pub(super) fn undo_archive(&mut self, id: String, cx: &mut Context<Self>) {
        let api = self.store.read(cx).api();
        cx.spawn(async move |this, cx| {
            let done = cx
                .background_spawn(async move { api.undo_archive(&id).map(|_| id) })
                .await;
            let _ = this.update(cx, |s, cx| match done {
                Ok(id) => {
                    s.unlist(Some(&[id]));
                    s.edited(cx);
                }
                Err(e) => s.say(format!("Not restored: {e}"), None, cx),
            });
        })
        .detach();
    }
}
