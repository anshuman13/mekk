// The sidebar: the pages, the Mordin section and the sessions by project folder.
mod all;
mod folders;
mod nav;
pub mod parts;
pub mod projects;
mod row_menu;
mod rules;
mod sessions;

pub use all::AllChats;
pub(crate) use all::rules::{marks, words};
pub use folders::{Places, chat_place};
use projects::Stand;
pub use projects::ago;
use rules::Mark;
pub use rules::{ChatAct, NeedsRow, RowState, next_waiting, row_state, step};

pub use folders::{is_ask, is_personal};
use gpui_kit::prelude::*;
use gpui_kit::*;
pub use nav::page_icon;

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::time::Duration;

use serde_json::{Value, json};

use crate::net::{Api, Binned, SavedSession};
use crate::protocol::LiveChat;
use crate::settings::Settings;
use crate::settings::prefs::Prefs;
use crate::shell::frames;
use crate::shell::update::AppUpdate;
use crate::shell::wake::{self, Every, Reads, Scope};
use crate::store::{Changed, Kept, Marked, Restored, Stale, Store, ToAllChats};
use crate::theme::{Theme, tokens};

actions!(sidebar, [SelectPrev, SelectNext, OpenSelected]);

const CONTEXT: &str = "Sidebar";
// The list's width until you drag its edge, and how far that goes.
pub const W: Pixels = px(244.);
const LEAST_W: Pixels = px(200.);
const MOST_W: Pixels = px(420.);

// At most 30% of a small window, so that the page beside it keeps the most of it.
pub fn list_w(wide: Pixels, window: Pixels) -> Pixels {
    wide.max(LEAST_W).min(MOST_W).min(window * 0.3)
}

// The page rows in sidebar order with their titles.
pub const PAGES: [(Page, &str); 27] = [
    (Page::Home, "Home"),
    (Page::Tasks, "Tasks"),
    (Page::Meetings, "Meetings"),
    (Page::Wiki, "Library"),
    (Page::Memory, "Memory"),
    (Page::Board, "Board"),
    (Page::Projects, "Projects"),
    (Page::Jobs, "Routines"),
    (Page::HubSearch, "Search"),
    (Page::Summary, "Slack"),
    (Page::Finance, "Finance"),
    (Page::Travel, "Travel"),
    (Page::Review, "Review"),
    (Page::Files, "Files"),
    (Page::Search, "Find in files"),
    (Page::Changes, "Changes"),
    (Page::Terminal, "Terminal"),
    (Page::Deploy, "Going live"),
    (Page::GitHub, "Pull requests"),
    (Page::Mcp, "MCP servers"),
    (Page::Usage, "Usage"),
    (Page::Settings, "Settings"),
    (Page::Design, "Design system"),
    (Page::Sketches, "Sketches"),
    (Page::Needs, "Needs you"),
    (Page::Mordin, "Mordin"),
    (Page::AllChats, "All sessions"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Chat,
    Home,
    Tasks,
    Meetings,
    Wiki,
    Memory,
    Board,
    Projects,
    Jobs,
    HubSearch,
    Summary,
    Finance,
    Travel,
    Deploy,
    GitHub,
    Mcp,
    Usage,
    Settings,
    Design,
    // The files of the open session with the session beside them.
    Review,
    Files,
    Search,
    Changes,
    // The terminals of the open session.
    Terminal,
    Sketches,
    // Every chat that waits for you.
    Needs,
    // The one conversation with Mordin.
    Mordin,
    // Any chat, also an archived one.
    AllChats,
    // Every chat of one project, `Sidebar::project`. Not a page to go to by name.
    // What is wrong with the Mac that does not answer. Not a page to go to by name.
    Away,
}

impl Page {
    pub fn name(self) -> &'static str {
        match self {
            Page::Chat => "chat",
            Page::Home => "home",
            Page::Tasks => "tasks",
            Page::Meetings => "meetings",
            Page::Wiki => "wiki",
            Page::Memory => "memory",
            Page::Board => "board",
            Page::Projects => "projects",
            Page::Jobs => "jobs",
            Page::HubSearch => "hub-search",
            Page::Summary => "summary",
            Page::Finance => "finance",
            Page::Travel => "travel",
            Page::Deploy => "deploy",
            Page::GitHub => "github",
            Page::Mcp => "mcp",
            Page::Usage => "usage",
            Page::Settings => "settings",
            Page::Design => "design",
            Page::Review => "review",
            Page::Files => "files",
            Page::Search => "search",
            Page::Changes => "changes",
            Page::Terminal => "terminal",
            Page::Sketches => "sketches",
            Page::Needs => "needs",
            Page::Mordin => "mordin",
            Page::AllChats => "all-chats",
            Page::Away => "away",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        PAGES.iter().map(|(p, _)| *p).find(|p| p.name() == name)
    }

    // Hub pages show the Ask bar under them.
    pub fn is_workspace(self) -> bool {
        matches!(
            self,
            Page::Review | Page::Files | Page::Search | Page::Changes | Page::Terminal
        )
    }

    // A list of chats, with the Sessions list beside it.
    pub fn lists_chats(self) -> bool {
        matches!(self, Page::Needs | Page::AllChats)
    }

    // Settings and the pages its list has beside its own groups.
    pub fn in_settings(self) -> bool {
        matches!(self, Page::Settings | Page::Mcp | Page::Usage)
    }

    // The Board and Projects show the same tasks, with one list of them at the side.
    pub fn has_board(self) -> bool {
        matches!(self, Page::Board | Page::Projects)
    }

    pub fn is_hub(self) -> bool {
        matches!(
            self,
            Page::Home
                | Page::Needs
                | Page::Mordin
                | Page::Tasks
                | Page::Meetings
                | Page::Wiki
                | Page::Board
                | Page::Projects
                | Page::Jobs
                | Page::HubSearch
                | Page::Summary
        )
    }
}

pub fn title(page: Page) -> &'static str {
    PAGES.iter().find(|(p, _)| *p == page).map_or("", |(_, t)| t)
}

