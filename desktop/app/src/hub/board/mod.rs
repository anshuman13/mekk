// The planning board over the hub copy's card items, after Linear: a list in groups (`list.rs`) or cards in columns
// (`view.rs`), with views, filters and display options over it (`bar.rs`, `looks.rs`) and a bar for what is picked
// (`picked.rs`). A project (`projects.rs`), the search (`find.rs`) and the page of one task open over it. The Projects
// page is the same tasks by project.
pub mod bar;
mod body;
mod display;
pub(crate) mod figure;
mod find;
mod larger;
mod link;
mod list;
mod looks;
mod picked;
pub(crate) mod pictures;
mod projects;
mod projects_view;
mod refine;
pub mod rules;
pub mod sketch;
mod subtasks;
mod task;
mod task_view;
#[cfg(test)]
mod tests;
mod view;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::*;
use hubstore::sync::{Row, new_capture, text};
use serde_json::{Value, json};

use super::Hub;
use super::home::Go;
use super::long::LongList;
use super::memo::Memo;
use super::memory::OpenSession;
use super::rows::deleted;
use super::undo::{Change, Note};
use crate::page_text::PageText;
use crate::shell::history::{Spot, Top};
use crate::sidebar::Page;
use crate::store::{Changed, SketchDrawn, Store};
use crate::theme::tokens;
use crate::time::now_ms;
pub(in crate::hub) use bar::page;
pub use bar::{bar_row, page_head};
use find::Find;
pub use find::SearchAll;
use list::LINE_H;
use looks::{Group, Look};
use picked::Picked;
use pictures::Pictures;
pub use projects::BuildProject;
use projects::Projects;
use refine::Pinned;
use rules::{CARD, COLUMNS, Card, FIRST_COLUMN, Grid, PROJECT, Progress, Project, drop_order, project_label, to_card};
use task::{Seen, TaskEvent, TaskPage};

actions!(
    board,
    [
        Up,
        Down,
        Left,
        Right,
        MoveUp,
        MoveDown,
        MoveLeft,
        MoveRight,
        Open,
        Back,
        FindTask,
        Pick,
        PickAll,
        SetStatus,
        SetProject,
        Delete,
        OpenFilter,
        OpenDisplay,
        DropFilter,
        NewTask
    ]
);

const CONTEXT: &str = "Board";
// The fields of a task are inside the board, so every key but Escape is left to them.
const CARDS_ONLY: &str = "Board && !Input";
const FILE: &str = "gpui-board.json";

const COLUMN_W: Pixels = px(340.);
const COLUMN_GAP: Pixels = tokens::SPACE_8;
// A card with a title of one line and a project, with the gap under it.
const CARD_H: Pixels = px(84.);

// A card on its way to another place.
pub struct CardDrag {
    id: String,
    title: String,
}

// How far the columns are scrolled sideways once column `i` is in view, from `x` in a page `view` wide.
fn column_x(i: usize, x: Pixels, view: Pixels) -> Pixels {
    let left = tokens::SPACE_8 + (COLUMN_W + COLUMN_GAP) * i as f32;
    let right = left + COLUMN_W;
    if left - tokens::SPACE_8 < -x {
        tokens::SPACE_8 - left
    } else if right + tokens::SPACE_8 > view - x {
        view - right - tokens::SPACE_8
    } else {
        x
    }
}

fn bindings() -> Vec<KeyBinding> {
    vec![
        KeyBinding::new("up", Up, Some(CARDS_ONLY)),
        KeyBinding::new("down", Down, Some(CARDS_ONLY)),
        KeyBinding::new("left", Left, Some(CARDS_ONLY)),
        KeyBinding::new("right", Right, Some(CARDS_ONLY)),
        KeyBinding::new("alt-up", MoveUp, Some(CARDS_ONLY)),
        KeyBinding::new("alt-down", MoveDown, Some(CARDS_ONLY)),
        KeyBinding::new("alt-left", MoveLeft, Some(CARDS_ONLY)),
        KeyBinding::new("alt-right", MoveRight, Some(CARDS_ONLY)),
        KeyBinding::new("enter", Open, Some(CARDS_ONLY)),
        KeyBinding::new("/", FindTask, Some(CARDS_ONLY)),
        KeyBinding::new("x", Pick, Some(CARDS_ONLY)),
        KeyBinding::new("cmd-a", PickAll, Some(CARDS_ONLY)),
        KeyBinding::new("s", SetStatus, Some(CARDS_ONLY)),
        KeyBinding::new("shift-p", SetProject, Some(CARDS_ONLY)),
        KeyBinding::new("cmd-backspace", Delete, Some(CARDS_ONLY)),
        KeyBinding::new("f", OpenFilter, Some(CARDS_ONLY)),
        KeyBinding::new("shift-f", DropFilter, Some(CARDS_ONLY)),
        KeyBinding::new("shift-v", OpenDisplay, Some(CARDS_ONLY)),
        KeyBinding::new("c", NewTask, Some(CARDS_ONLY)),
        KeyBinding::new("escape", Back, Some(CONTEXT)),
    ]
}

