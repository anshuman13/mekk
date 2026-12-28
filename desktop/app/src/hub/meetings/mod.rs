// The Meetings page over the hub copy: the tabs with what comes, what was held, what was decided, the week and the topics, a
// meeting before and after it, and a person. What a page changes is said in a note with an Undo. Keys on the list: j/k or
// Up/Down, Enter opens, / searches; on the other pages the arrows move between the rows that open something. Escape goes
// back.
mod acts;
pub mod after;
mod dates;
pub mod decisions;
pub mod deeds;
pub mod find;
mod groups;
mod inbox;
pub(crate) mod list;
mod load;
mod modes;
mod notes_page;
mod page;
mod people;
pub mod rules;
mod side;
mod tabs;
mod talk;
pub mod text;
mod topics;
mod topics_view;
mod week;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::component::input::{InputEvent, InputState, TextareaState};
use gpui_kit::prelude::*;
use gpui_kit::*;
use hubstore::sync::{Row, text};
use serde_json::{Value, json};

use super::Hub;
use super::heard::Heard;
use super::home::OpenTask;
use super::long::LongList;
use super::memo::Memo;
use super::rows::{key, live};
use super::search::Open;
use super::undo::Note;
use crate::held::{Field, Pick};
use crate::page_text::{self, PageText};
use crate::shell::history::{Spot, Top};
use crate::shell::wake::{self, Every, Scope};
use crate::sidebar::Page;
use crate::time::{at_time, now_ms};
use after::rules::Part;
use after::{After, Said};
use decisions::Log;
use load::LoadView;
use modes::Block;
use page::Prep;
use people::Person;
use rules::ActionCount;
use tabs::{Mode, Narrow, Shown};
use topics_view::TopicsView;
use week::WeekView;

actions!(meetings, [NextRow, PrevRow, OpenRow, SearchMeetings, Back]);

const CONTEXT: &str = "MeetingList";
// A meeting, series or person page holds only Escape, so its fields take every other key.
const PAGE_CONTEXT: &str = "MeetingPage";

// The search field is inside the list, so letters are left to it.
const LIST_ONLY: &str = "MeetingList && !Input";

// Notes are saved this long after the last key, and the page says so for a while.
const SAVE_AFTER: Duration = Duration::from_millis(800);
const SAID_SAVED: Duration = Duration::from_secs(2);
// Parts of a meeting's page that show although they are empty, by their key in `opened`.
const NOTES: &str = "notes";
const ACTIONS: &str = "actions";

pub(super) fn bindings() -> Vec<KeyBinding> {
    vec![
        KeyBinding::new("j", NextRow, Some(LIST_ONLY)),
        KeyBinding::new("down", NextRow, Some(CONTEXT)),
        KeyBinding::new("k", PrevRow, Some(LIST_ONLY)),
        KeyBinding::new("up", PrevRow, Some(CONTEXT)),
        KeyBinding::new("enter", OpenRow, Some(CONTEXT)),
        KeyBinding::new("/", SearchMeetings, Some(LIST_ONLY)),
        KeyBinding::new("escape", Back, Some(CONTEXT)),
        KeyBinding::new("escape", Back, Some(PAGE_CONTEXT)),
    ]
}

pub fn init(cx: &mut App) {
    cx.bind_keys(bindings());
}

#[derive(Clone, PartialEq, Eq, Hash)]
pub enum View {
    List,
    // A meeting by its row key.
    Meeting(String),
    // Another tab of a meeting that is over.
    Part(String, Part),
    Person(String),
}

pub enum Transcript {
    Loading,
    Text(Option<String>),
    Failed(String),
}