pub struct Sidebar {
    store: Entity<Store>,
    pub focus: FocusHandle,
    pub page: Page,
    pub shown: bool,
    // As wide as you made it. `list_w` keeps it in bounds.
    pub wide: Pixels,
    // The two sections, folded or not.
    pub mordin_folded: bool,
    pub sessions_folded: bool,
    // The numbers after the pages, by name.
    pub counts: BTreeMap<&'static str, usize>,
    pub settings: Option<Entity<Settings>>,
    pub update: Option<Entity<AppUpdate>>,
    // The repos and worktrees, by which the chats stand in projects.
    places: Places,
    read_places: Entity<Reads>,
    // The folders of the open chats. A new one may be a worktree that `places` does not have.
    folders: BTreeSet<String>,
    // The Mac has a deploy service, so Going live has its icon.
    pub deploys: bool,
    // The archived chats, None until they are read.
    bin: Option<Vec<Binned>>,
    // The last read of them failed.
    bin_failed: bool,
    // The chat last opened here, shown before its init arrives.
    opened: Option<String>,
    saved: Vec<SavedSession>,
    // The new chats that wait for their account.
    new: Vec<SavedSession>,
    // The saved chats were read once.
    pub read: bool,
    // The last read of them failed.
    failed: bool,
    // The projects you folded (true) or opened yourself, by folder.
    pub folds: BTreeMap<String, bool>,
    // The project All sessions shows alone, empty for all of them.
    pub project: String,
    // The listed sessions of the pinned chats, and of the muted ones.
    pins: Vec<String>,
    mutes: Vec<String>,
    unfolded: Vec<String>,
    // The Sessions row the arrow keys are on, by session id; Enter opens it.
    cursor: Option<String>,
    // An arrow key moved the cursor, so its row scrolls into view when it is drawn.
    reveal: Rc<Cell<bool>>,
    scroll: ScrollHandle,
    _subs: [Subscription; 6],
    // Reads the saved chats and the bin, also when a live chat changes what is saved.
    poll: Entity<Reads>,
    _minute: Entity<Every>,
    live: Vec<Saved>,
    now: Now,
    // The ages as last drawn, which change by themselves.
    ages: Vec<String>,
    // Counts what changed in `saved` since a read of it began, which may not have that change yet.
    edits: u64,
    renaming: Option<row_menu::Renaming>,
    note: Option<row_menu::Note>,
    // The chat whose menu is open from its button.
    // The chats ⇧⌘N opened in a row; going anywhere else ends it.
    walk: Vec<String>,
}

