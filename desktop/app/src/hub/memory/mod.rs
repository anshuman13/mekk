// The Memory page: at the left what waits for you, what every session is told and the folders with their own rules
// (`view.rs`), and beside it the one that is chosen (`one.rs`), or a folder with its rule and memory files (`folder.rs`).
// What is written goes through a window (`write.rs`). In the list ↑ and ↓ go through the rows, and A and R answer the
// suggestion that shows. The last edit can be undone.
pub mod ask;
mod folder;
pub mod groups;
pub mod marks;
mod one;
pub mod rules;
#[cfg(test)]
mod tests;
mod view;
mod write;

use std::rc::Rc;

use gpui_kit::component::input::{InputEvent, InputState, TextareaState};
use gpui_kit::prelude::*;
use gpui_kit::*;
use hubstore::sync::{Row, text};
use serde_json::{Value, json};

use super::Hub;
use super::long::LongList;
use super::memo::Memo;
use super::rows::key;
use super::undo::{Change, Note};
use super::wiki::rules::{next_claim, reject_changes, step_claim};
use crate::held::Field;
use crate::page_text::{self, PageText};
use crate::shell::history::{PageScroll, Spot};
use crate::theme::Rest;
use crate::theme::kit;
use crate::time::now_ms;
use ask::{Ask, approved, asks};
use folder::{Done, FolderPage};
use groups::{Folder, Groups, memory_groups};
use write::{Failed, Form};

actions!(memory, [Back, NextRow, PrevRow, OpenRow, Approve, Reject]);

const CONTEXT: &str = "Memory";
const ROWS_ONLY: &str = "Memory && !Input";

pub fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("escape", Back, Some(CONTEXT)),
        KeyBinding::new("down", NextRow, Some(CONTEXT)),
        KeyBinding::new("up", PrevRow, Some(CONTEXT)),
        KeyBinding::new("enter", OpenRow, Some(ROWS_ONLY)),
        KeyBinding::new("a", Approve, Some(ROWS_ONLY)),
        KeyBinding::new("r", Reject, Some(ROWS_ONLY)),
    ]);
    folder::init(cx);
}

// Opens the chat a memory came from, by its session id.
pub struct OpenSession(pub String);

#[derive(Default)]
struct Folders {
    list: Vec<Folder>,
    // Counts the reads, for what is computed from the list.
    rev: u64,
    loaded: bool,
    busy: bool,
    error: Option<String>,
}

// What the list shows.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum Filter {
    #[default]
    All,
    Work,
    Personal,
    Forgotten,
}

impl Filter {
    fn profile(self) -> Option<&'static str> {
        match self {
            Self::Work => Some("work"),
            Self::Personal => Some("personal"),
            _ => None,
        }
    }
}

// What was answered just now, which stands beside the list until Next.
#[derive(Clone)]
struct Answered {
    // The key of its row.
    id: String,
    title: String,
    said: &'static str,
    yes: bool,
}

