// The Tasks page over the hub copy: one list by day, the week and what is finished, with one search and one filter over them.
// It has a selection with its bar, a page for one task, a row menu, drag to another day, a window for a new task, Undo in the
// note, and keys (j/k or Up/Down, Enter opens, d done, x selects, s moves, Delete, n add, / search, w week, Escape; alt with
// Left or Right moves the task a day in the week). An opened task takes the keys: d, s and Delete act on it.
pub(crate) mod actions;
pub(crate) mod add;
mod answer;
pub(crate) mod capture;
mod choices;
pub mod date;
pub mod from;
pub mod line;
pub(crate) mod moves;
pub(crate) mod old;
pub(crate) mod pages;
pub(crate) mod parts;
pub(crate) mod repeat;
pub(crate) mod rules;
pub(crate) mod search;
mod shift;
mod task;
mod task_view;
#[cfg(test)]
mod tests;
mod view;
pub(crate) mod when;

use std::collections::HashSet;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::component::input::{InputEvent, InputState, TextareaState};
use gpui_kit::prelude::*;
use gpui_kit::*;
use hubstore::sync::{Row, text};
use serde_json::{Value, json};

use super::Hub;
use super::board::rules::CARD;
use super::home::{OpenMeeting, sentence};
use super::long::LongList;
use super::memo::Memo;
use super::memory::OpenSession;
use super::rows::{deleted, key, live};
use super::search::recent::Recents;
use super::search::{Open, rules::Kind};
use super::undo::Note;
use super::wiki::AskChat;
use crate::held::Field;
use crate::page_text::{self, PageText};
use crate::shell::history::Spot;
use crate::shell::wake::{self, Every, Scope};
use crate::sidebar::Page;
use crate::time::now_ms;
use actions::{Bulk, Deed};
use add::NewTask;
use answer::{Answers, Went};
use choices::Choices;
use date::DateDialog;
use line::Facts;
use pages::{Asked, Only, Page as Shows, Part, View};
use task::TaskPage;

actions!(
    tasks,
    [
        NextRow,
        PrevRow,
        MoveBefore,
        MoveAfter,
        OpenRow,
        ToggleDone,
        PickRow,
        MoveTask,
        Remove,
        AddTask,
        SearchTasks,
        ToggleWeek,
        EditTitle,
        NextField,
        PrevField,
        Cancel
    ]
);

const CONTEXT: &str = "TaskList";
// The add and search fields are inside the list, so keys that type or delete text are left to them.
const LIST_ONLY: &str = "TaskList && !Input";
const TASK: &str = "TaskPage";
const TASK_ONLY: &str = "TaskPage && !Input";

pub(super) fn bindings() -> Vec<KeyBinding> {
    let list = [
        KeyBinding::new("j", NextRow, Some(LIST_ONLY)),
        KeyBinding::new("down", NextRow, Some(CONTEXT)),
        KeyBinding::new("k", PrevRow, Some(LIST_ONLY)),
        KeyBinding::new("up", PrevRow, Some(CONTEXT)),
        KeyBinding::new("alt-left", MoveBefore, Some(LIST_ONLY)),
        KeyBinding::new("alt-right", MoveAfter, Some(LIST_ONLY)),
        KeyBinding::new("enter", OpenRow, Some(CONTEXT)),
        KeyBinding::new("space", OpenRow, Some(LIST_ONLY)),
        KeyBinding::new("d", ToggleDone, Some(LIST_ONLY)),
        KeyBinding::new("x", PickRow, Some(LIST_ONLY)),
        KeyBinding::new("s", MoveTask, Some(LIST_ONLY)),
        KeyBinding::new("backspace", Remove, Some(LIST_ONLY)),
        KeyBinding::new("delete", Remove, Some(LIST_ONLY)),
        KeyBinding::new("n", AddTask, Some(LIST_ONLY)),
        KeyBinding::new("/", SearchTasks, Some(LIST_ONLY)),
        KeyBinding::new("cmd-f", SearchTasks, Some(LIST_ONLY)),
        KeyBinding::new("w", ToggleWeek, Some(LIST_ONLY)),
        KeyBinding::new("escape", Cancel, Some(CONTEXT)),
        KeyBinding::new("d", ToggleDone, Some(TASK_ONLY)),
        KeyBinding::new("s", MoveTask, Some(TASK_ONLY)),
        KeyBinding::new("backspace", Remove, Some(TASK_ONLY)),
        KeyBinding::new("delete", Remove, Some(TASK_ONLY)),
        KeyBinding::new("enter", EditTitle, Some(TASK_ONLY)),
        KeyBinding::new("tab", NextField, Some(TASK_ONLY)),
        KeyBinding::new("shift-tab", PrevField, Some(TASK_ONLY)),
        KeyBinding::new("escape", Cancel, Some(TASK_ONLY)),
    ];
    list.into_iter().chain(date::bindings()).collect()
}

