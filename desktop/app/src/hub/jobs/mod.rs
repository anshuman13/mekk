// Routines: the hub's scheduled jobs over the hub copy. The list by what they need of you (`view.rs`), the window for a
// new one with the menus that both it and a page have (`form.rs`), and a routine's own page (`page.rs`). Escape leaves a
// field, then goes back.
mod form;
mod page;
pub mod rules;
#[cfg(test)]
mod tests;
mod view;

use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::component::input::{InputEvent, InputState, TextareaState};
use gpui_kit::prelude::*;
use gpui_kit::*;
use hubstore::sync::{Row, edited, num, text};
use serde_json::{Map, Value, json};

use super::Hub;
use super::long::LongList;
use super::memo::Memo;
use super::memory::OpenSession;
use super::rows::{deleted, key};
use super::search::Open;
use super::wiki::AskChat;
use crate::held::{Field, Pick};
use crate::net::{ChatCron, Repo};
use crate::ops::data::McpRow;
use crate::page_text::{self, PageText};
use crate::shell::history::{PageScroll, Spot, Top};
use crate::shell::wake::{self, Every, Scope};
use crate::sidebar::Page;
use crate::store::{Changed, Store};
use crate::theme::keys;
use crate::time::{at_time, clock_text, now_ms};
use rules::{job_edits, job_name, parse_schedule, schedule_of};

actions!(jobs, [Back, New, RunNow, Switch, Remove, EditPrompt]);

const CONTEXT: &str = "Jobs";
const PAGE: &str = "JobPage";
const LIST_ONLY: &str = "Jobs && !Input";
const PAGE_ONLY: &str = "JobPage && !Input";
// How often to ask the hub while a run is on its way, so it is seen to start and to end.
const FOLLOW: Duration = Duration::from_secs(5);

pub fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("escape", Back, Some(CONTEXT)),
        KeyBinding::new("escape", Back, Some(PAGE)),
        KeyBinding::new("n", New, Some(LIST_ONLY)),
        KeyBinding::new("e", EditPrompt, Some(PAGE_ONLY)),
    ]);
    for on in [LIST_ONLY, PAGE_ONLY] {
        cx.bind_keys([
            KeyBinding::new("r", RunNow, Some(on)),
            KeyBinding::new("o", Switch, Some(on)),
            KeyBinding::new("backspace", Remove, Some(on)),
            KeyBinding::new("delete", Remove, Some(on)),
        ]);
    }
}

// A job with its own runs.
type JobRuns = (Row, Vec<Row>);

pub struct Jobs {
    hub: Entity<Hub>,
    pub focus: FocusHandle,
    // The open job by row key.
    open: Option<String>,
    name: Field<InputState>,
    prompt: Field<TextareaState>,
    time: Field<InputState>,
    custom: Field<InputState>,
    // On the open page: the name as a field, When as choices, and the parts that show all their rows.
    renaming: bool,
    when_open: bool,
    unfolded: bool,
    runs_open: HashSet<String>,
    // The window for a new one is open, with what was chosen in it and why it was not made.
    draft: Option<Row>,
    new_name: Field<InputState>,
    new_prompt: Field<TextareaState>,
    refused: Option<String>,
    // The menu of the window that is open.
    menu: Option<&'static str>,
    // One that was made just now, until the hub copy has it.
    made: Option<Row>,
    store: Entity<Store>,
    // How wide the page is.
    pub room: Pixels,
    // The checks and timers of open chats, and what a routine may use: the servers and the folders.
    front: bool,
    crons: Vec<ChatCron>,
    servers: Vec<McpRow>,
    repos: Vec<Repo>,
    folded: HashSet<&'static str>,
    // New words for the routine with this key, once Mordin was asked for them.
    fix: Option<(String, Fix)>,
    // The job Delete asks about.
    deleting: Option<Row>,
    note: Option<String>,
    // The job Run now was pressed for, with its last run then: the note about it goes once a newer one shows.
    asked: Option<(String, Option<String>)>,
    follow: Option<Entity<Every>>,
    undo: Option<(Row, Map<String, Value>)>,
    jobs: Memo<(u64, i64), Vec<JobRuns>>,
    list: LongList,
    // The open routine's page.
    page: PageScroll,
    _subs: Vec<Subscription>,
}