// The list as the Mac last gave it.
pub struct Listed {
    saved: Vec<SavedSession>,
    read: bool,
    bin: Option<Vec<Binned>>,
    pins: Vec<String>,
    mutes: Vec<String>,
    places: Places,
    deploys: bool,
}

// A chat by name, for the palette.
pub struct ChatName {
    // The live chat's id, or the session of a closed one.
    pub id: String,
    pub title: String,
    pub project: String,
    pub open: bool,
    // The id it is saved under.
    pub session: String,
    pub state: Option<RowState>,
    pub at: f64,
}

impl ChatName {
    // What `Shell::run_command` opens it by.
    pub fn command(&self) -> String {
        format!("{}:{}", if self.open { "chat" } else { "saved" }, self.id)
    }
}

// What the sidebar shows of the open chat: its id, folder, and whether it is here and the stream is up.
#[derive(Debug, Default, PartialEq)]
struct Now(String, Option<String>, bool, bool);

impl Now {
    fn of(store: &Store) -> Self {
        let chats = &store.chats;
        Self(
            chats.session.id.clone(),
            chats.session.cwd.clone(),
            chats.settled,
            store.linked,
        )
    }
}

pub fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("up", SelectPrev, Some(CONTEXT)),
        KeyBinding::new("down", SelectNext, Some(CONTEXT)),
        KeyBinding::new("enter", OpenSelected, Some(CONTEXT)),
    ]);
}

fn now() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0.0, |d| d.as_millis() as f64)
}

// What the saved list shows of a live chat: its session, its title and whether it runs.
type Saved = (Option<String>, String, bool);

fn saved_as(live: &[LiveChat]) -> Vec<Saved> {
    live.iter()
        .map(|c| (c.session_id.clone(), c.title.clone(), c.running))
        .collect()
}

fn live_of<'a>(live: &[(&str, &'a LiveChat)], session: &str) -> Option<&'a LiveChat> {
    live.iter().find(|(row, _)| *row == session).map(|(_, l)| *l)
}

// A new chat that waits for its account has no session yet, so it is listed by its own id until it goes.
fn not_begun(l: &LiveChat) -> bool {
    l.session_id.is_none() && l.first_session.is_none() && l.waits.is_some()
}

fn new_waiting(live: &[LiveChat]) -> Vec<SavedSession> {
    let new = live.iter().filter(|l| !l.archived && not_begun(l));
    new.map(|l| SavedSession {
        session_id: l.id.clone(),
        title: l.title.clone(),
        cwd: l.cwd.clone(),
        last_modified: l.last_active as f64,
        ..Default::default()
    })
    .collect()
}

// Each live chat with the listed session it belongs to. An archived one that is open to read stands in no list.
fn live_rows<'a>(saved: &'a [SavedSession], live: &'a [LiveChat]) -> Vec<(&'a str, &'a LiveChat)> {
    live.iter()
        .filter(|l| !l.archived)
        .filter_map(|l| {
            let listed = |id: &&str| saved.iter().any(|s| s.session_id == **id);
            let now = l.session_id.as_deref();
            // A session just cleared is not saved yet; the chat's first one is.
            let id = now.filter(listed).or(l.first_session.as_deref()).or(now);
            let id = id.or_else(|| not_begun(l).then_some(l.id.as_str()))?;
            Some((projects::root(saved, id), l))
        })
        .collect()
}