pub struct Meetings {
    hub: Entity<Hub>,
    pub focus: FocusHandle,
    pub view: View,
    back: Vec<View>,
    // The groups that showed all their rows and the scroll place of the pages left, for the way back.
    left: HashMap<View, (HashSet<String>, Top)>,
    // Another page opened what shows: Escape then steps back as ⌘[ does, until the list shows.
    pub visiting: bool,
    // The search of the lists, and their filter.
    search: Entity<InputState>,
    narrow: Narrow,
    // The room the page has, as the window says it.
    pub room: Pixels,
    log: Memo<(u64, i64), Log>,
    // What the page of a meeting that is over keeps.
    after: After,
    mode: Mode,
    load: LoadView,
    week: WeekView,
    topics: TopicsView,
    topic_heard: Entity<Heard>,
    // The file of the topics that an older version kept on this Mac, until they moved.
    old_topics: Option<PathBuf>,
    // The routine meetings that show, and the groups that were folded or opened.
    folds: HashSet<String>,
    turned: HashSet<String>,
    // The decision that may have changed, while the question about it is open.
    changed: Option<(String, String)>,
    // The meetings you joined, and those you said are over.
    joined: HashSet<String>,
    over: HashSet<String>,
    // New notes that have no words yet, so that the hub does not know them.
    blank: Option<Row>,
    // The agenda that was written last, until its row has it.
    agenda: Option<(String, String)>,
    talk_open: bool,
    deleting: bool,
    cursor: Option<String>,
    list: LongList,
    // The rows of the open meeting, series or person.
    page: LongList,
    // The groups that show all their rows, and the empty parts that show.
    opened: HashSet<String>,
    // What the views compute from all rows, by the hub's stamp and what they show.
    shown: Memo<Shown, Vec<tabs::Group>>,
    in_series: Memo<u64, HashSet<String>>,
    counts: Memo<u64, HashMap<String, ActionCount>>,
    prep: Memo<((u64, i64), String), Prep>,
    person: Memo<((u64, i64), String), Person>,
    said: Memo<(String, usize, String), Said>,
    // Who the open meeting's points can be raised with.
    near: Memo<((u64, i64), String), Vec<String>>,
    heard: Entity<Heard>,
    // The fields that add an action to the open meeting and a point for the open person.
    action: Field<InputState>,
    point: Field<InputState>,
    // The field that adds a point to talk about, and the name of new notes.
    talking: Field<InputState>,
    titled: Field<TextareaState>,
    notes: Field<TextareaState>,
    // The text to everybody, and its save that waits for a pause in the typing.
    draft: Field<TextareaState>,
    draft_due: Option<Task<()>>,
    notes_for: Option<String>,
    // The save that waits for a pause in the typing, and how long "Saved" still shows.
    notes_due: Option<Task<()>>,
    saved: Option<Task<()>>,
    transcript: Option<(String, Transcript)>,
    transcript_query: Entity<InputState>,
    // Scroll to the first line with these words once the transcript is there.
    jump: Option<String>,
    // The decision the meeting was opened at, until its mark fades.
    marked: Option<(String, Task<()>)>,
    note: Note,
    _subs: Vec<Subscription>,
    _tick: Entity<Every>,
}

impl EventEmitter<OpenTask> for Meetings {}
impl EventEmitter<Open> for Meetings {}
impl EventEmitter<StepBack> for Meetings {}

// Asks the shell to go back to the place before.
pub struct StepBack;

// Asks Mordin, once the words are sent there with a press.
pub struct AskMordin {
    pub words: String,
    // None leaves the words in the box to go on with.
    pub profile: Option<String>,
}

impl EventEmitter<AskMordin> for Meetings {}