// What Mordin makes of a routine that failed.
#[derive(Clone)]
enum Fix {
    Reads,
    Words(String),
    Failed(String),
}

impl EventEmitter<Open> for Jobs {}
impl EventEmitter<OpenSession> for Jobs {}
impl EventEmitter<AskChat> for Jobs {}

#[derive(Clone, Copy)]
enum Part {
    Name,
    Prompt,
    Time,
    Custom,
}

fn last_run(j: &Row, runs: &[Row]) -> Option<String> {
    Some(text(rules::runs_of(runs, j).first()?, "id").to_string())
}

fn time_of(schedule: &str) -> String {
    parse_schedule(Some(schedule)).time
}

fn obj(v: Value) -> Map<String, Value> {
    v.as_object().cloned().unwrap_or_default()
}

impl Jobs {
    pub fn new(hub: Entity<Hub>, store: Entity<Store>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("Name"));
        let prompt = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(1, 20)
                .placeholder("List my issues that changed since yesterday and add a task for anything that needs me.")
        });
        let new_name = cx.new(|cx| InputState::new(window, cx).placeholder("Name, such as Watch the flour price"));
        let new_prompt = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(4, 12)
                .placeholder("What should it do, and what do you want to hear about?")
        });
        let time = cx.new(|cx| InputState::new(window, cx).placeholder("08:00"));
        let custom = cx.new(|cx| InputState::new(window, cx).placeholder("once 2027-01-04 09:00 or */15 8-17 * * 1-5"));
        let save_on = |ev: &InputEvent| matches!(ev, InputEvent::Blur | InputEvent::PressEnter { .. });
        let subs = vec![
            wake::on_front(cx, |j, page, cx| {
                j.front = page == Some(Page::Jobs);
                if j.front {
                    j.load_crons(cx);
                }
            }),
            cx.subscribe(&store, |j, _, changed: &Changed, cx| {
                if changed.live && j.front {
                    j.load_crons(cx);
                }
            }),
            cx.subscribe(&new_name, |_, _, ev: &InputEvent, cx| {
                if matches!(ev, InputEvent::Change) {
                    cx.notify();
                }
            }),
            cx.subscribe_in(&new_prompt, window, |j, _, ev: &InputEvent, window, cx| match ev {
                InputEvent::PressEnter { secondary: true, .. } => j.make(window, cx),
                InputEvent::Change => cx.notify(),
                _ => {}
            }),
            cx.observe_in(&hub, window, |j, _, window, cx| {
                j.follow(window, cx);
                j.follow_runs(cx);
                cx.notify();
            }),
            cx.subscribe_in(&name, window, move |j, _, ev: &InputEvent, window, cx| {
                if save_on(ev) {
                    j.save_text(cx);
                    if std::mem::take(&mut j.renaming) && !matches!(ev, InputEvent::Blur) {
                        j.focus.focus(window, cx);
                    }
                    cx.notify();
                }
            }),
            cx.subscribe(&prompt, |j, _, ev: &InputEvent, cx| {
                if matches!(ev, InputEvent::Blur) {
                    j.save_text(cx);
                }
            }),
            cx.subscribe(&time, move |j, _, ev: &InputEvent, cx| {
                if save_on(ev) {
                    j.save_time(cx);
                }
            }),
            cx.subscribe(&custom, move |j, _, ev: &InputEvent, cx| {
                if save_on(ev) {
                    j.save_custom(cx);
                }
            }),
        ];
        Self {
            hub,
            focus: cx.focus_handle(),
            open: None,
            name: Field::new(name),
            prompt: Field::new(prompt),
            time: Field::new(time),
            custom: Field::new(custom),
            renaming: false,
            when_open: false,
            unfolded: false,
            runs_open: HashSet::new(),
            draft: None,
            new_name: Field::new(new_name),
            new_prompt: Field::new(new_prompt),
            refused: None,
            menu: None,
            made: None,
            store,
            room: px(1200.),
            front: false,
            crons: Vec::new(),
            servers: Vec::new(),
            repos: Vec::new(),
            folded: HashSet::new(),
            fix: None,
            deleting: None,
            note: None,
            asked: None,
            follow: None,
            undo: None,
            jobs: Memo::default(),
            list: LongList::default(),
            page: PageScroll::default(),
            _subs: subs,
        }
    }

    fn rows<'a>(&self, table: &str, cx: &'a App) -> &'a [Row] {
        self.hub.read(cx).rows(table)
    }

    // The jobs in the order of the list, each with its own runs.
    pub fn jobs(&self, cx: &App) -> Rc<Vec<JobRuns>> {
        self.jobs.get(self.hub.read(cx).stamp(), || {
            let mut runs: HashMap<String, Vec<Row>> = HashMap::new();
            for r in self.rows("runs", cx) {
                let job = format!("{}:{}", text(r, "profile"), text(r, "job_id"));
                runs.entry(job).or_default().push(r.clone());
            }
            let jobs = self.rows("jobs", cx).iter().filter(|j| !deleted(j));
            let mut out: Vec<JobRuns> = jobs
                .map(|j| (j.clone(), runs.remove(&key(j)).unwrap_or_default()))
                .collect();
            let now = now_ms();
            out.sort_by_cached_key(|(j, runs)| rules::job_place(j, runs, now));
            out
        })
    }

    pub fn job(&self, cx: &App) -> Option<Row> {
        self.find(self.open.as_ref()?, cx)
    }

    fn find(&self, k: &str, cx: &App) -> Option<Row> {
        let row = self.rows("jobs", cx).iter().find(|j| key(j) == k);
        let new = self.made.as_ref().filter(|j| key(j) == k);
        row.or(new).filter(|j| !deleted(j)).cloned()
    }

    fn load_crons(&mut self, cx: &mut Context<Self>) {
        let api = self.hub.read(cx).api();
        cx.spawn(async move |this, cx| {
            let got = cx.background_spawn(async move { api.chat_crons() }).await;
            let _ = this.update(cx, |j, cx| {
                // Without an answer those that were there stay.
                if let Ok(crons) = got
                    && j.crons != crons
                {
                    j.crons = crons;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    // The servers and folders a routine may use, read once they are asked for.
    fn load_uses(&mut self, cx: &mut Context<Self>) {
        let api = self.hub.read(cx).api();
        cx.spawn(async move |this, cx| {
            let got = cx
                .background_spawn(async move { (api.repos(), api.mcp_probe("", false)) })
                .await;
            let _ = this.update(cx, |j, cx| {
                j.repos = got.0.unwrap_or_default();
                j.repos.retain(|r| !r.branch.is_empty());
                j.repos.sort_by_key(|r| r.name.to_lowercase());
                j.servers = got.1.unwrap_or_default();
                cx.notify();
            });
        })
        .detach();
    }

    fn edit(&mut self, j: &Row, patch: Value, cx: &mut Context<Self>) {
        let (mut row, patch) = (j.clone(), obj(patch));
        if let Some(made) = self.made.as_mut().filter(|d| key(d) == key(j)) {
            // The whole row goes along, as the hub copy may not have it yet.
            row = edited(made, &patch, now_ms());
            made.clone_from(&row);
        }
        self.hub.update(cx, |h, cx| h.edit_row("jobs", row, patch, cx));
    }

    fn say(&mut self, t: impl Into<String>, undo: Option<(Row, Map<String, Value>)>, cx: &mut Context<Self>) {
        self.note = Some(t.into());
        self.asked = None;
        self.undo = undo;
        cx.notify();
    }

    // What the shown Undo does, also for ⌘Z.
    pub fn undo_last(&mut self, cx: &mut Context<Self>) {
        let Some((row, patch)) = self.undo.take() else { return };
        self.edit(&row, Value::Object(patch), cx);
        self.note = None;
        cx.notify();
    }

    // A note about the page being left goes with it; one with an Undo stays.
    fn drop_note(&mut self) {
        if self.undo.is_none() {
            self.note = None;
        }
    }

    pub fn open_job(&mut self, j: &Row, window: &mut Window, cx: &mut Context<Self>) {
        if self.open.is_none() {
            keys::leave(CONTEXT, window, cx);
        }
        self.save(cx);
        self.drop_note();
        self.load_uses(cx);
        self.runs_open.clear();
        // Why it failed is what one comes to read.
        let failed = rules::failed_run(j, self.rows("runs", cx), now_ms()).map(|r| text(r, "id").to_string());
        // Of one that worked the last run is, too.
        let last = last_run(j, self.rows("runs", cx));
        self.runs_open.extend(failed.or(last));
        self.unfolded = false;
        (self.renaming, self.when_open) = (false, false);
        let (k, schedule) = (key(j), text(j, "schedule"));
        self.name.fill(format!("job:{k}:name"), text(j, "name"), window, cx);
        self.prompt
            .fill(format!("job:{k}:prompt"), text(j, "prompt"), window, cx);
        self.time.fill(format!("job:{k}:time"), &time_of(schedule), window, cx);
        self.custom.fill(format!("job:{k}:custom"), schedule, window, cx);
        self.page.put(&k, Top::default());
        self.open = Some(k);
        self.focus.focus(window, cx);
        cx.notify();
    }

    fn follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rows = self.rows("jobs", cx);
        if self
            .made
            .as_ref()
            .is_some_and(|d| rows.iter().any(|j| key(j) == key(d)))
        {
            self.made = None;
        }
        let Some(j) = self.job(cx) else { return };
        let schedule = text(&j, "schedule");
        self.name.follow(text(&j, "name"), window, cx);
        self.prompt.follow(text(&j, "prompt"), window, cx);
        self.time.follow(&time_of(schedule), window, cx);
        self.custom.follow(schedule, window, cx);
    }

    // Asks the hub more often while a run is on its way, and drops the note of Run now once that run shows.
    fn follow_runs(&mut self, cx: &mut Context<Self>) {
        let (now, hub) = (now_ms(), self.hub.read(cx));
        let jobs = self.jobs(cx);
        let due = |(j, runs): &JobRuns| rules::on_its_way(j, runs, now, &hub.paused);
        let wanted = hub.unsynced.is_none() && jobs.iter().any(due);
        let shows = self.asked.as_ref().is_some_and(|(k, last)| {
            let job = jobs.iter().find(|(j, _)| key(j) == *k);
            job.is_none_or(|(j, runs)| last_run(j, runs) != *last)
        });
        if shows {
            (self.asked, self.note) = (None, None);
        }
        if !wanted {
            self.follow = None;
        } else if self.follow.is_none() {
            let every = wake::every(FOLLOW, Scope::Page(Page::Jobs), cx, |j, cx| {
                j.hub.update(cx, |h, cx| h.sync(cx));
            });
            self.follow = Some(every);
        }
    }

    pub fn edit_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.prompt.input.update(cx, |i, cx| i.focus(window, cx));
    }

    pub fn rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.renaming = true;
        self.name.input.update(cx, |i, cx| {
            i.focus(window, cx);
            i.select_all(window, cx);
        });
        cx.notify();
    }

    // Shows the days and the time under what it does.
    pub fn toggle_when(&mut self, cx: &mut Context<Self>) {
        self.save(cx);
        self.when_open = !self.when_open;
        cx.notify();
    }

    fn settle(&mut self, part: Part, pick: Pick, window: &mut Window, cx: &mut Context<Self>) {
        let Some(j) = self.job(cx) else { return };
        let schedule = text(&j, "schedule");
        match part {
            Part::Name => self.name.settle(text(&j, "name"), pick, window, cx),
            Part::Prompt => self.prompt.settle(text(&j, "prompt"), pick, window, cx),
            Part::Time => self.time.settle(&time_of(schedule), pick, window, cx),
            Part::Custom => self.custom.settle(schedule, pick, window, cx),
        }
        self.save(cx);
        cx.notify();
    }

    pub fn save(&mut self, cx: &mut Context<Self>) {
        self.stash_new(cx);
        self.save_text(cx);
        self.save_time(cx);
        self.save_custom(cx);
    }

    pub fn back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.open.is_some() {
            self.drop_note();
            self.save(cx);
            self.renaming = false;
            self.open = None;
        }
        self.focus.focus(window, cx);
        keys::again(CONTEXT, window, cx);
        cx.notify();
    }

    fn escape(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.draft.is_some() {
            self.drop_new(window, cx);
            return;
        }
        let typing = [
            self.prompt.input.focus_handle(cx),
            self.time.input.focus_handle(cx),
            self.custom.input.focus_handle(cx),
        ];
        if !std::mem::take(&mut self.renaming) && !typing.iter().any(|f| f.is_focused(window)) {
            return self.back(window, cx);
        }
        self.save(cx);
        self.focus.focus(window, cx);
        cx.notify();
    }

    // The runs are the hub's, so Stop asks it. The run then says that it was stopped.
    pub fn stop(&mut self, j: &Row, cx: &mut Context<Self>) {
        let api = self.hub.read(cx).api();
        let (profile, id) = (text(j, "profile").to_owned(), text(j, "id").to_owned());
        cx.spawn(async move |this, cx| {
            let got = cx.background_spawn(async move { api.job_stop(&profile, &id) }).await;
            let _ = this.update(cx, |p, cx| {
                if let Err(e) = got {
                    p.say(format!("Not stopped: {e}"), None, cx);
                }
                p.hub.update(cx, |h, cx| h.sync(cx));
            });
        })
        .detach();
    }

    // Asks for new words after a failure.
    fn ask_fix(&mut self, j: &Row, cx: &mut Context<Self>) {
        self.save_text(cx);
        let k = key(j);
        self.fix = Some((k.clone(), Fix::Reads));
        let api = self.hub.read(cx).api();
        let (profile, id) = (text(j, "profile").to_owned(), text(j, "id").to_owned());
        cx.spawn(async move |this, cx| {
            let got = cx.background_spawn(async move { api.job_fix(&profile, &id) }).await;
            let _ = this.update(cx, |p, cx| {
                // Another routine may have been asked about since.
                if p.fix.as_ref().is_some_and(|(of, _)| *of == k) {
                    let fix = match got {
                        Ok(words) if !words.is_empty() => Fix::Words(words),
                        Ok(_) => Fix::Failed("Mordin found no better words".into()),
                        Err(e) => Fix::Failed(e),
                    };
                    p.fix = Some((k, fix));
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    // Takes the new words and runs it with them.
    fn use_fix(&mut self, j: &Row, words: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.fix = None;
        self.edit(j, json!({ "prompt": words }), cx);
        self.prompt.put(words, text(j, "prompt"), window, cx);
        let mut row = j.clone();
        row.insert("prompt".into(), json!(words));
        self.run_now(&row, cx);
    }

    // A session about the last run.
    fn ask_last(&mut self, j: &Row, cx: &mut Context<Self>) {
        let runs = rules::runs_of(self.rows("runs", cx), j);
        let Some(run) = runs.first() else { return };
        cx.emit(AskChat {
            text: rules::run_ask(&job_name(j), run),
            profile: text(j, "profile").to_owned(),
            id: None,
        });
    }

    fn save_text(&mut self, cx: &mut Context<Self>) {
        let Some(j) = self.job(cx) else { return };
        let (name, prompt) = (text(&j, "name"), text(&j, "prompt"));
        let name = self.name.take(name, str::to_string, cx).unwrap_or_else(|| name.into());
        let prompt = self
            .prompt
            .take(prompt, str::to_string, cx)
            .unwrap_or_else(|| prompt.into());
        let patch = job_edits(&j, &name, &prompt);
        if !patch.is_empty() {
            self.edit(&j, Value::Object(patch), cx);
        }
    }

    pub fn set_schedule(
        &mut self,
        j: &Row,
        kind: &str,
        day: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let s = parse_schedule(j.get("schedule").and_then(Value::as_str));
        let day = day.unwrap_or(&s.day);
        let next = if kind != "custom" {
            schedule_of(kind, day, &s.time)
        } else if s.kind != "custom" {
            rules::custom_start(now_ms())
        } else {
            return;
        };
        self.edit(j, json!({ "schedule": next, "next_run_at": null }), cx);
        let old = text(j, "schedule");
        self.time.put(&time_of(&next), &time_of(old), window, cx);
        self.custom.put(&next, old, window, cx);
    }

    fn save_time(&mut self, cx: &mut Context<Self>) {
        let Some(j) = self.job(cx) else { return };
        let s = parse_schedule(j.get("schedule").and_then(Value::as_str));
        if s.kind == "custom" || s.kind == "hourly" {
            return;
        }
        match clock_text(&self.time.text(cx)) {
            Some(t) => {
                if let Some(t) = self.time.take(&s.time, |_| t, cx) {
                    let next = schedule_of(&s.kind, &s.day, &t);
                    self.edit(&j, json!({ "schedule": next, "next_run_at": null }), cx);
                }
            }
            None if self.time.typed(&s.time, cx) => self.say("Write the time as HH:MM", None, cx),
            None => {}
        }
    }

    fn save_custom(&mut self, cx: &mut Context<Self>) {
        let Some(j) = self.job(cx) else { return };
        let schedule = text(&j, "schedule");
        if parse_schedule(Some(schedule)).kind != "custom" {
            return;
        }
        if rules::valid_schedule(self.custom.text(cx).trim()) {
            if let Some(typed) = self.custom.take(schedule, |t| t.trim().to_string(), cx) {
                self.edit(&j, json!({ "schedule": typed, "next_run_at": null }), cx);
            }
        } else if self.custom.typed(schedule, cx) {
            self.say("Not a schedule Mordin can run", None, cx);
        }
    }

    pub fn run_now(&mut self, j: &Row, cx: &mut Context<Self>) {
        // On its page the prompt may have been typed just now.
        let prompt = if self.open.as_deref() == Some(key(j).as_str()) {
            self.save_text(cx);
            self.prompt.text(cx)
        } else {
            text(j, "prompt").to_string()
        };
        let now = now_ms();
        let runs = self.rows("runs", cx);
        if !rules::can_run_now(j, &prompt, runs, now) {
            // Pressed by its key: the button is off then.
            if prompt.trim().is_empty() {
                self.say("Write a prompt first", None, cx);
            }
            return;
        }
        let last = last_run(j, runs);
        self.edit(j, json!({ "next_run_at": now }), cx);
        self.say("Queued, Mordin starts it within a minute", None, cx);
        self.asked = Some((key(j), last));
    }

    pub fn ask_delete(&mut self, j: &Row, cx: &mut Context<Self>) {
        self.deleting = Some(j.clone());
        cx.notify();
    }

    pub fn flip(&mut self, j: &Row, cx: &mut Context<Self>) {
        self.enable(j, num(j, "enabled") == 0, cx);
    }

    pub fn enable(&mut self, j: &Row, on: bool, cx: &mut Context<Self>) {
        self.edit(j, json!({ "enabled": i32::from(on), "next_run_at": null }), cx);
    }

    pub fn set_quiet(&mut self, j: &Row, on: bool, cx: &mut Context<Self>) {
        self.edit(j, json!({ "quiet": i32::from(on) }), cx);
    }

    pub fn remove(&mut self, j: &Row, window: &mut Window, cx: &mut Context<Self>) {
        self.edit(j, json!({ "deleted": 1 }), cx);
        self.say(
            format!("Deleted {}", job_name(j)),
            Some((j.clone(), obj(json!({ "deleted": 0 })))),
            cx,
        );
        if self.open.as_deref() == Some(key(j).as_str()) {
            self.open = None;
            self.focus.focus(window, cx);
        }
    }

    pub fn toggle_run(&mut self, id: String, cx: &mut Context<Self>) {
        if !self.runs_open.remove(&id) {
            self.runs_open.insert(id);
        }
        cx.notify();
    }

    // What shows, for Back and Forward.
    pub fn place(&self) -> Spot {
        match &self.open {
            Some(k) => Spot::new(&["job", k], self.page.at(k)),
            None => Spot::new(&[], self.list.at()),
        }
    }

    // Shows that again; false when it is gone.
    pub fn go_to(&mut self, spot: &Spot, window: &mut Window, cx: &mut Context<Self>) -> bool {
        match spot.parts().as_slice() {
            [] => {
                if self.open.is_some() {
                    self.back(window, cx);
                }
                self.list.put(spot.top);
            }
            ["job", k] => {
                let Some(job) = self.find(k, cx) else {
                    return false;
                };
                if self.open.as_deref() != Some(*k) {
                    self.open_job(&job, window, cx);
                }
                self.page.put(k, spot.top);
            }
            _ => return false,
        }
        cx.notify();
        true
    }

    // What a chat reads of it: the open routine with its last runs, else all of them.
    pub fn page_text(&self, cx: &App) -> PageText {
        let page = PageText::new("Routines");
        let when = |j: &Row| rules::describe(j.get("schedule").and_then(Value::as_str));
        if let Some(j) = self.job(cx) {
            let runs = rules::runs_of(self.rows("runs", cx), &j);
            let run = |r: &Row| {
                let at = page_text::date(at_time(r.get("started_at")));
                format!("{at}, {}: {}", text(r, "status"), text(r, "output"))
            };
            return page
                .on(&self.name.text(cx))
                .line(page_text::ids(&j))
                .fact("Runs", when(&j))
                .fact("Prompt", self.prompt.text(cx))
                .list("Last runs", runs.iter().take(5).map(|r| run(r)));
        }
        let (now, paused) = (now_ms(), &self.hub.read(cx).paused);
        let rows = self.jobs(cx);
        let line = |(j, runs): &JobRuns| {
            let said = rules::row_line(j, runs, now, paused);
            format!("{} ({}, {}) {said}", job_name(j), page_text::ids(j), when(j))
        };
        page.list("Routines", rows.iter().map(line))
    }

    pub fn bridge_state(&self, cx: &App) -> Value {
        let now = now_ms();
        let (all, paused) = (self.rows("runs", cx), &self.hub.read(cx).paused);
        let jobs: Vec<Value> = self
            .jobs(cx)
            .iter()
            .map(|(j, runs)| {
                json!({
                    "name": job_name(j),
                    "schedule": rules::describe(j.get("schedule").and_then(Value::as_str)),
                    "line": rules::row_line(j, runs, now, paused),
                    "state": rules::job_state(j, runs, now, paused).map(|b| b.status),
                })
            })
            .collect();
        let open = self.job(cx).map(|j| {
            json!({
                "name": job_name(&j),
                "schedule": text(&j, "schedule"),
                "typed": [self.name.text(cx), self.prompt.text(cx), self.time.text(cx), self.custom.text(cx)],
                "runs": rules::runs_of(all, &j).len(),
                "tasks": rules::tasks_of(self.rows("items", cx), &j).len(),
            })
        });
        json!({ "jobs": jobs, "open": open, "note": self.note, "new": self.draft.is_some(), "crons": self.crons.len() })
    }
}