pub fn init(cx: &mut App) {
    cx.bind_keys(bindings());
    cx.bind_keys(find::bindings());
}

// What the board shows, computed once per change of the rows.
pub struct Shown {
    // The open project, and all of them by name.
    pub project: Option<String>,
    pub projects: Vec<String>,
    // The table of projects, in its order.
    list: Vec<Project>,
    pub cards: Vec<Card>,
    pub columns: Vec<(&'static str, Vec<Card>)>,
    // The same tasks as the list has them, and how many the filters leave out.
    groups: Rc<Vec<Group>>,
    hidden: usize,
    // The subtasks of each task that has any.
    subtasks: HashMap<String, Vec<Card>>,
}

impl Shown {
    // Where a new task goes.
    fn new_in(&self) -> Option<String> {
        self.project.clone().filter(|p| !p.is_empty())
    }

    fn card(&self, id: &str) -> Option<&Card> {
        self.cards.iter().find(|c| c.id == id)
    }

    fn subtasks_of(&self, id: &str) -> &[Card] {
        self.subtasks.get(id).map_or(&[], Vec::as_slice)
    }

    // How far a task is by its subtasks.
    fn under(&self, id: &str) -> Progress {
        Progress::of(self.subtasks_of(id))
    }
}

// The task whose page is open.
struct OpenTask {
    page: Entity<TaskPage>,
    _subs: [Subscription; 2],
}

// Asks the shell to go back to the page that a task was opened from.
pub struct StepBack;

pub struct Board {
    hub: Entity<Hub>,
    pub focus: FocusHandle,
    // The card the keys act on, by id.
    cursor: Option<String>,
    task: Option<OpenTask>,
    // Pages that were left while an image or a change was on its way. The same page shows when its task opens again.
    waiting: Vec<OpenTask>,
    // Kept for the next task.
    pictures: Entity<Pictures>,
    // The notes that were not sent, by task.
    pinned: HashMap<String, Pinned>,
    // A task just made whose page opens as soon as it is read, and what a sketch drawn in it then shows.
    made: Option<(String, Option<String>)>,
    // The open task was a result on this page, which Back leads to.
    visiting: Option<&'static str>,
    list: LongList,
    picked: Picked,
    // The menu that is open over the list.
    opened: Option<bar::Open>,
    find: Find,
    // The page shows and nothing lies over it.
    clear: bool,
    // The columns side by side, and the cards of each.
    scroll: ScrollHandle,
    lists: [LongList; COLUMNS.len()],
    // Where a dragged card would land: the column and the place among its shown cards.
    over: Option<(&'static str, usize)>,
    // The hub's count of reads when the keys moved a card: it is in its new place after the next one.
    moved: Option<u64>,
    // What this Mac remembers, and where it is kept.
    look: Rc<Look>,
    file: PathBuf,
    projects: Projects,
    shown: Memo<(u64, Rc<Look>, Option<String>), Shown>,
    note: Note,
    // The page's width, set by the window.
    pub room: Pixels,
    _subs: [Subscription; 3],
}

impl EventEmitter<OpenSession> for Board {}
impl EventEmitter<Go> for Board {}
impl EventEmitter<StepBack> for Board {}

impl Board {
    pub fn new(
        hub: Entity<Hub>,
        store: &Entity<Store>,
        dir: &Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let rows = cx.observe_in(&hub, window, |b, _, window, cx| {
            b.follow_project(window, cx);
            b.follow_task(window, cx);
            b.open_made(window, cx);
            if b.moved.is_some_and(|rev| rev != b.hub.read(cx).rev) {
                b.moved = None;
                b.show_cursor(cx);
            }
            cx.notify();
        });
        let drawn = cx.subscribe(store, |b, _, ev: &SketchDrawn, cx| {
            if let Some(open) = &b.task {
                let key = (ev.slug.clone(), ev.screen.clone());
                open.page.update(cx, |p, cx| p.heard(&ev.card, key, cx));
            }
        });
        let linked = cx.subscribe(store, |b, store, changed: &Changed, cx| {
            // A build can draw a linked design again.
            if !changed.link && !changed.runs {
                return;
            }
            if let Some(open) = b.task.as_ref().filter(|_| store.read(cx).linked) {
                open.page.update(cx, |p, cx| p.refresh(cx));
            }
            cx.notify();
        });
        let file = dir.join(FILE);
        Self {
            hub,
            focus: cx.focus_handle(),
            cursor: None,
            task: None,
            waiting: Vec::new(),
            pictures: cx.new(|_| Pictures::default()),
            pinned: HashMap::new(),
            made: None,
            visiting: None,
            list: LongList::with_bar(LINE_H),
            picked: Picked::default(),
            opened: None,
            find: Find::new(window, cx),
            clear: false,
            scroll: ScrollHandle::new(),
            lists: COLUMNS.map(|_| LongList::with_bar(CARD_H)),
            over: None,
            moved: None,
            look: Rc::new(Look::read(std::fs::read_to_string(&file).ok().as_deref())),
            file,
            projects: Projects::new(window, cx),
            shown: Memo::default(),
            note: Note::default(),
            room: px(0.),
            _subs: [rows, drawn, linked],
        }
    }