// The icon of the Explorer or Source control was clicked, also when it shows already: its list takes the keys.
pub struct ListClicked(pub Page);

// The icon of the page that shows was clicked: it closes its open item.
pub struct ClickedAgain;

impl EventEmitter<ClickedAgain> for Sidebar {}

impl EventEmitter<ListClicked> for Sidebar {}

// A new chat was started, so its box takes the keys.
pub struct Started;

impl EventEmitter<Started> for Sidebar {}

impl Sidebar {
    pub fn new(store: Entity<Store>, cx: &mut Context<Self>) -> Self {
        let poll = wake::reads(Scope::Window, cx, |s, cx| s.load_saved(cx));
        let minute = wake::every(Duration::from_secs(60), Scope::Window, cx, |s, cx| s.see_ages(cx));
        let sessions = Scope::Sidebar;
        let read_places = wake::reads(sessions, cx, |s, cx| s.load_places(cx));
        Self {
            _subs: [
                cx.subscribe(&store, |s, store, changed: &Changed, cx| {
                    // The chat asked for is open now, or did not open and the last one stays.
                    if store.read(cx).chats.settled {
                        s.opened = None;
                    }
                    let live = saved_as(&store.read(cx).chats.live);
                    if s.live != live {
                        s.live = live;
                        s.poll.update(cx, |p, cx| p.due(cx));
                    }
                    if changed.live {
                        s.new = new_waiting(&store.read(cx).chats.live);
                        let folders = store.read(cx).chats.live.iter().map(|l| l.cwd.clone()).collect();
                        if s.folders != folders {
                            s.folders = folders;
                            s.read_places.update(cx, Reads::due);
                        }
                    }
                    let now = Now::of(store.read(cx));
                    // Marks that changed while the stream was down did not arrive.
                    if now.3 && !s.now.3 {
                        s.poll.update(cx, |p, cx| p.due(cx));
                        s.read_places.update(cx, Reads::due);
                    }
                    if changed.live || s.now != now {
                        s.now = now;
                        cx.notify();
                    }
                }),
                cx.subscribe(&store, |s, _, m: &Marked, cx| {
                    s.edits += 1;
                    if let Some(c) = s.saved.iter_mut().find(|c| c.session_id == m.row) {
                        (c.unseen, c.failed) = (m.unseen, m.failed);
                        cx.notify();
                    }
                }),
                cx.subscribe(&store, |s, _, k: &Kept, cx| {
                    s.edits += 1;
                    s.keep_lists(Some(k.pins.clone()), Some(k.mutes.clone()), cx);
                }),
                cx.subscribe(&store, |s, _, back: &Restored, cx| {
                    s.unlist(Some(std::slice::from_ref(&back.0)));
                    s.edited(cx);
                }),
                cx.subscribe(&store, |s, _, stale: &Stale, cx| {
                    if *stale == Stale::Saved {
                        s.poll.update(cx, Reads::due);
                    }
                }),
                cx.subscribe(&store, |s, _, _: &ToAllChats, cx| s.open_page(Page::AllChats, cx)),
            ],
            poll,
            _minute: minute,
            live: Vec::new(),
            now: Now::default(),
            ages: Vec::new(),
            edits: 0,
            renaming: None,
            note: None,
            walk: Vec::new(),
            store,
            focus: cx.focus_handle(),
            page: Page::Chat,
            shown: true,
            wide: px(Prefs::of(cx).sidebar_width),
            mordin_folded: Prefs::of(cx).mordin_folded,
            sessions_folded: Prefs::of(cx).sessions_folded,
            counts: BTreeMap::new(),
            settings: None,
            update: None,
            places: Places::default(),
            read_places,
            folders: BTreeSet::new(),
            deploys: false,
            bin: None,
            bin_failed: false,
            opened: None,
            saved: Vec::new(),
            new: Vec::new(),
            read: false,
            failed: false,
            folds: Prefs::of(cx).folds.clone(),
            project: String::new(),
            pins: Vec::new(),
            mutes: Vec::new(),
            unfolded: Vec::new(),
            cursor: None,
            reveal: Rc::default(),
            scroll: ScrollHandle::new(),
        }
    }