pub fn init(cx: &mut App) {
    cx.bind_keys(bindings());
}

// A task on its way to another day.
pub struct TaskDrag(pub Row);

// The hub's stamp and what the page is asked for.
type Shown = ((u64, i64), Asked);

pub struct Tasks {
    hub: Entity<Hub>,
    recent: Entity<Recents>,
    pub focus: FocusHandle,
    ask: Asked,
    // The search shows, and the menu of the filter is open.
    finding: bool,
    filtering: bool,
    facts: Facts,
    // The groups that are folded, by their names.
    shut: HashSet<String>,
    search: Entity<InputState>,
    add: Field<InputState>,
    // The window for a new task shows, over any page.
    pub adding: bool,
    new: NewTask,
    note_in: Entity<TextareaState>,
    // The words of the new task that were read as its time and are none, and the profile picked for it.
    off: Option<String>,
    side: Option<String>,
    picked: Option<HashSet<String>>,
    cursor: Option<String>,
    task: Option<Entity<TaskPage>>,
    answers: Entity<Answers>,
    // The note says that an answer goes out, and its Undo stops it.
    sending: bool,
    // The choices or the calendar over the page.
    choosing: Option<(Entity<Choices>, Subscription)>,
    dating: Option<(Entity<DateDialog>, Subscription)>,
    note: Note,
    list: LongList,
    // What the page computes from all rows, by the hub's stamp and the choices that change it.
    shown: Memo<Shown, Shows>,
    // The width the page has in the window, set by the shell.
    pub room: Pixels,
    task_sub: Option<Subscription>,
    _subs: Vec<Subscription>,
    _tick: Entity<Every>,
}

pub fn pickable(r: &Row) -> bool {
    matches!(text(r, "status"), "open" | "suggested")
}

impl EventEmitter<OpenMeeting> for Tasks {}
impl EventEmitter<Open> for Tasks {}
impl EventEmitter<OpenSession> for Tasks {}
impl EventEmitter<AskChat> for Tasks {}