    // How the tasks that show are filtered and grouped: those of the open project, or the Board's own way.
    fn look_now(&self) -> &Rc<Look> {
        if self.projects.open.is_some() {
            &self.projects.look
        } else {
            &self.look
        }
    }

    pub fn shown(&self, cx: &App) -> Rc<Shown> {
        let (look, open) = (self.look_now().clone(), self.projects.open.clone());
        self.shown.get((self.hub.read(cx).rev, look.clone(), open.clone()), || {
            let cards = self.cards(cx);
            let rows: Vec<Row> = self.live(PROJECT, cx).cloned().collect();
            let projects = rules::projects(&cards, &rows);
            let mut subtasks: HashMap<String, Vec<Card>> = HashMap::new();
            for card in &cards {
                if let Some(parent) = &card.parent {
                    subtasks.entry(parent.clone()).or_default().push(card.clone());
                }
            }
            subtasks.values_mut().for_each(|cards| rules::sort_cards(cards));
            let now = now_ms();
            let columns = look.cards(&cards, now);
            Shown {
                list: rules::project_list(&rows, &cards),
                groups: Rc::new(look.groups(&columns, &projects)),
                hidden: look.hidden(&cards, now),
                columns,
                projects,
                project: open,
                cards,
                subtasks,
            }
        })
    }

    // The rows of a kind that are not deleted.
    fn live<'a>(&self, status: &'static str, cx: &'a App) -> impl Iterator<Item = &'a Row> + use<'a> {
        let rows = self.hub.read(cx).rows("items").iter();
        rows.filter(move |r| text(r, "status") == status && !deleted(r))
    }

    fn cards(&self, cx: &App) -> Vec<Card> {
        rules::link_parents(self.live(CARD, cx).map(to_card).collect())
    }

    // The Board itself shows, not a project or the search.
    fn on_board(&self) -> bool {
        !self.projects.on && self.projects.open.is_none() && !self.find.on && self.visiting.is_none()
    }

    fn in_columns(&self) -> bool {
        self.look.columns && self.on_board()
    }

    fn keep_look(&self) {
        let written = serde_json::to_string(&*self.look).map_err(std::io::Error::other);
        if let Err(e) = written.and_then(|text| std::fs::write(&self.file, text)) {
            log::warn!("{} not saved: {e}", self.file.display());
        }
    }

    // Another view starts at its top.
    fn to_start(&self) {
        self.list.top();
        self.lists.iter().for_each(LongList::top);
    }

    // Brings the card the keys act on into view, sideways and in its column.
    fn show_cursor(&self, cx: &App) {
        if self.projects.on || self.projects.open.is_some() {
            return self.projects.ask();
        }
        if !self.look.columns {
            return self.list.ask();
        }
        let shown = self.shown(cx);
        let at = self.cursor.as_deref().and_then(|id| Grid::new(&shown.columns).find(id));
        if let Some((column, _)) = at {
            self.lists[column].ask();
            let lanes = self.lanes(&shown, cx);
            self.show_column(lanes.iter().position(|i| *i == column).unwrap_or_default());
        }
    }

    fn show_column(&self, i: usize) {
        let (at, view) = (self.scroll.offset(), self.scroll.bounds().size.width);
        // Not drawn yet: the page starts at its first column.
        if view > px(0.) {
            self.scroll.set_offset(point(column_x(i, at.x, view), at.y));
        }
    }

    // Edits a card and says so, with an Undo.
    fn run(&mut self, card: &Card, patch: Value, text: String, cx: &mut Context<Self>) {
        let changes = vec![Change::new("items", &card.row, patch)];
        self.hub.update(cx, |h, cx| h.apply(&changes, cx));
        self.note.say(text, changes);
        cx.notify();
    }