    // Takes the list out: this window is about to close.
    pub fn leave(&mut self) -> Listed {
        Listed {
            saved: std::mem::take(&mut self.saved),
            read: self.read,
            bin: self.bin.take(),
            pins: std::mem::take(&mut self.pins),
            mutes: std::mem::take(&mut self.mutes),
            places: std::mem::take(&mut self.places),
            deploys: self.deploys,
        }
    }

    // Shows it until the Mac answers.
    pub fn bring_back(&mut self, was: Listed, cx: &mut Context<Self>) {
        (self.saved, self.read, self.bin) = (was.saved, was.read, was.bin);
        (self.pins, self.mutes, self.places) = (was.pins, was.mutes, was.places);
        self.deploys = was.deploys;
        cx.notify();
    }

    pub(crate) fn load_saved(&self, cx: &mut Context<Self>) {
        let (api, edits) = (self.store.read(cx).api(), self.edits);
        cx.spawn(async move |this, cx| {
            let (saved, bin, pins, mutes) = cx
                .background_spawn(async move { (api.saved_sessions(), api.bin(), api.pins(), api.mutes()) })
                .await;
            let _ = this.update(cx, |s, cx| {
                if s.edits != edits {
                    return s.poll.update(cx, |p, cx| p.due(cx));
                }
                if s.failed != saved.is_err() {
                    s.failed = saved.is_err();
                    cx.notify();
                }
                if let Ok(v) = saved
                    && (s.saved != v || !s.read)
                {
                    (s.saved, s.read) = (v, true);
                    cx.notify();
                }
                s.keep_lists(pins, mutes, cx);
                if s.bin_failed != bin.is_err() {
                    s.bin_failed = bin.is_err();
                    cx.notify();
                }
                if let Some(bin) = bin.ok().filter(|b| s.bin.as_ref() != Some(b)) {
                    s.bin = Some(bin);
                    cx.notify();
                }
                s.see_ages(cx);
            });
        })
        .detach();
    }

    fn see_ages(&mut self, cx: &mut Context<Self>) {
        let now = now();
        let ages = self
            .saved
            .iter()
            .map(|c| projects::ago(now - c.last_modified))
            .collect();
        if self.ages != ages {
            self.ages = ages;
            cx.notify();
        }
    }

    // A menu with the branches and worktrees opens, and shows them as they are now once they are read.
    fn opens_places(&mut self, cx: &mut Context<Self>) {
        self.read_places.update(cx, Reads::due);
    }

    // The pins and mutes the server holds, by the row they are on. Without an answer they stay as they were.
    fn keep_lists(&mut self, pins: Option<Vec<String>>, mutes: Option<Vec<String>>, cx: &mut Context<Self>) {
        let rows = |ids: Vec<String>| -> Vec<String> {
            ids.iter()
                .map(|id| projects::root(&self.saved, id).to_owned())
                .collect()
        };
        let (pins, mutes) = (pins.map(rows), mutes.map(rows));
        if let Some(pins) = pins.filter(|p| self.pins != *p) {
            self.pins = pins;
            cx.notify();
        }
        if let Some(mutes) = mutes.filter(|m| self.mutes != *m) {
            self.mutes = mutes;
            cx.notify();
        }
    }

