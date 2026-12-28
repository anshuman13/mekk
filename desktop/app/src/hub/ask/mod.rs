// The one conversation with Mordin: a question gets its answer here, a typed task says where it went, and a longer job shows
// its steps, asks back and can be stopped. The phone has the same thread. `thread.rs` reads its rows, view.rs draws it and
// voice.rs writes what you say in the field.
pub mod rules;
mod thread;
mod view;
mod voice;

use std::time::Duration;

use gpui_kit::component::input::{InputEvent, InputState, TextareaState};
use gpui_kit::prelude::*;
use gpui_kit::*;
use hubstore::sync::{Row, text};
use serde_json::{Value, json};

use super::Hub;
use super::home::{Go, OpenTask, Said, sentence};
use super::rows::key;
use super::search::Open;
use super::tasks::actions;
use super::tasks::add::side_of;
use super::tasks::capture::{Capture, parse_capture};
use super::undo::{Back, Change};
use super::wiki::AskChat;
use crate::page_text::PageText;
use crate::shell::history::{Spot, Top};
use crate::shell::wake::{self, Every, Scope};
use crate::store::{ASK, Drafts};
use crate::time::{local, now_ms};
use rules::is_question;
pub use view::Lately;
use voice::Voice;

// How often the hub is asked for news while something runs.
const ASKS: Duration = Duration::from_secs(2);
const HINT: &str = "Ask Mordin, or write a task...";
const HINT_ABOUT: &str = "Ask Mordin about this";
// How many messages show, and how many more with each press.
const SHOWN: usize = 50;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Task,
    Ask,
}

// Tasks that were taken off the list here, each with its words, until the page is left.
struct Taken {
    at: i64,
    words: String,
    changes: Vec<Change>,
}

// What is open on the page: `task:<id>`, `meeting:<id>` or `page:<id>`, and whose it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct About {
    pub what: String,
    pub profile: String,
}

// The keys go back to the page.
pub struct Leave;

// Opens a new session with this in its box.
pub struct StartSession(pub String);

pub struct Talk {
    hub: Entity<Hub>,
    drafts: Entity<Drafts>,
    pub focus: FocusHandle,
    input: Entity<TextareaState>,
    search: Entity<InputState>,
    finding: bool,
    // It stands at the foot of another page, whose open item a question is about.
    pub within: bool,
    // That page is Home, which shows what was said itself.
    pub home: bool,
    pub about: Option<About>,
    // The messages show over the box there.
    unfolded: bool,
    // The words in the empty field.
    hint: &'static str,
    // Whether the text is a task or a question, once it was picked.
    mode: Option<Mode>,
    // Only work or personal shows and is asked, None for both.
    side: Option<&'static str>,
    // The words that were read as a time and are none.
    off: Option<String>,
    taken: Vec<Taken>,
    shown: usize,
    // How many messages there were, to follow the newest.
    seen: usize,
    voice: Option<Voice>,
    note: Option<String>,
    scroll: ScrollHandle,
    _subs: Vec<Subscription>,
    _tick: Entity<Every>,
}

impl EventEmitter<AskChat> for Talk {}
impl EventEmitter<OpenTask> for Talk {}
impl EventEmitter<Open> for Talk {}
impl EventEmitter<Go> for Talk {}
impl EventEmitter<Said> for Talk {}
impl EventEmitter<StartSession> for Talk {}
impl EventEmitter<Leave> for Talk {}

