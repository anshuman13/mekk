// The page of a meeting that is over: what was agreed, the tasks to approve and why there is no summary (page.rs), a
// task's own dialogs (change.rs), a press on a sentence (sentence.rs) and the pages behind its words (parts.rs,
// transcript.rs, follow_up.rs). What it says is in rules.rs.
mod change;
mod follow_up;
mod page;
mod parts;
pub mod rules;
mod sentence;
mod tasks;
#[cfg(test)]
mod tests;
mod transcript;

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::time::Duration;

use gpui_kit::{AppContext, AsyncApp, Context, FocusHandle, SharedString, WeakEntity};
use hubstore::sync::{Row, num, text};
use serde_json::{Value, json};

use super::text::SUMMARY_TEMPLATES;
use super::{Meetings, View};
use crate::hub::rows::key;
use crate::hub::undo::Change;
use crate::net::unreached;
use change::Changing;
pub(super) use page::{DECIDED_KEY, card};
use rules::{Look, Part, has_summary};
use sentence::Saying;
pub(super) use transcript::Said;

const POLL: Duration = Duration::from_millis(200);
// How long an answer or the notes may take to reach the hub before a look is given up.
const REACH: Duration = Duration::from_secs(30);

#[derive(Default)]
pub struct After {
    // The tasks without a tick, by the key of their meeting. They stay while the app runs, so Undo and Back find them.
    off: HashMap<String, HashSet<String>>,
    // The look that runs for a meeting, by its key.
    looks: HashMap<String, (usize, Look)>,
    looked: usize,
    // The meetings whose last look found nothing.
    nothing: HashSet<String>,
    changing: Option<Changing>,
    // The sentence whose menu is open, and what gives the keys to each sentence of a summary.
    saying: Option<Saying>,
    stops: RefCell<HashMap<(String, usize, usize), FocusHandle>>,
    // The match the search of the transcript is at.
    hit: Option<usize>,
    // The words it was at.
    sought: SharedString,
}

impl After {
    // What is open over a page goes with it.
    pub fn left(&mut self) {
        self.changing = None;
        self.saying = None;
        self.hit = None;
        self.stops.borrow_mut().clear();
    }

    pub fn looks(&self, k: &str) -> bool {
        self.looks.contains_key(k)
    }
}

// Waits until the hub has this value of the meeting. False when it does not take it.
async fn reached(page: &WeakEntity<Meetings>, k: &str, field: &str, value: &Value, cx: &mut AsyncApp) -> bool {
    for _ in 0..REACH.as_millis() / POLL.as_millis() {
        let there = page.update(cx, |p, cx| {
            p.find(k, cx)
                .is_some_and(|m| m.get(field) == Some(value) && num(&m, "dirty") == 0)
        });
        match there {
            Ok(true) => return true,
            Ok(false) => cx.background_executor().timer(POLL).await,
            Err(_) => return false,
        }
    }
    false
}

impl Meetings {
    // The meeting whose page, or a page behind it, shows.
    pub(super) fn open_key(&self) -> Option<&str> {
        match &self.view {
            View::Meeting(k) | View::Part(k, _) => Some(k),
            _ => None,
        }
    }

    pub(super) fn read_again(&mut self, m: &Row, cx: &mut Context<Self>) {
        self.look(m, Look::Recording, None, None, cx);
    }

    fn use_notes(&mut self, m: &Row, cx: &mut Context<Self>) {
        self.save_typed(cx);
        let typed = json!(self.notes.text(cx));
        self.look(m, Look::Notes, None, Some(("notes", typed)), cx);
    }

    fn make_kind(&mut self, m: &Row, kind: &'static str, cx: &mut Context<Self>) {
        if let Some(t) = SUMMARY_TEMPLATES.iter().find(|t| t.0 == kind) {
            self.look(m, Look::Kind(t.1), Some((t.0, t.2)), None, cx);
        }
    }

    fn answer_room(&mut self, m: &Row, me: bool, cx: &mut Context<Self>) {
        let value = i64::from(me);
        let edit = [Change::new("meetings", m, json!({ "room_me": value }))];
        self.hub.update(cx, |h, cx| h.apply(&edit, cx));
        if me {
            self.look(m, Look::Recording, None, Some(("room_me", json!(value))), cx);
        } else {
            self.say("Saved", cx);
        }
    }