    fn load_places(&self, cx: &mut Context<Self>) {
        let api = self.store.read(cx).api();
        cx.spawn(async move |this, cx| {
            let got = cx.background_spawn(async move {
                let repos = api.repos().ok()?;
                let settings = api.settings().ok()?;
                let places = Places {
                    repos,
                    trees: api.worktrees(),
                    root: settings.personal_root.unwrap_or_default(),
                };
                Some((places, settings.deploy))
            });
            let got = got.await;
            let _ = this.update(cx, |s, cx| {
                // Without an answer the projects stay as they were.
                if let Some((places, deploys)) = got.filter(|(p, d)| s.places != *p || s.deploys != *d) {
                    (s.places, s.deploys) = (places, deploys);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    // The saved chats as if the server had just answered them.
    #[cfg(test)]
    pub fn answer(&mut self, saved: Vec<SavedSession>, cx: &mut Context<Self>) {
        (self.saved, self.read) = (saved, true);
        cx.notify();
    }

    // The chat the main area shows or is about to show.
    pub fn selected<'a>(&'a self, cx: &'a App) -> Option<&'a str> {
        if self.store.read(cx).fresh().is_some() {
            return None;
        }
        self.opened
            .as_deref()
            .or_else(|| Some(self.store.read(cx).chat_id()).filter(|id| !id.is_empty()))
    }

    pub fn open_chat(&mut self, id: &str, cx: &mut Context<Self>) {
        self.walk.clear();
        self.page = Page::Chat;
        if self.selected(cx) != Some(id) {
            self.opened = Some(id.to_owned());
            self.store.update(cx, |s, cx| s.open(id, cx));
        } else {
            self.store.update(cx, |s, cx| {
                s.from_all = false;
                s.look(cx);
            });
        }
        cx.notify();
    }

    fn live_rows<'a>(&'a self, cx: &'a App) -> Vec<(&'a str, &'a LiveChat)> {
        live_rows(&self.saved, &self.store.read(cx).chats.live)
    }

    // The open and saved chats that need you, failed, finished or run, in the order of `rules::needs_you`.
    pub fn needs_you<'a>(&'a self, cx: &'a App) -> Vec<(NeedsRow<'a>, RowState)> {
        let live = self.live_rows(cx);
        let saved = self.saved.iter().filter(|s| s.parent_id.is_none());
        let saved = saved.map(|s| NeedsRow::saved(s, live_of(&live, &s.session_id)));
        let unsaved = |row: &str| !self.saved.iter().any(|s| s.session_id == row);
        let new = live.iter().filter(|(row, _)| unsaved(row));
        rules::needs_you(saved.chain(new.map(|(row, c)| NeedsRow::new(row, c))))
    }

    pub fn bridge_state(&self, cx: &App) -> Value {
        let live = self.live_rows(cx);
        let rows = self.saved.iter().map(|s| {
            let mark = Mark::of(Some(s), live_of(&live, &s.session_id));
            json!({ "id": s.session_id, "title": s.title, "state": mark.state.map(RowState::name), "unseen": mark.unseen })
        });
        let needs = self.needs_you(cx).into_iter().map(|(r, s)| json!([r.id, s.name()]));
        json!({
            "saved": rows.collect::<Vec<_>>(),
            "needsYou": needs.collect::<Vec<_>>(),
            "renaming": self.renaming.as_ref().map(|r| r.text(cx)),
            "note": self.note.as_ref().map(|n| &n.text),
            "walk": self.walk,
        })
    }

    // A saved chat: its live chat when one is open, else the server opens it.
    pub fn open_saved(&mut self, session: &str, cx: &mut Context<Self>) {
        let live = self.live_rows(cx).into_iter().find(|(row, _)| *row == session);
        match live.map(|(_, c)| c.id.clone()) {
            Some(id) => self.open_chat(&id, cx),
            None => {
                self.walk.clear();
                self.page = Page::Chat;
                self.store.update(cx, |s, cx| s.open_saved(session, cx));
                cx.notify();
            }
        }
    }

    // The page of a new chat in a folder.
    pub fn new_in(&mut self, cwd: &str, cx: &mut Context<Self>) {
        self.walk.clear();
        self.page = Page::Chat;
        self.opened = None;
        self.store.update(cx, |s, cx| s.new_in(cwd, cx));
        cx.emit(Started);
        cx.notify();
    }

    // The same beside the page that shows.
    pub fn new_beside(&mut self, cx: &mut Context<Self>) {
        let cwd = self.store.read(cx).box_session().cwd.clone().unwrap_or_default();
        self.opened = None;
        self.store.update(cx, |s, cx| s.new_in(&cwd, cx));
        cx.notify();
    }

    // A new chat in the open chat's folder.
    pub fn new_here(&mut self, cx: &mut Context<Self>) {
        let cwd = self.store.read(cx).box_session().cwd.clone().unwrap_or_default();
        self.new_in(&cwd, cx);
    }

    // Opens the next chat that needs you, failed or finished.
    pub fn open_next(&mut self, cx: &mut Context<Self>) {
        let mut walk = std::mem::take(&mut self.walk);
        if walk.is_empty() && self.page == Page::Chat {
            walk.extend(self.viewing(cx));
        }
        let rows = self.needs_you(cx);
        let calls = rows
            .iter()
            .filter(|(_, state)| !matches!(state, RowState::Running | RowState::Later));
        let order: Vec<&str> = calls.map(|(r, _)| r.row).collect();
        if let Some(id) = rules::next_need(&order, &mut walk).map(str::to_owned) {
            self.open_saved(&id, cx);
        }
        self.walk = walk;
    }

    // The name and folder of each project with chats, without the open chat's.
    pub fn other_projects(&self, cx: &App) -> Vec<(String, String)> {
        let here = self.store.read(cx).box_session().cwd.as_deref();
        let saved: Vec<&SavedSession> = self.saved.iter().collect();
        projects::groups(&saved, |cwd| self.places.home(cwd), Stand::saved)
            .into_iter()
            .filter(|g| Some(g.cwd) != here)
            .map(|g| (g.name.to_owned(), g.cwd.to_owned()))
            .collect()
    }

    pub fn api(&self, cx: &App) -> Api {
        self.store.read(cx).api()
    }

    // Every open chat, then the saved ones that are closed.
    pub fn chat_names(&self, cx: &App) -> Vec<ChatName> {
        let live = self.live_rows(cx);
        let session = |id: &str| {
            live.iter()
                .find(|(_, l)| l.id == id)
                .map_or(id, |(row, _)| row)
                .to_owned()
        };
        let name = |id: &str, title: &str, cwd: &str, chat: Option<&LiveChat>, at: f64| ChatName {
            id: id.to_owned(),
            title: if title.is_empty() { "New session" } else { title }.to_owned(),
            project: cwd.trim_end_matches('/').rsplit('/').next().unwrap_or("").to_owned(),
            open: chat.is_some(),
            session: session(id),
            state: chat.and_then(row_state),
            at,
        };
        let closed = self.saved.iter().filter(|s| live_of(&live, &s.session_id).is_none());
        let open = self.store.read(cx).chats.rows();
        open.map(|c| name(&c.id, &c.title, &c.cwd, Some(c), c.last_active as f64))
            .chain(closed.map(|s| name(&s.session_id, &s.title, &s.cwd, None, s.last_modified)))
            .collect()
    }

    pub fn open_page(&mut self, page: Page, cx: &mut Context<Self>) {
        self.walk.clear();
        self.page = page;
        if page == Page::AllChats {
            self.poll.update(cx, |p, cx| p.due(cx));
        }
        cx.notify();
    }

    // In a window of that width.
    pub fn width(&self, window: Pixels) -> Pixels {
        if self.shown { list_w(self.wide, window) } else { px(0.) }
    }

    // Its edge was dragged to `x`.
    pub fn widen(&mut self, x: Pixels, cx: &mut Context<Self>) {
        let wide = x.max(LEAST_W).min(MOST_W);
        if self.wide != wide {
            self.wide = wide;
            cx.notify();
        }
    }

    pub fn toggle(&mut self, cx: &mut Context<Self>) {
        self.shown = !self.shown;
        cx.notify();
    }

    // Whether a chat another one started shows under it while folded.
    fn calls(&self, id: &str, live: &[(&str, &LiveChat)]) -> bool {
        let saved = self.saved.iter().find(|s| s.session_id == id);
        Mark::of(saved, live_of(live, id)).calls().is_some()
    }

    // The saved id of the chat the main area shows.
    fn viewing(&self, cx: &App) -> Option<String> {
        let open = self.selected(cx)?;
        let row = self.live_rows(cx).into_iter().find(|(_, l)| l.id == open);
        row.map(|(id, _)| id.to_owned())
    }

    // Up and Down move a cursor over the pages and the sessions, and Enter opens: opening each session passed would start
    // an agent for it.
    fn select(&mut self, delta: i32, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(settings) = self.settings.clone().filter(|_| self.page.in_settings()) {
            let page = self.page;
            return settings.update(cx, |s, cx| s.step(page, delta, window, cx));
        }
        let now = now();
        let live = self.live_rows(cx);
        let mordin = nav::MORDIN.iter().filter(|_| !self.mordin_folded);
        let mut keys: Vec<String> = nav::TOP
            .iter()
            .chain(mordin)
            .map(|(_, page)| format!("page-{}", page.name()))
            .collect();
        if !self.sessions_folded {
            keys.extend(projects::listed(
                &self.folders_shown(&live),
                |g| self.group_open(g, now, cx),
                &self.unfolded,
                |id| self.calls(id, &live),
            ));
        }
        let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
        let held = self.cursor.clone().filter(|c| keys.contains(&c.as_str()));
        let page = format!("page-{}", self.page.name());
        let current = held.or_else(|| {
            if self.page == Page::Chat {
                self.viewing(cx)
            } else {
                Some(page)
            }
        });
        self.cursor = step(&keys, current.as_deref(), delta).map(str::to_owned);
        self.reveal.set(true);
        cx.notify();
    }

    fn open_cursor(&mut self, cx: &mut Context<Self>) {
        let Some(at) = self.cursor.clone() else {
            return;
        };
        match at.strip_prefix("page-").and_then(Page::named) {
            Some(page) => self.go(page, cx),
            None => self.open_saved(&at, cx),
        }
    }
}

impl Render for Sidebar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        frames::drew("sidebar", cx);
        let c = Theme::of(cx).c;
        let focused = self.focus.is_focused(window);
        let store = self.store.read(cx);
        // The chat the store shows settles the selection once its init is in.
        if store.chats.settled && self.opened.as_deref() == Some(store.chat_id()) {
            self.opened = None;
        }
        let list_w = list_w(self.wide, window.viewport_size().width);
        let settings = self.settings.clone().filter(|_| self.page.in_settings());
        let panel = self.shown.then(|| {
            if let Some(settings) = settings {
                let page = self.page;
                let list = settings.update(cx, |s, cx| s.side(page, cx));
                return div().w(list_w).h_full().child(list);
            }
            div()
                .flex()
                .flex_col()
                .w(list_w)
                .h_full()
                .child(self.name_row(&c, cx))
                .child(
                    div()
                        .relative()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_h_0()
                        .child(
                            div()
                                .id("sidebar-rows")
                                .flex_1()
                                .overflow_y_scroll()
                                .restrict_scroll_to_axis()
                                .track_scroll(&self.scroll)
                                .pb(tokens::SPACE_8)
                                .child(self.list_view(focused, cx)),
                        )
                        .children(self.note_el(&c, cx)),
                )
                .child(self.foot(&c, cx))
        });
        div()
            .id("sidebar")
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(|s, _: &SelectPrev, window, cx| s.select(-1, window, cx)))
            .on_action(cx.listener(|s, _: &SelectNext, window, cx| s.select(1, window, cx)))
            .on_action(cx.listener(|s, _: &OpenSelected, _, cx| {
                s.open_cursor(cx);
                // The shell hands the keys to the chat.
                cx.propagate();
            }))
            .flex()
            .h_full()
            .children(panel)
            .children(self.rename_el(cx))
    }
}