    // Moves a card to `index` among the other shown cards of column `to`, and says so with an Undo.
    pub fn move_card(&mut self, card: &Card, to: &'static str, index: usize, cx: &mut Context<Self>) {
        let shown = self.shown(cx);
        let column = shown.columns.iter().filter(|(col, _)| *col == to);
        let others: Vec<Card> = column
            .flat_map(|(_, cards)| cards)
            .filter(|c| c.id != card.id)
            .cloned()
            .collect();
        let order = drop_order(&others, index);
        let moved = to != card.column;
        if !moved && Some(order) == card.board_order {
            return;
        }
        // A subtask keeps its place under its task.
        if card.parent.is_some() {
            if moved {
                self.run(
                    card,
                    moved_patch(card, json!({ "board": to })),
                    rules::moved_text(to),
                    cx,
                );
            }
            return;
        }
        let text = if moved {
            rules::moved_text(to)
        } else {
            format!("Moved within {}", rules::column_label(to))
        };
        self.run(
            card,
            moved_patch(card, json!({ "board": to, "board_order": order })),
            text,
            cx,
        );
    }

    fn drop_card(&mut self, drag: &CardDrag, cx: &mut Context<Self>) {
        let Some((to, at)) = self.over.take() else { return };
        cx.notify();
        let shown = self.shown(cx);
        let Some(card) = shown.cards.iter().find(|c| c.id == drag.id) else {
            return;
        };
        let column = shown.columns.iter().filter(|(col, _)| *col == to);
        let from = column.flat_map(|(_, cards)| cards).position(|c| c.id == card.id);
        // The places are counted with the card itself still in its old one.
        let index = at - usize::from(from.is_some_and(|i| i < at));
        if from != Some(index) {
            self.move_card(card, to, index, cx);
        }
    }

    // Puts a task at the end of another column. A subtask keeps its place under its task.
    fn move_to(&mut self, card: &Card, to: &'static str, cx: &mut Context<Self>) {
        if to == card.column {
            return;
        }
        self.move_card(card, to, usize::MAX, cx);
    }

    fn close_note(&mut self, undo: bool, cx: &mut Context<Self>) {
        self.note.close(undo, &self.hub, cx);
        cx.notify();
    }

    // What the shown Undo does, for ⌘Z.
    pub fn undo_last(&mut self, cx: &mut Context<Self>) {
        if self.note.can_undo() {
            self.close_note(true, cx);
        }
    }

    // The tasks that the arrows of an open one go through: its column, or the list it was opened from.
    fn beside(&self, id: &str, cx: &App) -> Vec<String> {
        if self.find.on || self.visiting.is_some() {
            return Vec::new();
        }
        if !self.in_columns() {
            return self.listed(cx);
        }
        let shown = self.shown(cx);
        let column = Grid::new(&shown.columns).find(id).map(|(column, _)| column);
        let cards = column.into_iter().flat_map(|i| &shown.columns[i].1);
        cards.map(|card| card.id.clone()).collect()
    }

    // What an open page knows of its task; none when the card is gone.
    fn seen(&self, id: &str, cx: &App) -> Option<Seen> {
        let shown = self.shown(cx);
        let card = shown.card(id)?.clone();
        let parent = card.parent.as_deref().and_then(|p| shown.card(p)).cloned();
        let place = if let Some(parent) = &parent {
            let all = shown.subtasks_of(&parent.id);
            all.iter().position(|c| c.id == id).map(|at| (at + 1, all.len()))
        } else {
            let all = self.beside(id, cx);
            all.iter().position(|i| i == id).map(|at| (at + 1, all.len()))
        };
        Some(Seen {
            subtasks: shown.subtasks_of(id).to_vec(),
            root: self.root(),
            from: self.from(),
            column: card.column,
            project: card.project.clone(),
            projects: shown.projects.clone(),
            parent,
            place,
            card: Some(card),
        })
    }

    // The first words of the path over a task: the page it is on, and what is open there.
    fn root(&self) -> &'static str {
        let page = if self.projects.on { "Projects" } else { "Board" };
        self.visiting.unwrap_or(page)
    }

    fn from(&self) -> Option<String> {
        let open = self.projects.open.as_deref().map(project_label);
        open.or(self.find.on.then_some(find::LABEL)).map(str::to_owned)
    }

    fn show_task(&mut self, seen: Seen, window: &mut Window, cx: &mut Context<Self>) {
        self.leave_task(cx);
        self.over = None;
        cx.notify();
        let clear = self.clear;
        let id = seen.card.as_ref().map_or("", |c| c.id.as_str());
        if let Some(i) = self.waiting.iter().position(|open| open.page.read(cx).id() == id) {
            let open = self.waiting.remove(i);
            open.page.update(cx, |p, cx| {
                p.follow(seen, window, cx);
                p.refresh(cx);
                p.set_shown(clear, cx);
            });
            self.task = Some(open);
            return;
        }
        let (hub, pictures, focus) = (self.hub.clone(), self.pictures.clone(), self.focus.clone());
        let pinned = seen.card.as_ref().and_then(|c| self.pinned.remove(&c.id));
        let page = cx.new(|cx| TaskPage::new(hub, pictures, focus, seen, window, cx));
        page.update(cx, |p, cx| {
            p.set_pinned(pinned.unwrap_or_default());
            p.set_shown(clear, cx);
        });
        let subs = [
            cx.subscribe_in(&page, window, |b, _, ev: &TaskEvent, window, cx| b.told(ev, window, cx)),
            cx.observe(&page, |b, _, cx| {
                b.let_go(cx);
                cx.notify();
            }),
        ];
        self.task = Some(OpenTask { page, _subs: subs });
    }