    // The hub looks for the recording once more, or reads your notes, and writes the summary. `first` is what it must have
    // before it starts.
    fn look(
        &mut self,
        m: &Row,
        look: Look,
        // The kind of summary and what it asks for.
        kind: Option<(&'static str, &'static str)>,
        first: Option<(&'static str, Value)>,
        cx: &mut Context<Self>,
    ) {
        let k = key(m);
        if self.after.looks(&k) {
            return;
        }
        self.after.looked += 1;
        let n = self.after.looked;
        let notes = look == Look::Notes;
        self.after.nothing.remove(&k);
        self.after.looks.insert(k.clone(), (n, look));
        let api = self.hub.read(cx).api();
        let (profile, id) = (text(m, "profile").to_string(), text(m, "id").to_string());
        cx.spawn(async move |this, cx| {
            let ready = match &first {
                Some((field, value)) => reached(&this, &k, field, value, cx).await,
                None => true,
            };
            let still = this.update(cx, |p, _| p.after.looks.get(&k).is_some_and(|l| l.0 == n));
            if !still.unwrap_or(false) {
                return;
            }
            let got = if ready {
                cx.background_spawn(async move { api.hub_read_transcript(&profile, &id, kind, notes) })
                    .await
            } else {
                Err("Mordin did not answer".into())
            };
            let _ = this.update(cx, |p, cx| p.looked(&k, n, got, cx));
        })
        .detach();
        cx.notify();
    }

    // An answer after Stop is not taken, and one for a meeting that was left says nothing.
    fn looked(&mut self, k: &str, n: usize, got: Result<i64, String>, cx: &mut Context<Self>) {
        if self.after.looks.get(k).is_none_or(|l| l.0 != n) {
            return;
        }
        self.after.looks.remove(k);
        let on_page = self.open_key() == Some(k);
        let here = on_page || self.view == View::Decisions;
        let summed = self.find(k, cx).is_some_and(|m| has_summary(&m));
        match got {
            Ok(0) => {
                self.after.nothing.insert(k.to_string());
                // Without a summary the page itself says it.
                if here && (summed || !on_page) {
                    self.say("Mekk found no recording", cx);
                }
            }
            Ok(_) => {}
            Err(e) if here && (summed || !on_page || unreached(&e)) => {
                self.say(format!("The summary could not be made: {e}"), cx);
            }
            Err(e) => log::warn!("no summary: {e}"),
        }
        self.hub.update(cx, |h, cx| h.sync(cx));
        cx.notify();
    }

    fn stop_look(&mut self, m: &Row, cx: &mut Context<Self>) {
        if self.after.looks.remove(&key(m)).is_none() {
            return;
        }
        let api = self.hub.read(cx).api();
        let (profile, id) = (text(m, "profile").to_string(), text(m, "id").to_string());
        cx.background_spawn(async move {
            if let Err(e) = api.hub_stop_reading(&profile, &id) {
                log::warn!("not stopped: {e}");
            }
        })
        .detach();
        cx.notify();
    }

    fn open_part_of(&mut self, k: &str, part: Part, window: &mut gpui_kit::Window, cx: &mut Context<Self>) {
        self.go(View::Part(k.to_string(), part), window, cx);
    }

    // What the bridge says of the open meeting.
    pub(super) fn after_state(&self, k: &str, cx: &gpui_kit::App) -> Value {
        let Some(m) = self.find(k, cx) else { return Value::Null };
        let tasks = self.tasks_of(&m, cx);
        let ticked = self.ticked(&m, cx).len();
        json!({
            "tasks": tasks.len(),
            "ticked": ticked,
            "button": rules::Approve::of(tasks.len(), ticked, matches!(self.view, View::Part(_, Part::Tasks))).map(|b| b.label()),
            "looks": self.after.looks(k),
            "nothing": self.after.nothing.contains(k),
            "hit": self.after.hit,
            "saying": self.after.saying.as_ref().map(|s| s.words.clone()),
            "draft": self.draft.text(cx),
            "changing": self.after.changing.as_ref().map(|ch| ch.state(cx)),
        })
    }
}