impl Talk {
    pub fn new(hub: Entity<Hub>, drafts: Entity<Drafts>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .submit_on_enter(true)
                .auto_grow(1, 8)
                .placeholder(HINT)
        });
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search in what was said"));
        let text = drafts.read(cx).get(ASK).to_owned();
        input.update(cx, |i, cx| i.set_value(text, window, cx));
        let tick = wake::every(ASKS, Scope::Talk, cx, |t, cx| {
            if thread::is_busy(t.hub.read(cx).rows("thread"), now_ms()) {
                t.hub.update(cx, |h, cx| h.sync(cx));
            }
        });
        let subs = vec![
            cx.observe(&hub, |_, _, cx| cx.notify()),
            cx.subscribe_in(&input, window, |t, _, ev: &InputEvent, window, cx| match ev {
                InputEvent::PressEnter { secondary: false, .. } => t.submit(window, cx),
                InputEvent::Change => {
                    t.keep(cx);
                    if t.typed(cx).is_empty() {
                        t.mode = None;
                        t.off = None;
                    }
                    cx.notify();
                }
                InputEvent::Focus => t.unfold(cx),
                _ => {}
            }),
            cx.subscribe(&search, |_, _, ev: &InputEvent, cx| {
                if matches!(ev, InputEvent::Change) {
                    cx.notify();
                }
            }),
        ];
        Self {
            hub,
            drafts,
            focus: cx.focus_handle(),
            input,
            search,
            finding: false,
            within: false,
            home: false,
            about: None,
            unfolded: false,
            hint: HINT,
            mode: None,
            side: None,
            off: None,
            taken: Vec::new(),
            shown: SHOWN,
            seen: 0,
            voice: None,
            note: None,
            scroll: ScrollHandle::new(),
            _subs: subs,
            _tick: tick,
        }
    }

    fn unfold(&mut self, cx: &mut Context<Self>) {
        if !self.unfolded {
            self.unfolded = true;
            self.scroll.scroll_to_bottom();
            cx.notify();
        }
    }

    fn fold(&mut self, cx: &mut Context<Self>) {
        self.unfolded = false;
        self.voice = None;
        cx.emit(Leave);
        cx.notify();
    }

    // On another page there is no button for it, so all shows there.
    fn side(&self) -> Option<&'static str> {
        self.side.filter(|_| !self.within)
    }

    fn about(&self) -> Option<&About> {
        self.about.as_ref().filter(|_| self.within)
    }

    pub fn focus_field(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.unfold(cx);
        self.input.update(cx, |i, cx| i.focus(window, cx));
    }

    // Words from the command menu, put after what stands in the box. They are sent only with a press.
    pub fn type_words(&mut self, words: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.mode = Some(Mode::Ask);
        self.input.update(cx, |i, cx| i.insert(words.to_owned(), window, cx));
        self.focus_field(window, cx);
        cx.notify();
    }

    // The microphone closes with the page, and what was taken off the list is gone.
    pub fn left(&mut self, cx: &mut Context<Self>) {
        self.voice = None;
        self.taken.clear();
        self.note = None;
        cx.notify();
    }

    fn keep(&self, cx: &mut Context<Self>) {
        let text = self.input.read(cx).value().to_string();
        self.drafts.update(cx, |d, cx| {
            if d.set(ASK, &text) {
                d.save_soon(cx);
            }
        });
    }

    fn typed(&self, cx: &App) -> String {
        self.input.read(cx).value().trim().to_string()
    }

    // A job that waits takes the text as its answer, unless something else was picked or is open on the page.
    fn job(&self, cx: &App) -> Option<Row> {
        thread::waiting_job(self.hub.read(cx).rows("thread")).filter(|_| self.mode.is_none() && self.about().is_none())
    }

    fn mode(&self, cx: &App) -> Mode {
        self.mode.unwrap_or_else(|| {
            if self.about().is_some() || is_question(&self.typed(cx)) {
                Mode::Ask
            } else {
                Mode::Task
            }
        })
    }

    fn profile(&self, cx: &App) -> String {
        if let Some(about) = self.about() {
            return about.profile.clone();
        }
        self.side()
            .map_or_else(|| side_of(&self.typed(cx), self.hub.read(cx)), str::to_owned)
    }

    fn read(&self, typed: &str) -> Capture {
        parse_capture(typed, self.off.as_deref(), &local(now_ms()))
    }

    fn apply(&self, changes: &[Change], cx: &mut Context<Self>) {
        self.hub.update(cx, |h, cx| h.apply(changes, cx));
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.typed(cx);
        if typed.is_empty() {
            return;
        }
        self.voice = None;
        self.note = None;
        if let Some(job) = self.job(cx) {
            self.apply(&[thread::answer(&job, &typed)], cx);
        } else if self.mode(cx) == Mode::Ask {
            self.ask(&typed, &self.profile(cx), cx);
        } else {
            self.add(&typed, cx);
        }
        self.mode = None;
        self.off = None;
        self.input.update(cx, |i, cx| i.set_value("", window, cx));
        self.keep(cx);
        self.scroll.scroll_to_bottom();
        cx.notify();
    }

    pub fn ask(&mut self, words: &str, profile: &str, cx: &mut Context<Self>) {
        let about = self.about().filter(|a| a.profile == profile).map(|a| a.what.clone());
        self.apply(&[thread::question(words, profile, about, now_ms())], cx);
        self.unfold(cx);
    }

    // The task and the message over it.
    fn add(&mut self, typed: &str, cx: &mut Context<Self>) {
        let deed = actions::add(self.read(typed), &self.profile(cx), now_ms());
        let said = deed.changes.first().map(|c| thread::task_said(&c.row, typed));
        let changes: Vec<Change> = deed.changes.into_iter().chain(said).collect();
        self.apply(&changes, cx);
    }

    // A typed task leaves the list, with its words here and Put it back.
    fn take_off(&mut self, said: &Row, task: &Row, cx: &mut Context<Self>) {
        let gone = |table, r: &Row| Change::new(table, r, json!({ "deleted": 1 }));
        let changes = vec![gone("items", task), gone("thread", said)];
        self.apply(&changes, cx);
        self.taken.push(Taken {
            at: thread::at_of(said),
            words: text(said, "text").to_owned(),
            changes,
        });
        cx.notify();
    }

    fn put_back(&mut self, at: i64, cx: &mut Context<Self>) {
        let Some(i) = self.taken.iter().position(|t| t.at == at) else {
            return;
        };
        let back: Vec<Change> = self.taken.remove(i).changes;
        let back = back.into_iter().map(|c| Change {
            patch: super::undo::obj(json!({ "deleted": 0 })),
            ..c
        });
        self.apply(&back.collect::<Vec<_>>(), cx);
        cx.notify();
    }

    // A question that is not sent yet goes back in the field.
    fn unsend(&mut self, r: &Row, window: &mut Window, cx: &mut Context<Self>) {
        self.apply(&[Change::new("thread", r, json!({ "deleted": 1 }))], cx);
        let words = text(r, "text").to_owned();
        let now = self.typed(cx);
        let words = if now.is_empty() {
            words
        } else {
            format!("{words}\n{now}")
        };
        self.input.update(cx, |i, cx| {
            i.set_value(words, window, cx);
            i.focus(window, cx);
        });
        self.keep(cx);
        cx.notify();
    }

    // The result of a job as a task. The job keeps its id, so it is offered once.
    fn make_task(&mut self, r: &Row, cx: &mut Context<Self>) {
        let job = thread::job_of(r);
        let new = Capture {
            title: thread::job_title(r, &job),
            ..Capture::default()
        };
        let mut deed = actions::add(new, text(r, "profile"), now_ms());
        let Some(task) = deed.changes.first_mut() else { return };
        task.patch.insert("text".into(), json!(text(r, "answer")));
        let id = text(&task.row, "id").to_owned();
        deed.changes.push(thread::set(r, json!({ "item_id": id })));
        self.apply(&deed.changes, cx);
        let (hub, changes) = (self.hub.downgrade(), deed.changes);
        let back: Back = std::rc::Rc::new(move |cx: &mut App| {
            let _ = hub.update(cx, |hub, cx| hub.take_back(changes.clone(), cx));
        });
        cx.emit(Said {
            text: deed.said,
            back: Some(back),
        });
    }

    // Puts a name in the text, such as of a meeting to point to.
    fn insert(&mut self, words: &str, window: &mut Window, cx: &mut Context<Self>) {
        let now = self.input.read(cx).value().trim_end().to_string();
        let gap = if now.is_empty() { "" } else { " " };
        self.input.update(cx, |i, cx| {
            i.set_value(format!("{now}{gap}“{words}” "), window, cx);
            i.focus(window, cx);
        });
        self.keep(cx);
    }

    pub fn place(&self) -> Spot {
        Spot::new(&[], Top::default())
    }

    // What a chat reads of it.
    pub fn page_text(&self, cx: &App) -> PageText {
        let hub = self.hub.read(cx);
        let rows = thread::messages(hub.rows("thread"), hub.rows("items"), self.side());
        let last = rows.iter().rev().take(SHOWN).rev();
        let line = last.map(|r| [text(r, "text"), text(r, "state"), text(r, "answer")].join(" | "));
        PageText::new("Mordin").list("The conversation", line)
    }

    pub fn bridge_state(&self, cx: &App) -> Value {
        let typed = self.typed(cx);
        let hub = self.hub.read(cx);
        let rows = thread::messages(hub.rows("thread"), hub.rows("items"), self.side());
        json!({
            "text": typed,
            "mode": (!typed.is_empty()).then(|| if self.mode(cx) == Mode::Ask { "ask" } else { "task" }),
            "profile": (!typed.is_empty()).then(|| self.profile(cx)),
            "messages": rows.iter().map(|r| json!([key(r), text(r, "kind"), text(r, "state")])).collect::<Vec<_>>(),
            "about": self.about().map(|a| &a.what),
            "unfolded": self.within && self.unfolded,
            "listening": self.voice.is_some(),
            "note": self.note.as_deref().map(sentence),
        })
    }
}