impl Tasks {
    pub fn new(hub: Entity<Hub>, recent: Entity<Recents>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Find a task"));
        let add = cx.new(|cx| InputState::new(window, cx).placeholder("Call the bank tomorrow 10"));
        let note_in = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(2, 8)
                .placeholder("Add a note...")
        });
        let answers = cx.new(|_| Answers::new(hub.clone()));
        let subs = vec![
            cx.observe_in(&hub, window, |t, _, window, cx| {
                t.follow_task(window, cx);
                cx.notify();
            }),
            cx.subscribe(&answers, |t, _, went: &Went, cx| {
                match went {
                    // Nothing is left to undo, so its line goes.
                    Went::Out if t.sending => t.note.clear(),
                    Went::Out => {}
                    Went::Failed(title, why) => {
                        let said = format!("{} Your answer in “{title}” is still here.", sentence(why));
                        t.note.say(said, Vec::new());
                    }
                }
                t.sending = false;
                cx.notify();
            }),
            cx.subscribe(&search, |_, _, ev: &InputEvent, cx| {
                if let InputEvent::Change = ev {
                    cx.notify();
                }
            }),
            cx.subscribe_in(&add, window, |t, _, ev: &InputEvent, window, cx| match ev {
                InputEvent::PressEnter { .. } => t.capture(window, cx),
                InputEvent::Blur => t.add.stash(cx),
                InputEvent::Change => t.typing(cx),
                _ => {}
            }),
        ];
        let tick = wake::every(Duration::from_secs(60), Scope::Page(Page::Tasks), cx, |_, cx| {
            cx.notify()
        });
        Self {
            hub,
            recent,
            focus: cx.focus_handle(),
            ask: Asked::default(),
            finding: false,
            filtering: false,
            facts: Facts::default(),
            shut: HashSet::new(),
            search,
            add: Field::new(add),
            adding: false,
            new: NewTask::default(),
            note_in,
            off: None,
            side: None,
            picked: None,
            cursor: None,
            task: None,
            answers,
            sending: false,
            choosing: None,
            dating: None,
            note: Note::default(),
            list: LongList::default(),
            shown: Memo::default(),
            room: px(0.),
            task_sub: None,
            _subs: subs,
            _tick: tick,
        }
    }

    // What is typed in the search while it shows.
    fn query(&self, cx: &App) -> Option<String> {
        let typed = self.search.read(cx).value().trim().to_string();
        (self.finding && !typed.is_empty()).then_some(typed)
    }

    // What the page shows now, in screen order.
    fn shows(&self, cx: &App) -> Rc<Shows> {
        let hub = self.hub.read(cx);
        let ask = Asked {
            query: self.query(cx),
            ..self.ask.clone()
        };
        self.shown.get((hub.stamp(), ask.clone()), || {
            pages::page(hub.rows("items"), &ask, now_ms())
        })
    }

    fn is_open(&self, p: &Part) -> bool {
        !self.shut.contains(&p.label)
    }

    fn keys(&self, cx: &App) -> Vec<String> {
        self.shows(cx)
            .parts
            .iter()
            .filter(|p| self.is_open(p))
            .flat_map(|p| p.rows.iter().map(key))
            .collect()
    }

    fn find(&self, k: &str, cx: &App) -> Option<Row> {
        self.hub.read(cx).rows("items").iter().find(|r| key(r) == k).cloned()
    }

    // Writes an action's edits and says what it did, with an Undo.
    pub fn run(&mut self, deed: Deed, cx: &mut Context<Self>) {
        self.hub.update(cx, |h, cx| h.apply(&deed.changes, cx));
        self.sending = false;
        if !deed.said.is_empty() {
            self.note.say(deed.said, deed.changes);
        }
        cx.notify();
    }

    // For the page the new task was asked for on.
    pub fn take_note(&mut self) -> Note {
        std::mem::take(&mut self.note)
    }

    // `yes` is a press on Undo or Go on.
    fn close_note(&mut self, yes: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.note.close(yes, &self.hub, cx) {
            self.open_add(window, cx);
        }
        cx.notify();
    }

    // What the shown Undo does, for ⌘Z.
    pub fn undo_last(&mut self, cx: &mut Context<Self>) {
        if self.note.can_undo() {
            self.note.close(true, &self.hub, cx);
            cx.notify();
        }
    }

    fn drop_on_day(&mut self, row: &Row, day: i64, label: &str, cx: &mut Context<Self>) {
        if let Some(deed) = actions::drop_on_day(row, day, label) {
            self.run(deed, cx);
        }
        cx.notify();
    }

    pub fn show(&mut self, view: View, window: &mut Window, cx: &mut Context<Self>) {
        self.leave_task(cx);
        self.picked = None;
        // The week opens at the task the list was on.
        if view != View::Week {
            self.cursor = None;
        }
        self.ask.view = view;
        self.ask.more = 0;
        self.stop_finding(window, cx);
        self.list.top();
        self.focus.focus(window, cx);
        cx.notify();
    }

    // Tasks was asked for while one of its pages is open.
    pub fn to_top(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.ask.only = None;
        self.show(View::List, window, cx);
    }

    fn only(&mut self, only: Option<Only>, cx: &mut Context<Self>) {
        self.ask.only = only;
        self.cursor = None;
        self.picked = None;
        self.list.top();
        cx.notify();
    }

    fn leave_task(&mut self, cx: &mut Context<Self>) {
        if let Some(old) = self.task.take() {
            old.update(cx, |s, cx| s.save(cx));
            // Its Undo goes along while the answer waits.
            let k = old.read(cx).key.clone();
            if self.answers.read(cx).of(&k).is_some_and(|o| !o.gone) {
                self.say_answer(&k, cx);
            }
        }
    }

    fn say_answer(&mut self, k: &str, cx: &mut Context<Self>) {
        let Some(said) = self.answers.read(cx).of(k).map(answer::Out::says) else {
            return;
        };
        let (answers, k) = (self.answers.downgrade(), k.to_owned());
        let back = move |cx: &mut App| {
            let _ = answers.update(cx, |a, cx| a.take_back(&k, cx));
        };
        self.note.say_back(said, Some(std::rc::Rc::new(back)));
        self.sending = true;
    }

    // What hears the keys: what is chosen over the page, the open task, else the list.
    pub fn takes_keys(&self, cx: &App) -> FocusHandle {
        if let Some((d, _)) = &self.dating {
            return d.read(cx).focus.clone();
        }
        if let Some((c, _)) = &self.choosing {
            return c.read(cx).focus.clone();
        }
        self.task.as_ref().map_or(&self.focus, |t| &t.read(cx).focus).clone()
    }

    pub fn open(&mut self, row: &Row, window: &mut Window, cx: &mut Context<Self>) {
        if self.picked.is_some() {
            self.focus.focus(window, cx);
            self.pick(row, cx);
            return;
        }
        let k = key(row);
        self.cursor = Some(k.clone());
        self.note.clear();
        if let Some(q) = self.query(cx) {
            self.recent.update(cx, |r, cx| r.searched(&q, cx));
        }
        // A task of the Board has its page there.
        if text(row, "status") == CARD {
            cx.emit(Open {
                kind: Kind::Board,
                profile: text(row, "profile").to_owned(),
                id: text(row, "id").to_owned(),
                said: None,
            });
            return cx.notify();
        }
        self.leave_task(cx);
        let of = (self.hub.clone(), self.answers.clone());
        let page = cx.new(|cx| TaskPage::new(of, row, window, cx));
        self.task_sub = Some(cx.subscribe_in(&page, window, Self::task_event));
        self.task = Some(page);
        cx.notify();
    }

    // Adds a task to the selection or takes it out; the first one starts the selection, the last one ends it.
    fn pick(&mut self, row: &Row, cx: &mut Context<Self>) {
        let k = key(row);
        self.cursor = Some(k.clone());
        self.note.clear();
        if pickable(row) {
            let picked = self.picked.get_or_insert_with(HashSet::new);
            if !picked.remove(&k) {
                picked.insert(k);
            }
            if picked.is_empty() {
                self.picked = None;
            }
        }
        cx.notify();
    }

    pub fn save_typed(&self, cx: &mut Context<Self>) {
        self.add.stash(cx);
        if let Some(s) = &self.task {
            s.update(cx, |s, cx| s.save(cx));
        }
    }

    pub fn toggle_done(&mut self, row: &Row, cx: &mut Context<Self>) {
        let deed = match text(row, "status") {
            "open" | "suggested" => actions::done(row, self.hub.read(cx).rows("items"), now_ms()),
            "done" | "dismissed" => actions::reopen(row),
            _ => return,
        };
        self.run(deed, cx);
    }

    fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        let keys = self.keys(cx);
        if keys.is_empty() {
            return;
        }
        let at = self.cursor.as_ref().and_then(|c| keys.iter().position(|k| k == c));
        let i = match at {
            None => 0,
            Some(i) => (i as isize + by).clamp(0, keys.len() as isize - 1) as usize,
        };
        self.cursor = Some(keys[i].clone());
        self.list.ask();
        cx.notify();
    }

    // The row under the cursor while the list shows it: a key never acts on a task that is out of the list.
    fn cursor_row(&self, cx: &App) -> Option<Row> {
        let k = self.cursor.as_ref()?;
        self.keys(cx).contains(k).then(|| self.find(k, cx)).flatten()
    }

    // The row under the cursor, and the cursor moves to its neighbour when the row leaves the list.
    fn take_cursor(&mut self, cx: &mut Context<Self>) -> Option<Row> {
        let row = self.cursor_row(cx)?;
        let (k, keys) = (key(&row), self.keys(cx));
        let i = keys.iter().position(|x| *x == k)?;
        let beside = keys.get(i + 1).or(i.checked_sub(1).and_then(|j| keys.get(j))).cloned();
        self.cursor = beside;
        self.list.ask();
        Some(row)
    }

    fn next_row(&mut self, _: &NextRow, _: &mut Window, cx: &mut Context<Self>) {
        self.step(1, cx);
    }

    fn prev_row(&mut self, _: &PrevRow, _: &mut Window, cx: &mut Context<Self>) {
        self.step(-1, cx);
    }

    // Moves the task under the cursor a day in the week, as a drag does.
    fn week_move(&mut self, days: isize, cx: &mut Context<Self>) {
        if self.ask.view != View::Week {
            return cx.propagate();
        }
        let Some(row) = self.cursor_row(cx) else { return };
        let page = self.shows(cx);
        let at = page
            .parts
            .iter()
            .position(|p| p.rows.iter().any(|r| key(r) == key(&row)));
        let to = at.and_then(|at| page.parts.get(at.checked_add_signed(days)?));
        if let Some((p, day)) = to.and_then(|p| Some((p, p.day?))) {
            self.drop_on_day(&row, day, &p.label, cx);
            self.list.ask();
        }
    }

    fn move_before(&mut self, _: &MoveBefore, _: &mut Window, cx: &mut Context<Self>) {
        self.week_move(-1, cx);
    }

    fn move_after(&mut self, _: &MoveAfter, _: &mut Window, cx: &mut Context<Self>) {
        self.week_move(1, cx);
    }

    fn open_row(&mut self, _: &OpenRow, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(r) = self.cursor_row(cx) {
            self.open(&r, window, cx);
        }
    }

    // Without a row under the cursor it goes to the first one.
    fn pick_key(&mut self, _: &PickRow, _: &mut Window, cx: &mut Context<Self>) {
        match self.cursor_row(cx) {
            Some(r) => self.pick(&r, cx),
            None => self.step(1, cx),
        }
    }

    fn done_key(&mut self, _: &ToggleDone, _: &mut Window, cx: &mut Context<Self>) {
        if self.picked.is_some() {
            self.bulk(Bulk::Done, cx);
            return;
        }
        // The page stays, so a second press opens its task again.
        if let Some(page) = self.task.clone() {
            self.cursor = Some(page.read(cx).key.clone());
            if let Some(r) = page.update(cx, |s, cx| s.saved(cx)) {
                self.toggle_done(&r, cx);
            }
            return;
        }
        let stays = self.query(cx).is_some();
        let keep = self.cursor.clone();
        if let Some(r) = self.take_cursor(cx) {
            self.toggle_done(&r, cx);
        }
        if stays {
            self.cursor = keep;
        }
    }

    fn remove_key(&mut self, _: &Remove, _: &mut Window, cx: &mut Context<Self>) {
        if self.picked.is_some() {
            self.bulk(Bulk::Delete, cx);
            return;
        }
        if let Some(page) = &self.task {
            return page.update(cx, |s, cx| s.remove(cx));
        }
        if let Some(r) = self.take_cursor(cx) {
            self.run(actions::remove(&r), cx);
        }
    }

    pub fn start_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.finding = true;
        // The first Down goes to the first hit.
        self.cursor = None;
        self.list.top();
        self.search.update(cx, |i, cx| i.focus(window, cx));
        cx.notify();
    }

    fn stop_finding(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.finding) {
            self.search.update(cx, |i, cx| i.set_value("", window, cx));
        }
    }

    fn search_key(&mut self, _: &SearchTasks, window: &mut Window, cx: &mut Context<Self>) {
        self.start_search(window, cx);
    }

    fn week_key(&mut self, _: &ToggleWeek, window: &mut Window, cx: &mut Context<Self>) {
        let to = if self.ask.view == View::Week {
            View::List
        } else {
            View::Week
        };
        let at = self.cursor.clone();
        self.show(to, window, cx);
        self.cursor = at.filter(|k| self.keys(cx).contains(k));
        self.list.ask();
    }

    // Escape steps back: the new task, the open task, the selection, the search, the filter, then the page.
    pub fn cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.adding {
            self.stop_adding(cx);
        } else if let Some(page) = self.task.clone() {
            page.update(cx, |p, cx| p.escape(window, cx));
            self.leave_task(cx);
        } else if self.picked.is_some() {
            self.picked = None;
        } else if self.finding {
            self.stop_finding(window, cx);
        } else if self.ask.only.is_some() {
            self.only(None, cx);
        } else if self.ask.view != View::List {
            self.show(View::List, window, cx);
        }
        self.focus.focus(window, cx);
        cx.notify();
    }

    fn cancel_key(&mut self, _: &Cancel, window: &mut Window, cx: &mut Context<Self>) {
        self.cancel(window, cx);
    }

    // The tasks of the selection that are still open.
    fn picked_rows(&self, cx: &App) -> Vec<Row> {
        let Some(picked) = &self.picked else { return Vec::new() };
        live(self.hub.read(cx).rows("items"))
            .filter(|r| pickable(r) && picked.contains(&key(r)))
            .cloned()
            .collect()
    }

    pub fn bulk(&mut self, kind: Bulk, cx: &mut Context<Self>) {
        let rows = self.picked_rows(cx);
        self.picked = None;
        if rows.is_empty() {
            cx.notify();
            return;
        }
        let deed = actions::bulk(kind, &rows, self.hub.read(cx).rows("items"), now_ms());
        self.run(deed, cx);
    }

    // What shows, for Back and Forward.
    pub fn place(&self, cx: &App) -> Spot {
        let view = self.ask.view.name();
        match &self.task {
            Some(s) => Spot::new(&[view, &s.read(cx).key], self.list.at()),
            None => Spot::new(&[view], self.list.at()),
        }
    }

    // Shows that again; false when it is gone.
    pub fn go_to(&mut self, spot: &Spot, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let parts = spot.parts();
        let named = |v: &(View, &str)| parts.first() == Some(&v.1);
        let view = View::EACH.into_iter().find(named).map_or(View::List, |v| v.0);
        let row = parts.get(1).map(|k| self.find(k, cx).filter(|r| !deleted(r)));
        if row == Some(None) {
            return false;
        }
        if view != self.ask.view {
            self.show(view, window, cx);
        }
        match row.flatten() {
            Some(row) if self.task.as_ref().is_none_or(|s| s.read(cx).key != key(&row)) => {
                self.picked = None;
                self.open(&row, window, cx);
            }
            None if self.task.is_some() => {
                self.leave_task(cx);
                self.focus.focus(window, cx);
            }
            _ => {}
        }
        self.list.put(spot.top);
        cx.notify();
        true
    }

    // What a chat reads of it.
    pub fn page_text(&self, cx: &App) -> PageText {
        let page = PageText::new("Tasks");
        if let Some(open) = self.task.as_ref().and_then(|t| t.read(cx).page_text(cx)) {
            return page.on("a task").also(&open.text);
        }
        let shows = self.shows(cx);
        let picked = self.picked.iter().flatten().cloned().collect::<Vec<_>>();
        let mut page = page
            .on(self.ask.view.name())
            .fact("Search", self.query(cx).unwrap_or_default())
            .fact("Picked", picked.join(", "))
            .fact("Filter", self.ask.only.map_or("", Only::label));
        for p in &shows.parts {
            page = page.list(&p.label, p.rows.iter().map(page_text::row));
        }
        page
    }

    pub fn bridge_state(&self, cx: &App) -> Value {
        let shows = self.shows(cx);
        let parts = shows.parts.iter();
        let parts: Vec<Value> = parts
            .map(|p| json!({ "label": p.label, "rows": p.rows.len() }))
            .collect();
        json!({
            "view": self.ask.view.name(),
            "filter": self.ask.only.map(Only::label),
            "query": self.query(cx),
            "parts": parts,
            "cursor": self.cursor,
            "picked": self.picked.as_ref().map(HashSet::len),
            "task": self.task.as_ref().map(|s| s.read(cx).bridge_state(cx)),
            "choices": self.choosing.as_ref().map(|c| c.0.read(cx).labels()),
            "date": self.dating.is_some(),
            "adding": self.adding,
            "typed": self.add.text(cx),
            "note": self.note.text,
            "undo": self.note.can_undo(),
        })
    }
}