impl Meetings {
    pub fn new(hub: Entity<Hub>, dir: &Path, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search meetings..."));
        let notes = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(2, 200)
                .placeholder("Write notes...")
        });
        let (transcript_query, transcript_sub) = Self::transcript_field(window, cx);
        let (draft, draft_sub) = Self::draft_field(window, cx);
        let action =
            cx.new(|cx| InputState::new(window, cx).placeholder("Add an action, like: send the slides friday"));
        let point = cx.new(|cx| InputState::new(window, cx).placeholder("Add a point for your next meeting"));
        let talking = cx.new(|cx| InputState::new(window, cx).placeholder("What do you want to talk about?"));
        let titled = cx.new(|cx| TextareaState::new(window, cx).auto_grow(1, 4).placeholder("New notes"));
        let heard = cx.new(|_| Heard::new(hub.clone()));
        let topic_heard = cx.new(|_| Heard::new(hub.clone()));
        let subs = vec![
            transcript_sub,
            draft_sub,
            cx.observe(&heard, |_, _, cx| cx.notify()),
            cx.observe(&topic_heard, |_, _, cx| cx.notify()),
            cx.subscribe_in(&action, window, |m, _, ev: &InputEvent, window, cx| match ev {
                InputEvent::PressEnter { .. } => m.add_action(window, cx),
                InputEvent::Blur => m.action.stash(cx),
                _ => {}
            }),
            cx.subscribe_in(&talking, window, |m, _, ev: &InputEvent, window, cx| match ev {
                InputEvent::PressEnter { .. } => m.add_talk(window, cx),
                InputEvent::Blur => m.talking.stash(cx),
                _ => {}
            }),
            cx.subscribe(&titled, |m, _, ev: &InputEvent, cx| match ev {
                InputEvent::Change => m.notes_typed(cx),
                InputEvent::Blur => m.save_title(cx),
                _ => {}
            }),
            cx.subscribe_in(&point, window, |m, _, ev: &InputEvent, window, cx| match ev {
                InputEvent::PressEnter { .. } => m.add_point(window, cx),
                InputEvent::Blur => m.point.stash(cx),
                _ => {}
            }),
            cx.observe_in(&hub, window, |m, _, window, cx| {
                if let Some(row) = m.noted(cx) {
                    m.notes.follow(text(&row, "notes"), window, cx);
                    m.titled.follow(text(&row, "title"), window, cx);
                }
                m.follow_draft(window, cx);
                m.check_change(cx);
                m.agenda_landed(cx);
                m.move_topics(cx);
                cx.notify();
            }),
            cx.subscribe(&search, |m, _, ev: &InputEvent, cx| {
                if let InputEvent::Change = ev {
                    m.narrowed(cx);
                }
            }),
            cx.subscribe(&notes, |m, _, ev: &InputEvent, cx| match ev {
                InputEvent::Change => m.notes_typed(cx),
                InputEvent::Blur => m.save_notes(cx),
                _ => {}
            }),
        ];
        let tick = wake::every(Duration::from_secs(60), Scope::Page(Page::Meetings), cx, |_, cx| {
            cx.notify()
        });
        Self {
            hub,
            focus: cx.focus_handle(),
            view: View::List,
            back: Vec::new(),
            left: HashMap::new(),
            visiting: false,
            search,
            narrow: Narrow::default(),
            room: px(1200.),
            log: Memo::default(),
            after: After::default(),
            mode: Mode::List,
            load: LoadView::default(),
            week: WeekView::default(),
            topics: TopicsView::default(),
            topic_heard,
            old_topics: Some(dir.join(topics::FILE)).filter(|f| f.exists()),
            folds: HashSet::new(),
            turned: HashSet::new(),
            changed: None,
            joined: HashSet::new(),
            over: HashSet::new(),
            blank: None,
            agenda: None,
            talk_open: false,
            deleting: false,
            cursor: None,
            list: LongList::default(),
            page: LongList::default(),
            opened: HashSet::new(),
            shown: Memo::default(),
            in_series: Memo::default(),
            counts: Memo::default(),
            prep: Memo::default(),
            person: Memo::default(),
            said: Memo::default(),
            near: Memo::default(),
            heard,
            action: Field::new(action),
            point: Field::new(point),
            talking: Field::new(talking),
            titled: Field::new(titled),
            notes: Field::new(notes),
            draft: Field::new(draft),
            draft_due: None,
            notes_for: None,
            notes_due: None,
            saved: None,
            transcript: None,
            transcript_query,
            jump: None,
            marked: None,
            note: Note::default(),
            _subs: subs,
            _tick: tick,
        }
    }

    // What hears the keys: the calendar over the page, else the page.
    pub fn takes_keys(&self, cx: &App) -> FocusHandle {
        let dates = self.narrow.dating.as_ref().map(|d| d.0.read(cx).focus.clone());
        dates.unwrap_or_else(|| self.focus.clone())
    }

    fn meetings<'a>(&self, cx: &'a App) -> &'a [Row] {
        self.hub.read(cx).rows("meetings")
    }

    fn items<'a>(&self, cx: &'a App) -> &'a [Row] {
        self.hub.read(cx).rows("items")
    }

    fn series_keys(&self, cx: &App) -> Rc<HashSet<String>> {
        self.in_series
            .get(self.hub.read(cx).rev, || rules::in_series(self.meetings(cx)))
    }

    fn is_series(&self, m: &Row, cx: &App) -> bool {
        self.series_keys(cx).contains(&key(m))
    }

    // How many actions came out of each meeting, by its key.
    fn counts(&self, cx: &App) -> Rc<HashMap<String, ActionCount>> {
        self.counts
            .get(self.hub.read(cx).rev, || rules::action_counts(self.items(cx)))
    }

    pub fn find(&self, k: &str, cx: &App) -> Option<Row> {
        let there = live(self.hub.read(cx).rows("meetings")).find(|m| key(m) == k);
        there.or(self.blank.as_ref().filter(|m| key(m) == k)).cloned()
    }

    pub fn go(&mut self, view: View, window: &mut Window, cx: &mut Context<Self>) {
        self.save_typed(cx);
        // The list marks the meeting on the way back, also one that another page opened.
        if let View::Meeting(k) = &view
            && self.cursor.as_ref().is_none_or(|c| !c.contains(k.as_str()))
        {
            self.cursor = Some(k.clone());
        }
        if self.view != view {
            self.leave();
            self.left.remove(&view);
            self.back.push(std::mem::replace(&mut self.view, view));
        }
        self.enter(window, cx);
    }

    fn leave(&mut self) {
        if self.view != View::List {
            let left = (self.opened.clone(), self.page.at());
            self.left.insert(self.view.clone(), left);
        }
    }

    // Shows the page as it was left.
    fn restore(&mut self) {
        if let Some((opened, top)) = self.left.get(&self.view) {
            self.opened.extend(opened.iter().cloned());
            self.page.put(*top);
        }
    }

    fn enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.view == View::List {
            self.visiting = false;
        }
        self.after.left();
        self.transcript_query.update(cx, |i, cx| i.set_value("", window, cx));
        self.page.top();
        self.opened.clear();
        self.jump = None;
        self.marked = None;
        self.notes_due = None;
        self.saved = None;
        self.talk_open = false;
        self.deleting = false;
        self.changed = None;
        self.note.clear();
        self.mark_raised(cx);
        match &self.view {
            View::Meeting(k) | View::Part(k, _) => {
                self.action.fill(format!("meeting:{k}:action"), "", window, cx);
                self.talking.fill(format!("meeting:{k}:talk"), "", window, cx);
            }
            View::Person(name) => self.point.fill(format!("person:{name}:point"), "", window, cx),
            _ => {}
        }
        if let Some(m) = self.open_key().and_then(|k| self.find(k, cx)) {
            let k = key(&m);
            // The same meeting again, as from another tab: the row may not have what was typed just now.
            let (notes, title) = (format!("meeting:{k}:notes"), format!("meeting:{k}:title"));
            if self.notes.key() == notes {
                self.notes.follow(text(&m, "notes"), window, cx);
                self.titled.follow(text(&m, "title"), window, cx);
            } else {
                self.notes.fill(notes, text(&m, "notes"), window, cx);
                self.titled.fill(title, text(&m, "title"), window, cx);
            }
            self.notes_for = Some(k);
            self.keep_notes(cx);
            if self.reads_transcript() {
                self.want_transcript(&m, cx);
            }
        } else {
            self.notes_for = None;
        }
        self.fill_draft(window, cx);
        self.focus.focus(window, cx);
        cx.notify();
    }

    pub fn open_meeting(&mut self, m: &Row, window: &mut Window, cx: &mut Context<Self>) {
        self.go(View::Meeting(key(m)), window, cx);
    }

    // Opens a meeting by key, at the first line of its transcript with the words of a hit there.
    pub fn open_at(&mut self, k: String, said: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let m = self.find(&k, cx);
        self.go(View::Meeting(k.clone()), window, cx);
        if let (Some(_), Some(words)) = (m, said) {
            self.go(View::Part(k, Part::Transcript), window, cx);
            self.transcript_query
                .update(cx, |i, cx| i.set_value(words.clone(), window, cx));
            self.jump = Some(words);
        }
    }

    pub fn back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.save_typed(cx);
        if self.view == View::List {
            if self.narrow.finding {
                self.stop_finding(window, cx);
            } else if self.mode != Mode::List {
                self.set_mode(
                    if self.mode == Mode::Load {
                        Mode::Week
                    } else {
                        Mode::List
                    },
                    cx,
                );
            }
        } else {
            self.leave();
            self.view = self.back.pop().unwrap_or(View::List);
        }
        self.enter(window, cx);
        self.restore();
    }

    // Goes to one of the pages over this one, as it was left when this one was opened from it.
    pub(super) fn up_to(&mut self, to: &View, window: &mut Window, cx: &mut Context<Self>) {
        let at = self.back.iter().rposition(|v| v == to);
        if at.is_none() && *to != View::List {
            return self.go(to.clone(), window, cx);
        }
        self.save_typed(cx);
        self.leave();
        self.back.truncate(at.unwrap_or(0));
        self.view = to.clone();
        self.enter(window, cx);
        self.restore();
    }

    // Where back leads: the list by name, any other view as plain Back.
    pub fn back_label(&self) -> &'static str {
        match self.back.last() {
            None | Some(View::List) => "Meetings",
            Some(_) => "Back",
        }
    }

    fn back_key(&mut self, _: &Back, window: &mut Window, cx: &mut Context<Self>) {
        self.escape(window, cx);
    }

    fn escape(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.visiting {
            return self.back(window, cx);
        }
        self.save_typed(cx);
        cx.emit(StepBack);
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

    fn next_row(&mut self, _: &NextRow, _: &mut Window, cx: &mut Context<Self>) {
        self.step(1, cx);
    }

    fn prev_row(&mut self, _: &PrevRow, _: &mut Window, cx: &mut Context<Self>) {
        self.step(-1, cx);
    }

    fn open_row(&mut self, _: &OpenRow, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(k) = self.cursor.clone() {
            self.open_key_row(&k, window, cx);
        }
    }

    fn toggle_fold(&mut self, k: String, cx: &mut Context<Self>) {
        if !self.folds.remove(&k) {
            self.folds.insert(k);
        }
        cx.notify();
    }

    fn say(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        self.note.say(text, Vec::new());
        cx.notify();
    }

    // The meeting whose notes the field shows.
    fn noted(&self, cx: &App) -> Option<Row> {
        self.find(self.notes_for.as_ref()?, cx)
    }

    fn settle_notes(&mut self, pick: Pick, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(m) = self.noted(cx) {
            self.notes.settle(text(&m, "notes"), pick, window, cx);
            self.save_notes(cx);
            cx.notify();
        }
    }

    // Saves the notes and keeps what the add fields have, before the page is left or the app quits.
    pub fn save_typed(&mut self, cx: &mut Context<Self>) {
        self.save_title(cx);
        self.save_notes(cx);
        self.save_draft(cx);
        self.action.stash(cx);
        self.talking.stash(cx);
        self.point.stash(cx);
    }

    // Notes with text stay on the page, also while they are emptied.
    fn keep_notes(&mut self, cx: &App) {
        if !self.notes.text(cx).trim().is_empty() {
            self.opened.insert(NOTES.into());
        }
    }

    fn notes_typed(&mut self, cx: &mut Context<Self>) {
        self.keep_notes(cx);
        self.saved = None;
        self.notes_due = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SAVE_AFTER).await;
            let _ = this.update(cx, |p, cx| {
                p.save_title(cx);
                p.save_notes(cx);
            });
        }));
        cx.notify();
    }

    fn save_notes(&mut self, cx: &mut Context<Self>) {
        let Some(m) = self.noted(cx) else {
            return;
        };
        let Some(typed) = self.notes.take(text(&m, "notes"), str::to_string, cx) else {
            return;
        };
        self.write_meeting(m, json!({ "notes": typed }), cx);
        self.saved = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SAID_SAVED).await;
            let _ = this.update(cx, |p, cx| {
                p.saved = None;
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn use_template(&mut self, k: &str, window: &mut Window, cx: &mut Context<Self>) {
        let body = text::notes_template_text(k);
        self.notes.input.update(cx, |n, cx| {
            n.set_value(body, window, cx);
            n.focus(window, cx);
        });
        // Text set by the app is not heard as typed.
        self.notes_typed(cx);
    }

    fn copy(&mut self, body: String, what: &str, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(body));
        self.say(format!("{what} copied"), cx);
    }

    // Loads it unless it is there.
    fn want_transcript(&mut self, m: &Row, cx: &mut Context<Self>) {
        let k = key(m);
        let loaded = self
            .transcript
            .as_ref()
            .is_some_and(|(at, t)| *at == k && !matches!(t, Transcript::Failed(_)));
        if !loaded {
            self.load_transcript(m, cx);
        }
    }

    fn load_transcript(&mut self, m: &Row, cx: &mut Context<Self>) {
        let k = key(m);
        self.transcript = Some((k.clone(), Transcript::Loading));
        let api = self.hub.read(cx).api();
        let (profile, id) = (text(m, "profile").to_string(), text(m, "id").to_string());
        cx.spawn(async move |this, cx| {
            let got = cx
                .background_spawn(async move { api.hub_transcript(&profile, &id) })
                .await;
            let _ = this.update(cx, |p, cx| {
                if p.transcript.as_ref().is_some_and(|(at, _)| *at == k) {
                    p.transcript = Some((
                        k,
                        match got {
                            Ok(t) => Transcript::Text(t),
                            Err(e) => Transcript::Failed(e),
                        },
                    ));
                    cx.notify();
                }
            });
        })
        .detach();
    }

    // What shows, for Back and Forward.
    pub fn place(&self) -> Spot {
        match &self.view {
            View::List if self.mode == Mode::List => Spot::new(&[], self.list.at()),
            View::List => Spot::new(&["mode", self.mode.label()], self.list.at()),
            View::Meeting(k) => Spot::new(&["meeting", k], self.page.at()),
            View::Part(k, part) => Spot::new(&["part", k, part.code()], self.page.at()),
            View::Person(name) => Spot::new(&["person", name], self.page.at()),
        }
    }

    // Shows that again; false when it is gone.
    pub fn go_to(&mut self, spot: &Spot, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let mut mode = Mode::List;
        let view = match spot.parts().as_slice() {
            [] => View::List,
            ["mode", label] => {
                mode = Mode::ALL.into_iter().find(|m| m.label() == *label).unwrap_or(mode);
                View::List
            }
            ["meeting", k] if self.find(k, cx).is_some() => View::Meeting((*k).to_owned()),
            ["part", k, code] if self.find(k, cx).is_some() => match Part::of(code) {
                Some(part) => View::Part((*k).to_owned(), part),
                None => return false,
            },
            ["person", name] => View::Person((*name).to_owned()),
            _ => return false,
        };
        if view == View::List && self.mode != mode {
            self.set_mode(mode, cx);
        }
        if self.view != view {
            self.save_typed(cx);
            self.leave();
            self.view = view;
            self.back.clear();
            self.enter(window, cx);
            self.restore();
        }
        let list = if self.view == View::List {
            &self.list
        } else {
            &self.page
        };
        list.put(spot.top);
        cx.notify();
        true
    }

    // What a chat reads of it: the open meeting, series or person, else the list that shows.
    pub fn page_text(&self, cx: &App) -> PageText {
        let page = PageText::new("Meetings");
        let blocks = |mut page: PageText, blocks: &[&Block]| {
            for b in blocks {
                let line = |l: &modes::Line| [l.label.as_str(), l.meta.as_str()].join(" | ");
                page = page.list(&b.label, b.lines.iter().map(line));
            }
            page
        };
        match &self.view {
            View::Meeting(k) | View::Part(k, _) => {
                let Some(m) = self.find(k, cx) else { return page };
                let actions = rules::actions_of(self.hub.read(cx).rows("items"), &m);
                let page = page
                    .on(&crate::hub::rows::meeting_title(&m))
                    .line(page_text::ids(&m))
                    .fact("Starts", page_text::date(at_time(m.get("starts_at"))))
                    .fact("Ends", page_text::date(at_time(m.get("ends_at"))))
                    .fact("People", text(&m, "people"))
                    .fact("Notes", self.notes.text(cx))
                    .fact("Summary", text(&m, "summary"))
                    .fact("Decisions", text(&m, "decisions"))
                    .list("Actions", actions.iter().map(page_text::row));
                match self
                    .transcript
                    .as_ref()
                    .filter(|(of, _)| self.reads_transcript() && of == k)
                {
                    Some((_, Transcript::Text(Some(t)))) => page.fact("Transcript", t),
                    _ => page,
                }
            }
            View::Person(name) => {
                let who = self.person_of(name, cx);
                let all: Vec<&Block> = who.between.iter().chain([&who.claims]).collect();
                blocks(page.on(name), &all)
            }
            View::List => {
                let page = page.on(self.mode.label()).fact("Search", self.query(cx));
                self.listed(cx)
                    .into_iter()
                    .fold(page, |page, (label, rows)| page.list(&label, rows))
            }
        }
    }

    pub fn bridge_state(&self, cx: &App) -> Value {
        let view = match &self.view {
            View::List => json!({ "kind": "list" }),
            View::Meeting(k) | View::Part(k, _) => {
                let m = self.find(k, cx);
                let part = match &self.view {
                    View::Part(_, part) => Some(part.code()),
                    _ => None,
                };
                json!({
                    "kind": "meeting",
                    "part": part,
                    "after": self.after_state(k, cx),
                    "key": k,
                    "title": m.as_ref().map(crate::hub::rows::meeting_title),
                    "state": m.as_ref().map(|m| rules::meeting_state(m, now_ms()).name()),
                    "notes": self.notes.text(cx),
                    "transcript": self.reads_transcript().then(|| match self.transcript.as_ref().map(|t| &t.1) {
                        Some(Transcript::Text(Some(t))) => json!(t.len()),
                        Some(Transcript::Text(None)) => json!("none"),
                        Some(Transcript::Failed(e)) => json!(e),
                        _ => json!("loading"),
                    }),
                })
            }
            View::Person(name) => json!({ "kind": "person", "name": name }),
        };
        let block = |b: &Block| {
            json!({
                "label": b.label,
                "rows": b.lines.iter().map(|l| format!("{} | {}", l.label, l.meta)).collect::<Vec<_>>(),
            })
        };
        let blocks: Vec<Value> = match &self.view {
            View::Person(name) => {
                let who = self.person_of(name, cx);
                who.between.iter().chain([&who.claims]).map(block).collect()
            }
            _ => Vec::new(),
        };
        let sections: Vec<Value> = if self.view == View::List {
            let listed = self.listed(cx).into_iter();
            listed
                .map(|(label, rows)| json!({ "label": label, "rows": rows }))
                .collect()
        } else {
            Vec::new()
        };
        json!({
            "view": view,
            "mode": self.mode.label(),
            "blocks": blocks,
            "query": self.query(cx),
            "sections": sections,
            "cursor": self.cursor,
            "note": self.note.text,
            "undo": self.note.can_undo(),
            "heard": self.heard.read(cx).hits(&self.words(cx)).len(),
            "unheard": self.heard.read(cx).failed,
            "typed": { "action": self.action.text(cx), "point": self.point.text(cx) },
        })
    }
}