    pub fn open(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(seen) = self.seen(id, cx) else { return };
        self.cursor = Some(id.to_string());
        if self.find.on {
            self.find.at = Some(id.to_string());
        }
        let idea = seen.card.clone().filter(|c| c.idea);
        self.show_task(seen, window, cx);
        self.focus.focus(window, cx);
        // You have seen it now.
        if let Some(card) = idea {
            let seen = Change::new("items", &card.row, json!({ "idea": null }));
            self.hub.update(cx, |h, cx| h.apply(&[seen], cx));
        }
    }

    // A result of a search on another page. False when the task is gone, and then nothing changed.
    pub fn visit(&mut self, id: &str, from: &'static str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.shown(cx).card(id).is_none() {
            return false;
        }
        self.show_projects(false, window, cx);
        self.close_task(window, cx);
        self.close_project(window, cx);
        self.find.on = false;
        self.visiting = Some(from);
        self.open(id, window, cx);
        true
    }

    // The window is back on the page of the results.
    pub fn visited(&mut self, cx: &mut Context<Self>) {
        self.leave_task(cx);
        self.visiting = None;
        cx.notify();
    }

    // Another page took the window.
    pub fn left(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.picked = Picked::default();
        self.opened = None;
        self.visiting = None;
        self.forget_find(window, cx);
        self.follow_task(window, cx);
        cx.notify();
    }

    // The page of a new task, for column `col` and the project that shows.
    pub fn new_task(&mut self, col: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let project = self.shown(cx).new_in();
        self.new_task_in(col, project, window, cx);
    }

    fn new_task_in(&mut self, col: &'static str, project: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let shown = self.shown(cx);
        let seen = Seen {
            card: None,
            column: col,
            project,
            projects: shown.projects.clone(),
            parent: None,
            subtasks: Vec::new(),
            root: self.root(),
            from: self.from(),
            place: None,
        };
        self.show_task(seen, window, cx);
        if let Some(open) = &self.task {
            open.page.update(cx, |p, cx| p.focus_title(window, cx));
        }
    }

    fn task_id(&self, cx: &App) -> Option<String> {
        self.task.as_ref().map(|open| open.page.read(cx).id().to_string())
    }

    // The rows changed under the open page. One that another device deleted closes.
    fn follow_task(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for open in std::mem::take(&mut self.waiting) {
            let id = open.page.read(cx).id().to_owned();
            // One that another device deleted has nothing to wait for.
            if let Some(seen) = self.seen(&id, cx) {
                open.page.update(cx, |p, cx| p.follow(seen, window, cx));
            } else if !id.is_empty() {
                continue;
            }
            self.waiting.push(open);
        }
        let Some(id) = self.task_id(cx).filter(|id| !id.is_empty()) else {
            return;
        };
        let Some(seen) = self.seen(&id, cx) else {
            return self.close_task(window, cx);
        };
        if let Some(open) = &self.task {
            open.page.update(cx, |p, cx| p.follow(seen, window, cx));
        }
    }

    fn told(&mut self, ev: &TaskEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(page) = self.task.as_ref().map(|open| open.page.clone()) else {
            return;
        };
        let seen = page.read(cx).seen.clone();
        match (ev, seen.card) {
            (TaskEvent::Close, _) => self.close_task(window, cx),
            (TaskEvent::Root, _) if self.visiting.is_some() => cx.emit(StepBack),
            (TaskEvent::Root, _) => {
                self.close_task(window, cx);
                self.close_project(window, cx);
                self.find.on = false;
            }
            (TaskEvent::Open(id), _) => self.open(id, window, cx),
            (TaskEvent::Subtask(title), Some(card)) => self.add_subtask(&card, title, cx),
            (TaskEvent::Row(card, deed), _) => self.do_deed(card, *deed, cx),
            (TaskEvent::Create, _) => {
                self.create(&page, window, cx);
            }
            (TaskEvent::Draw(shows), _) => {
                self.made = self.create(&page, window, cx).map(|id| (id, Some(shows.clone())));
            }
            (TaskEvent::Chat(id), _) => cx.emit(OpenSession(id.clone())),
            (TaskEvent::Step(by), Some(card)) => {
                let shown = self.shown(cx);
                if let Some(parent) = &card.parent {
                    let all = shown.subtasks_of(parent);
                    let at = all.iter().position(|c| c.id == card.id);
                    let next = at.and_then(|at| all.get(at.checked_add_signed(*by as isize)?));
                    if let Some(next) = next {
                        self.open(&next.id, window, cx);
                    }
                } else {
                    let all = self.beside(&card.id, cx);
                    let at = all.iter().position(|id| *id == card.id);
                    if let Some(id) = at.and_then(|at| all.get(at.checked_add_signed(*by as isize)?)) {
                        self.open(id, window, cx);
                        self.show_cursor(cx);
                    }
                }
            }
            (TaskEvent::Column(to), Some(card)) => {
                self.move_to(&card, to, cx);
                if *to == "done" && card.column != "done" {
                    self.finished(&card, window, cx);
                }
            }
            (TaskEvent::Project(to), Some(card)) => {
                let text = match to {
                    Some(p) => format!("Added to {p}"),
                    None => "Taken out of its project".to_string(),
                };
                self.run(&card, json!({ "group_name": to }), text, cx);
                // The way back goes with it.
                if self.projects.open.is_some()
                    && let Some(name) = to
                {
                    self.set_project(name.clone(), window, cx);
                }
            }
            // A new task has no row yet.
            (TaskEvent::Column(to), None) => page.update(cx, |p, cx| {
                p.seen.column = *to;
                cx.notify();
            }),
            (TaskEvent::Project(to), None) => page.update(cx, |p, cx| {
                p.seen.project.clone_from(to);
                cx.notify();
            }),
            (TaskEvent::Step(_) | TaskEvent::Subtask(_), None) => {}
        }
    }

    // A task that is done closes to the Board, wherever it was opened. Its task is not done with a subtask.
    fn finished(&mut self, card: &Card, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(parent) = &card.parent {
            return self.open(parent, window, cx);
        }
        self.close_task(window, cx);
        self.close_project(window, cx);
        self.find.on = false;
        if self.projects.on {
            cx.emit(Go(Page::Board));
        }
    }

    // A new card goes on top of its column.
    fn new_card(
        &self,
        title: &str,
        body: &str,
        col: &'static str,
        project: Option<String>,
        cx: &App,
    ) -> (String, Change) {
        let first = self
            .cards(cx)
            .iter()
            .filter(|c| c.column == col)
            .map(|c| c.board_order.unwrap_or(0.0) - 1.0)
            .fold(0.0, f64::min);
        let id = uuid::Uuid::new_v4().to_string();
        let row = new_capture(id.clone(), title, CARD, "work", now_ms(), None, None);
        let mut patch = json!({ "board": col, "board_order": first, "group_name": project });
        if !body.is_empty() {
            patch["text"] = json!(body);
        }
        (id, Change::added("items", row, patch))
    }

    // Makes the task of the open page. Answers its id, none without a title.
    fn create(&mut self, page: &Entity<TaskPage>, window: &mut Window, cx: &mut Context<Self>) -> Option<String> {
        let (title, body) = page.read(cx).draft(cx)?;
        let (col, project) = (page.read(cx).seen.column, page.read(cx).seen.project.clone());
        let (id, change) = self.new_card(&title, &body, col, project, cx);
        self.hub.update(cx, |h, cx| h.apply(&[change], cx));
        page.update(cx, |p, cx| p.clear(window, cx));
        // It comes into view once it is read.
        self.cursor = Some(id.clone());
        self.moved = Some(self.hub.read(cx).rev);
        self.close_task(window, cx);
        Some(id)
    }

    // A subtask goes last under its task.
    fn add_subtask(&mut self, card: &Card, title: &str, cx: &mut Context<Self>) {
        let shown = self.shown(cx);
        let under = shown.subtasks_of(&card.id);
        let row = new_capture(
            uuid::Uuid::new_v4().to_string(),
            title,
            CARD,
            "work",
            now_ms(),
            None,
            None,
        );
        let patch = json!({
            "board": FIRST_COLUMN,
            "board_order": drop_order(under, usize::MAX),
            "group_name": card.project,
            "parent": card.id,
        });
        let patch = patch.as_object().cloned().unwrap_or_default();
        self.hub.update(cx, |h, cx| h.capture_with(row, patch, cx));
    }

    // Opens a task that was just made, once its row is read, and has its sketch drawn when one was asked.
    fn open_made(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let made = self.made.take_if(|(id, _)| {
            let rows = self.hub.read(cx).rows("items");
            rows.iter().any(|r| text(r, "id") == id.as_str())
        });
        let Some((id, shows)) = made else { return };
        self.open(&id, window, cx);
        if let (Some(open), Some(shows)) = (&self.task, shows) {
            open.page.update(cx, |p, cx| p.draw(shows, window, cx));
        }
    }

    // Saves the open task's text and keeps that of a new one.
    pub fn save_typed(&mut self, cx: &mut Context<Self>) {
        if let Some(open) = &self.task {
            open.page.update(cx, |p, cx| p.save(cx));
        }
        self.save_project(cx);
    }

    fn leave_task(&mut self, cx: &mut Context<Self>) {
        if let Some(open) = self.task.take() {
            open.page.update(cx, |p, cx| p.leave(cx));
            self.waiting.push(open);
            self.let_go(cx);
        }
    }

    // Drops the left pages that wait for nothing any more, and keeps their notes that were not sent.
    fn let_go(&mut self, cx: &mut Context<Self>) {
        let done: Vec<OpenTask> = self
            .waiting
            .extract_if(.., |open| !open.page.read(cx).waits())
            .collect();
        for open in done {
            let (id, pinned) = open.page.update(cx, |p, _| (p.id().to_owned(), p.take_pinned()));
            if !pinned.is_empty() {
                self.pinned.insert(id, pinned);
            }
        }
    }

    pub fn close_task(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.leave_task(cx);
        self.visiting = None;
        self.focus.focus(window, cx);
        cx.notify();
    }

    // From the window: the Board shows and nothing lies over it, so a sketch in a web view may.
    pub fn set_shown(&mut self, clear: bool, cx: &mut Context<Self>) {
        self.clear = clear;
        if let Some(open) = &self.task {
            open.page.update(cx, |p, cx| p.set_shown(clear, cx));
        }
    }

    fn back(&mut self, _: &Back, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(open) = &self.task {
            if !open.page.update(cx, |p, cx| p.escape(window, cx)) {
                // A subtask goes back to its task.
                let parent = open.page.read(cx).seen.parent.as_ref().map(|c| c.id.clone());
                match parent {
                    Some(parent) => self.open(&parent, window, cx),
                    None if self.visiting.is_some() => cx.emit(StepBack),
                    None => self.close_task(window, cx),
                }
            }
        } else if self.find.on {
            self.close_find(window, cx);
        } else if self.leave_project(window, cx) {
        } else if self.picked.clear() | self.cursor.take().is_some() {
            cx.notify();
        }
    }

    fn step(&mut self, dx: i32, dy: i32, window: &mut Window, cx: &mut Context<Self>) {
        // With a task open, up and down go through the list beside it.
        if let Some(open) = &self.task {
            if dy != 0 {
                open.page.update(cx, |_, cx| cx.emit(TaskEvent::Step(dy)));
            }
            return;
        }
        if self.find.on {
            return self.step_find(dy, window, cx);
        }
        if self.projects.on || self.projects.open.is_some() {
            return self.step_table(dy, cx);
        }
        if !self.look.columns {
            return self.step_list(dy, cx);
        }
        let shown = self.shown(cx);
        let grid = Grid::new(&shown.columns);
        let next = match self.cursor.as_deref().filter(|id| grid.has(id)) {
            Some(id) => grid.next(id, dx, dy),
            None => grid.first(),
        };
        if let Some(id) = next {
            self.cursor = Some(id.to_string());
        }
        self.show_cursor(cx);
        cx.notify();
    }

    // Alt with an arrow: up and down within the column, left and right to the next column at the same place.
    fn shift(&mut self, dx: i32, dy: i32, cx: &mut Context<Self>) {
        if self.task.is_some() {
            return;
        }
        if self.projects.on {
            return self.shift_project(dy, cx);
        }
        // A list goes up and down only, and any other order is not yours to change.
        let still = self.look.ordering != looks::Ordering::Manual || (!self.look.columns && dy == 0);
        if !self.on_board() || (still && dx == 0) || (!self.look.columns && dx != 0) {
            return;
        }
        let shown = self.shown(cx);
        let grid = Grid::new(&shown.columns);
        let Some(id) = self.cursor.as_deref() else { return };
        if let Some((card, to, index)) = grid.drop_at(id, dx, dy) {
            self.moved = Some(self.hub.read(cx).rev);
            self.move_card(card, to, index, cx);
        }
    }

    // What shows, for Back and Forward.
    pub fn place(&self, cx: &App) -> Spot {
        let mut item = match &self.projects.open {
            Some(name) => vec!["project", name.as_str()],
            None if self.find.on => vec!["find"],
            None => Vec::new(),
        };
        let Some(open) = &self.task else {
            let top = if self.find.on {
                self.find.list.at()
            } else if self.projects.on || self.projects.open.is_some() {
                self.projects.at()
            } else if self.look.columns {
                Top::of(&self.scroll)
            } else {
                self.list.at()
            };
            return Spot::new(&item, top);
        };
        let page = open.page.read(cx);
        if page.is_new() {
            item.push("new");
        } else {
            item.extend(["card", page.id()]);
        }
        if let Some((slug, screen)) = page.larger() {
            item.extend(["sketch", slug.as_str(), screen.as_str()]);
        }
        Spot::new(&item, Top::of(&page.scroll))
    }

    // Shows that again; false when it is gone.
    pub fn go_to(&mut self, spot: &Spot, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let parts = spot.parts();
        let (task, larger) = match parts.as_slice() {
            [task @ .., "sketch", slug, screen] => (task, Some(((*slug).to_string(), (*screen).to_string()))),
            task => (task, None),
        };
        let (project, find, task) = match task {
            ["project", name, task @ ..] => (Some(*name), false, task),
            ["find", task @ ..] => (None, true, task),
            task => (None, false, task),
        };
        if self.projects.open.as_deref() != project {
            let shown = self.shown(cx);
            match project {
                Some(name) if name.is_empty() || shown.list.iter().any(|p| p.name == name) => {
                    self.close_task(window, cx);
                    self.set_project(name.to_owned(), window, cx);
                }
                Some(_) => return false,
                None => {
                    self.close_task(window, cx);
                    self.close_project(window, cx);
                }
            }
        }
        if self.find.on != find {
            self.close_task(window, cx);
            self.find.on = find;
        }
        let at = self.task_id(cx);
        match task {
            [] => {
                if at.is_some() {
                    self.close_task(window, cx);
                }
                if find {
                    self.find.list.put(spot.top);
                } else if self.projects.on || project.is_some() {
                    self.projects.put(spot.top);
                } else if self.look.columns {
                    spot.top.put(&self.scroll);
                } else {
                    self.list.put(spot.top);
                }
                cx.notify();
                return true;
            }
            ["new"] if at.as_deref() == Some("") => {}
            ["new"] => self.new_task(COLUMNS[0], window, cx),
            ["card", id] => {
                if at.as_deref() != Some(*id) {
                    self.open(id, window, cx);
                }
                if self.task_id(cx).as_deref() != Some(*id) {
                    return false;
                }
            }
            _ => return false,
        }
        if let Some(open) = &self.task {
            open.page.update(cx, |p, cx| {
                p.set_larger(larger, window, cx);
                spot.top.put(&p.scroll);
                cx.notify();
            });
        }
        true
    }

    // What a chat reads of it: the open card, else the cards or projects that show.
    pub fn page_text(&self, cx: &App) -> PageText {
        let shown = self.shown(cx);
        let page = PageText::new(if self.projects.on { "Projects" } else { "Board" });
        if let Some(open) = &self.task {
            let card = open.page.read(cx);
            return page.on(&card.title.text(cx)).also(&card.page_text(cx).text);
        }
        if self.find.on {
            let hits = self.hits(cx);
            let hits = hits.iter().map(|c| format!("{} (id {}, {})", c.title, c.id, c.column));
            return page.on(find::LABEL).fact("Search", self.words(cx)).list("Found", hits);
        }
        let project = shown.project.as_deref().map(project_label);
        let mut page = page.on(project.unwrap_or_default());
        if self.projects.on && project.is_none() {
            let list = shown.list.iter();
            return page.list(
                "Projects",
                list.map(|p| format!("{}: {}", p.name, p.progress.state.label())),
            );
        }
        page = page.fact("Shows", project.unwrap_or(self.look.tab.label()));
        if let Some(on) = self.cursor.as_deref().and_then(|id| shown.card(id)) {
            page = page.fact("Selected card", format!("{} (id {})", on.title, on.id));
        }
        for (column, cards) in &shown.columns {
            page = page.list(column, cards.iter().map(|c| format!("{} (id {})", c.title, c.id)));
        }
        page
    }

    #[cfg(test)]
    pub fn choose_status(&mut self, to: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        self.told(&TaskEvent::Column(to), window, cx);
    }

    pub fn bridge_state(&self, cx: &App) -> Value {
        let shown = self.shown(cx);
        json!({
            "project": shown.project,
            "shows": if self.look.columns { "columns" } else { "list" },
            "look": &*self.look,
            "groups": shown.groups.iter().map(|g| json!([g.key(), g.cards.len()])).collect::<Vec<_>>(),
            "hidden": shown.hidden,
            "find": self.find.on.then(|| json!({
                "words": self.words(cx),
                "hits": self.hits(cx).iter().map(|c| &c.title).collect::<Vec<_>>(),
            })),
            "columns": shown.columns.iter().map(|(c, cs)| json!({
                "column": c, "cards": cs.iter().map(|x| x.title.clone()).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
            "cursor": self.cursor,
            "projects": self.projects_state(&shown),
            "task": self.task.as_ref().map(|open| open.page.read(cx).bridge_state(cx)),
            "note": self.note.text,
        })
    }
}

// A task that is moved is no new idea any more.
fn moved_patch(card: &Card, mut patch: Value) -> Value {
    if card.idea {
        patch["idea"] = Value::Null;
    }
    patch
}