type Waits = ((u64, i64), Option<&'static str>);
type Shown = ((u64, i64), u64, Option<&'static str>, String);

pub struct Memory {
    hub: Entity<Hub>,
    pub focus: FocusHandle,
    // How wide the page is.
    pub room: Pixels,
    search: Entity<InputState>,
    // The search shows over the list.
    finding: bool,
    form: Option<Form>,
    // The words of a new memory, or other words for one, and for a new one which sessions are told it.
    words: Field<TextareaState>,
    side: &'static str,
    folder_to: Option<String>,
    menu: Option<&'static str>,
    // Why they were not saved.
    failed: Option<Failed>,
    // Save asked the hub whether it answers, and writes them once it does.
    saving: bool,
    note: Note,
    waits: Memo<Waits, Vec<Ask>>,
    // The row that shows beside the list, by its key. Without one it is the first.
    at: Option<String>,
    answered: Option<Answered>,
    // The memory Forget asks about.
    forgetting: Option<Row>,
    // The one after an answer came up just now.
    rest: Rest,
    filter: Filter,
    folded: std::collections::HashSet<&'static str>,
    scroll: PageScroll,
    list: LongList,
    groups: Memo<Shown, Groups>,
    folders: Folders,
    folder: Entity<FolderPage>,
    _subs: Vec<Subscription>,
}

impl EventEmitter<OpenSession> for Memory {}

impl Memory {
    pub fn new(hub: Entity<Hub>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search memories and folders"));
        let words = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(4, 10)
                .placeholder("Such as: the shop is closed on Sundays")
        });
        let folder = cx.new(|cx| FolderPage::new(hub.clone(), window, cx));
        let subs = vec![
            cx.observe_in(&hub, window, |m, _, window, cx| {
                m.follow_words(window, cx);
                m.save_answered(window, cx);
                cx.notify();
            }),
            cx.subscribe(&search, |m, _, ev: &InputEvent, cx| {
                if let InputEvent::Change = ev {
                    (m.at, m.answered) = (None, None);
                    m.list.top();
                    cx.notify();
                }
            }),
            cx.subscribe_in(&words, window, |m, _, ev: &InputEvent, window, cx| match ev {
                InputEvent::PressEnter { secondary: true, .. } => m.save_words(window, cx),
                InputEvent::Blur => m.words.stash(cx),
                InputEvent::Change => {
                    // The failure was about the words before.
                    m.failed = m.failed.take().filter(|f| *f == Failed::Away);
                    if m.failed.is_some() {
                        m.words.stash(cx);
                    }
                    cx.notify();
                }
                _ => {}
            }),
            cx.observe(&folder, |_, _, cx| cx.notify()),
            cx.subscribe_in(&folder, window, |m, _, done: &Done, window, cx| match done {
                Done::Left => {
                    m.focus.focus(window, cx);
                    cx.notify();
                }
                Done::Wrote => m.load(cx),
                Done::Rule => m.start(Form::New, window, cx),
            }),
        ];
        Self {
            hub,
            focus: cx.focus_handle(),
            room: px(1200.),
            search,
            finding: false,
            form: None,
            words: Field::new(words),
            side: "work",
            folder_to: None,
            menu: None,
            failed: None,
            saving: false,
            note: Note::default(),
            waits: Memo::default(),
            at: None,
            answered: None,
            forgetting: None,
            rest: Rest::default(),
            filter: Filter::All,
            folded: std::collections::HashSet::new(),
            scroll: PageScroll::default(),
            list: LongList::default(),
            groups: Memo::default(),
            folders: Folders::default(),
            folder,
            _subs: subs,
        }
    }

    // Reads the folders with rule or memory files; what is shown stays until they are here.
    pub fn load(&mut self, cx: &mut Context<Self>) {
        if self.folders.busy {
            return;
        }
        self.folders.busy = true;
        let api = self.hub.read(cx).api();
        cx.spawn(async move |this, cx| {
            let got = cx.background_spawn(async move { api.memory_folders() }).await;
            let _ = this.update(cx, |m, cx| {
                let f = &mut m.folders;
                f.busy = false;
                match got {
                    Ok(list) => {
                        f.error = None;
                        f.loaded = true;
                        if f.list != list {
                            f.list = list;
                            f.rev += 1;
                        }
                    }
                    Err(e) => f.error = Some(format!("Could not load the project folders: {e}")),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    // The page takes the keys.
    pub fn show(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.load(cx);
        self.focus.focus(window, cx);
    }

    pub fn takes_keys(&self) -> FocusHandle {
        self.focus.clone()
    }

    // Shows one memory: found by a search, or linked from elsewhere.
    pub fn open(&mut self, k: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.close_form(cx);
        self.filter = Filter::All;
        if let Some(f) = self.fact(k, cx) {
            if text(&f, "state") == "retired" {
                self.filter = Filter::Forgotten;
            }
            self.choose(Some(k.to_owned()), cx);
        }
        self.focus.focus(window, cx);
        cx.notify();
    }

    // Shows a row beside the list.
    pub fn choose(&mut self, to: Option<String>, cx: &mut Context<Self>) {
        self.stash(cx);
        self.answered = None;
        self.at = to;
        self.list.ask();
        self.follow_folder(cx);
        cx.notify();
    }

    // The folder page has the files of the folder that shows.
    fn follow_folder(&mut self, cx: &mut Context<Self>) {
        let path = self
            .shows(cx)
            .and_then(|k| k.strip_prefix("folder:").map(str::to_owned));
        self.folder.update(cx, |f, cx| match path {
            Some(path) if f.path() != path => f.open(&path, cx),
            Some(_) => {}
            None if f.is_open() => f.close(cx),
            None => {}
        });
    }

    // The row that shows: the chosen one, else the first.
    fn shows(&self, cx: &App) -> Option<String> {
        let order = self.order(cx);
        let at = self
            .at
            .as_ref()
            .filter(|k| order.contains(k) || self.fact(k, cx).is_some());
        at.or(order.first()).cloned()
    }

    // The search over the list, with the keys.
    pub fn find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.finding = true;
        self.search.update(cx, |i, cx| i.focus(window, cx));
        cx.notify();
    }

    fn close_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.finding = false;
        self.search.update(cx, |i, cx| i.set_value("", window, cx));
        self.focus.focus(window, cx);
        cx.notify();
    }

    // Keeps what is typed in the open fields, for when they are left and when the app quits.
    pub fn stash(&self, cx: &mut App) {
        self.words.stash(cx);
        self.folder.update(cx, |f, cx| f.stash(cx));
    }

    fn facts<'a>(&self, cx: &'a App) -> &'a [Row] {
        self.hub.read(cx).rows("facts")
    }

    fn fact(&self, k: &str, cx: &App) -> Option<Row> {
        self.facts(cx).iter().find(|f| key(f) == k).cloned()
    }

    fn query(&self, cx: &App) -> String {
        self.search.read(cx).value().trim().to_string()
    }

    fn away(&self, cx: &App) -> bool {
        self.hub.read(cx).unsynced.is_some()
    }

    fn asks(&self, cx: &App) -> Rc<Vec<Ask>> {
        let only = self.filter.profile();
        self.waits.get((self.hub.read(cx).stamp(), only), || {
            let mine = |f: &&Row| only.is_none_or(|p| text(f, "profile") == p);
            let facts: Vec<Row> = self.facts(cx).iter().filter(mine).cloned().collect();
            asks(&facts, now_ms())
        })
    }

    fn shown(&self, cx: &App) -> Rc<Groups> {
        let q = self.query(cx);
        let only = self.filter.profile();
        let k = (self.hub.read(cx).stamp(), self.folders.rev, only, q.clone());
        self.groups.get(k, || {
            let mine = |f: &&Row| only.is_none_or(|p| text(f, "profile") == p);
            let facts: Vec<Row> = self.facts(cx).iter().filter(mine).cloned().collect();
            memory_groups(&facts, &self.folders.list, &q)
        })
    }

    // Changes a memory and says so in the note, whose Undo takes the changes back.
    fn answer(&mut self, changes: Vec<Change>, said: &str, cx: &mut Context<Self>) {
        self.hub.update(cx, |h, cx| h.apply(&changes, cx));
        self.note.say(said, changes);
        self.answered = None;
        cx.notify();
    }

    // Answers what waits. It says so in its place, and the next one follows.
    fn settle_ask(
        &mut self,
        ask: &Ask,
        changes: Vec<Change>,
        (said, yes): (&'static str, bool),
        cx: &mut Context<Self>,
    ) {
        if self.away(cx) || self.rest.now(cx) {
            return;
        }
        self.rest.start(cx);
        let id = ask.id();
        let order: Vec<String> = self.asks(cx).iter().map(Ask::id).collect();
        let next = next_claim(&order, &id, std::slice::from_ref(&id));
        let title = match ask {
            Ask::Suggested { fact, .. } | Ask::Old { fact, .. } => text(fact, "text").to_owned(),
            Ask::Disagree { .. } => one::TWO.to_owned(),
        };
        self.answer(changes, said, cx);
        self.answered = Some(Answered { id, title, said, yes });
        self.at = next;
        self.list.ask();
    }

    fn decide(&mut self, ask: &Ask, yes: bool, cx: &mut Context<Self>) {
        let Ask::Suggested { fact, .. } = ask else { return };
        let (facts, now) = (self.facts(cx), now_ms());
        let (changes, said) = if yes {
            (approved(fact, None, facts, now), "Every new session is told this")
        } else {
            let one = std::slice::from_ref(fact);
            (reject_changes(one, &[], facts, None, now), "Not remembered")
        };
        self.settle_ask(ask, changes, (said, yes), cx);
    }

    fn next(&mut self, cx: &mut Context<Self>) {
        self.answered = None;
        self.note.clear();
        self.follow_folder(cx);
        cx.notify();
    }

    // Over an answer a key only goes on, so nothing is decided that was not seen.
    fn decide_key(&mut self, yes: bool, cx: &mut Context<Self>) {
        if self.answered.is_some() {
            return self.next(cx);
        }
        let shows = self.shows(cx);
        let ask = self.asks(cx).iter().find(|a| Some(a.id()) == shows).cloned();
        match ask {
            Some(ask @ Ask::Suggested { .. }) => self.decide(&ask, yes, cx),
            _ => cx.propagate(),
        }
    }

    // From the search field ↓ leads to the first row.
    fn step(&mut self, down: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.form.is_some() {
            return cx.propagate();
        }
        let searching = self.search.focus_handle(cx).is_focused(window);
        let from = self.shows(cx).filter(|_| !searching && self.answered.is_none());
        let Some(to) = step_claim(&self.order(cx), from.as_deref(), down) else {
            return cx.propagate();
        };
        self.choose(Some(to), cx);
        self.focus.focus(window, cx);
    }

    // Enter: the next one after an answer, else the words of the memory that shows.
    fn open_key(&mut self, _: &OpenRow, window: &mut Window, cx: &mut Context<Self>) {
        if self.answered.is_some() {
            return self.next(cx);
        }
        let shows = self.shows(cx);
        let k = shows.map(|k| k.trim_start_matches("old:").to_owned());
        match k.filter(|k| self.fact(k, cx).is_some_and(|f| text(&f, "state") != "retired")) {
            Some(k) => self.start(Form::Words(k), window, cx),
            None => cx.propagate(),
        }
    }

    fn close_note(&mut self, undo: bool, cx: &mut Context<Self>) {
        let back = self.answered.take().filter(|_| undo);
        self.note.close(undo, &self.hub, cx);
        if let Some(back) = back {
            self.at = Some(back.id);
            self.list.ask();
        }
        cx.notify();
    }

    // What the shown Undo does, for ⌘Z; an open folder has its own.
    pub fn undo_last(&mut self, cx: &mut Context<Self>) {
        if self.note.can_undo() {
            self.close_note(true, cx);
        } else if self.folder.read(cx).is_open() {
            self.folder.update(cx, |f, cx| f.undo(cx));
        }
    }

    // Escape gives up what is typed, then closes the search.
    fn escape(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.form.is_some() {
            self.words.clear(window, cx);
            self.close_form(cx);
        } else if self.forgetting.take().is_none() && self.finding {
            return self.close_search(window, cx);
        }
        self.focus.focus(window, cx);
        cx.notify();
    }

    // What shows, for Back and Forward.
    pub fn place(&self, _: &App) -> Spot {
        match &self.at {
            Some(k) => Spot::new(&["at", k], self.list.at()),
            None => Spot::new(&[], self.list.at()),
        }
    }

    // Shows that again; false when it is gone.
    pub fn go_to(&mut self, spot: &Spot, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let to = match spot.parts().as_slice() {
            [] => None,
            ["at", k]
                if self.fact(k, cx).is_some() || !self.folders.loaded || self.order(cx).iter().any(|o| o == k) =>
            {
                Some((*k).to_owned())
            }
            _ => return false,
        };
        self.choose(to, cx);
        self.list.put(spot.top);
        self.focus.focus(window, cx);
        true
    }

    // What a chat reads of it.
    pub fn page_text(&self, cx: &App) -> PageText {
        let folder = self.folder.read(cx);
        if folder.is_open() {
            return folder.page_text();
        }
        let g = self.shown(cx);
        let said = |f: &Row| format!("{} ({})", text(f, "text"), page_text::ids(f));
        let mut page = PageText::new("Memory")
            .on(self.filter.profile().unwrap_or_default())
            .fact("Search", self.query(cx));
        if let Some(f) = self.shows(cx).and_then(|k| self.fact(k.trim_start_matches("old:"), cx)) {
            page = page.fact("Selected memory", said(&f));
        }
        page.list("Waits for you", g.waiting.iter().map(said))
            .list("You", g.yours.iter().map(said))
            .list(
                "Projects",
                g.projects
                    .iter()
                    .map(|f| format!("{}: {} files", f.path, f.files.len())),
            )
    }

    pub fn bridge_state(&self, cx: &App) -> Value {
        let g = self.shown(cx);
        let texts = |rows: &[Row]| rows.iter().map(|f| text(f, "text").to_string()).collect::<Vec<_>>();
        json!({
            "asks": self.asks(cx).iter().map(Ask::id).collect::<Vec<_>>(),
            "waiting": texts(&g.waiting),
            "yours": texts(&g.yours),
            "retired": texts(&g.retired),
            "at": self.shows(cx),
            "answered": self.answered.as_ref().map(|a| a.said),
            "form": self.form.as_ref().map(|f| format!("{f:?}")),
            "projects": g.projects.iter().map(|f| json!({ "path": f.path, "files": f.files.len() })).collect::<Vec<_>>(),
            "query": self.query(cx),
            "filter": self.filter.name(),
            "one": self.one_state(cx),
            "words": self.words.text(cx),
            "failed": self.failed_line(),
            "note": self.note.text,
            "undo": self.note.can_undo(),
            "error": self.folders.error,
            "folder": self.folder.read(cx).bridge_state(cx),
        })
    }
}

impl Render for Memory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.follow_folder(cx);
        let page = self.page_el(cx);
        let note = self.answered.is_none().then(|| self.note_el(cx)).flatten();
        div()
            .id("memory")
            .role(Role::Group)
            .aria_label("Memory")
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(|m, _: &NextRow, window, cx| m.step(true, window, cx)))
            .on_action(cx.listener(|m, _: &PrevRow, window, cx| m.step(false, window, cx)))
            .on_action(cx.listener(|m, _: &Approve, _, cx| m.decide_key(true, cx)))
            .on_action(cx.listener(|m, _: &Reject, _, cx| m.decide_key(false, cx)))
            .on_action(cx.listener(Self::open_key))
            .on_action(cx.listener(|m, _: &Back, window, cx| m.escape(window, cx)))
            .on_action(cx.listener(|m, _: &gpui_kit::component::input::Escape, window, cx| m.escape(window, cx)))
            .relative()
            .size_full()
            .child(kit::noted(page, note))
            .children(self.question_el(cx))
            .children(self.form_el(cx))
    }
}
