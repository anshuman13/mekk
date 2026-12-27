// The window that adds a task: what is typed, what was read from it or chosen, and its words, which stay until the task is
// added or they are cleared. Mordin's box shows what it read with the same chips.
use std::collections::BTreeSet;

use gpui_kit::component::input::{Input, Textarea};
use gpui_kit::prelude::*;
use gpui_kit::*;
use hubstore::sync::text;
use serde_json::json;
use tilework_gpui::{Button, Modal, Prop, SearchMenu, Tag};

use super::actions::{self, Deed, Shift, profile_label};
use super::capture::{Capture, parse_capture};
use super::from::chat_prompt;
use super::moves::when_words;
use super::parts::{LENGTHS, length_words, with_minutes};
use super::repeat::{Cadence, REPEATS, cadence_line, cadence_words, rule_words, with_rule};
use super::{AddTask, Tasks};
use crate::held::Unsaved;
use crate::hub::Hub;
use crate::hub::ask::rules::guess_profile;
use crate::hub::meetings::rules::people_of;
use crate::hub::plan::estimate_min;
use crate::hub::rows::{asked, person};
use crate::hub::wiki::AskChat;
use crate::theme::kit::Tip;
use crate::theme::menu::Entry;
use crate::theme::{Colors, kit, tokens};
use crate::time::{at_hour, local, now_ms, week_day};

const WINDOW_W: Pixels = px(620.);
const MORDIN: &str = "Mordin";
// The names to choose from, those of the last meetings first.
const NAMES: usize = 40;

const NEW: &str = "task:new";
const OFF: &str = "task:new:off";
const SIDE: &str = "task:new:side";

// Work or personal by the words of a new task.
pub fn side_of(typed: &str, hub: &Hub) -> String {
    guess_profile(typed, hub.rows("meetings"), "work", now_ms())
}

// The time that was read, and a press takes it off.
pub fn when_chip(
    new: &Capture,
    on_off: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    c: &Colors,
) -> AnyElement {
    let when = new.when(now_ms());
    if new.words.is_none() {
        return Tag::new("new-when", when).into_any_element();
    }
    kit::chip("new-when", when, false, c)
        .gap(tokens::SPACE_4)
        .child(kit::icon("close", tokens::ICON_SMALL, c.fg_muted))
        .tip("Take off the time")
        .on_click(on_off)
        .into_any_element()
}

pub fn side_chip(
    profile: &str,
    on_side: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    c: &Colors,
) -> Stateful<Div> {
    kit::chip("new-side", profile_label(profile), false, c)
        .tip("Work or personal")
        .on_click(on_side)
}

// What was chosen in the window over what the words say.
#[derive(Default)]
pub struct NewTask {
    // Its day, or that it has none.
    at: Option<Option<i64>>,
    who: String,
    repeat: Option<Cadence>,
    takes: Option<i64>,
    // The menu that is open.
    open: Option<&'static str>,
}

// The people of your tasks and meetings.
pub fn names(hub: &Hub) -> Vec<String> {
    let mut out: BTreeSet<String> = BTreeSet::new();
    let ours = hub.rows("items").iter();
    for r in ours {
        let who = if asked(r) {
            person(r)
        } else {
            text(r, "assignee").trim()
        };
        if !who.is_empty() {
            out.insert(who.to_owned());
        }
    }
    out.extend(hub.rows("meetings").iter().rev().take(NAMES).flat_map(people_of));
    out.into_iter().take(NAMES).collect()
}

impl Tasks {
    // `day` is the group it was asked for in.
    pub fn start_add(&mut self, day: Option<i64>, window: &mut Window, cx: &mut Context<Self>) {
        self.adding = true;
        self.new = NewTask {
            at: day.map(|day| Some(at_hour(day, 0, crate::time::MORNING))),
            ..NewTask::default()
        };
        self.add.stash(cx);
        // Before the field is filled, as a change without words forgets them.
        (self.off, self.side) = (Unsaved::beside(OFF, cx), Unsaved::beside(SIDE, cx));
        self.add.fill(NEW.into(), "", window, cx);
        self.add.input.update(cx, |i, cx| i.focus(window, cx));
        cx.notify();
    }

    pub(super) fn add_key(&mut self, _: &AddTask, window: &mut Window, cx: &mut Context<Self>) {
        self.start_add(None, window, cx);
    }

    // The window from another page.
    pub fn open_add(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.start_add(None, window, cx);
    }

    // Closes the window and keeps its words. False when there are none.
    pub fn leave_add(&mut self, cx: &mut Context<Self>) -> bool {
        if !std::mem::take(&mut self.adding) {
            return false;
        }
        self.add.stash(cx);
        cx.notify();
        !self.add.text(cx).trim().is_empty()
    }

    pub(super) fn stop_adding(&mut self, cx: &mut Context<Self>) {
        if self.leave_add(cx) {
            self.note.say_kept();
        }
    }

    fn read_as(&mut self, off: Option<String>, side: Option<String>, cx: &mut Context<Self>) {
        Unsaved::set_beside(OFF, off.as_deref(), cx);
        Unsaved::set_beside(SIDE, side.as_deref(), cx);
        (self.off, self.side) = (off, side);
        cx.notify();
    }

    // Nothing that was chosen for the last words holds for the next ones.
    pub(super) fn typing(&mut self, cx: &mut Context<Self>) {
        if self.adding && self.add.text(cx).trim().is_empty() {
            self.add.stash(cx);
            self.read_as(None, None, cx);
        }
        cx.notify();
    }

    // What the window says so far: the words, and what was chosen over them.
    fn typed(&self, cx: &App) -> Option<Capture> {
        let typed = self.add.text(cx).trim().to_string();
        let now = local(now_ms());
        let read = || parse_capture(&typed, self.off.as_deref(), &now);
        let mut new = (self.adding && !typed.is_empty()).then(read)?;
        if let Some(at) = self.new.at {
            // A day that was typed goes before the group it was opened from.
            new.at = if new.words.is_some() && at.is_some() {
                new.at
            } else {
                at
            };
        }
        if let Some(min) = self.new.takes {
            new.title = with_minutes(&new.title, Some(min));
        }
        if let Some(c) = self.new.repeat {
            let due = new.at.map(local);
            new.repeat = cadence_line(c, due.as_ref(), &now);
            new.at = new.at.or_else(|| Some(at_hour(now_ms(), 0, crate::time::MORNING)));
        }
        Some(new)
    }

    // The profile a new task gets: the picked one, the one the page shows, else by its words.
    fn profile(&self, typed: &str, cx: &App) -> String {
        let shown = self.ask.only.and_then(super::pages::Only::profile);
        let picked = self.side.clone().or_else(|| shown.map(str::to_owned));
        picked.unwrap_or_else(|| side_of(typed, self.hub.read(cx)))
    }

    pub(super) fn capture(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(new) = self.typed(cx) else { return };
        let profile = self.profile(&self.add.text(cx), cx);
        let note = self.note_in.read(cx).value().trim().to_owned();
        let who = std::mem::take(&mut self.new.who);
        let mut deed = actions::add(new, &profile, now_ms());
        if let Some(change) = deed.changes.first_mut() {
            if !note.is_empty() {
                let rule = text(&change.row, "text").to_owned();
                let body = if rule.is_empty() {
                    note
                } else {
                    with_rule(&note, Some(&rule))
                };
                change.patch.insert("text".into(), json!(body));
            }
            if who == MORDIN {
                let words = chat_prompt(
                    Some(text(&change.row, "id")),
                    text(&change.row, "title"),
                    change.patch.get("text").and_then(|t| t.as_str()).unwrap_or_default(),
                    "",
                );
                cx.emit(AskChat {
                    text: words,
                    profile,
                    id: None,
                });
            } else if !who.is_empty() {
                change.patch.insert("assignee".into(), json!(who));
            }
        }
        self.add.clear(window, cx);
        self.note_in.update(cx, |i, cx| i.set_value("", window, cx));
        self.read_as(None, None, cx);
        self.adding = false;
        self.run(deed, cx);
    }

    // What the command menu's typed line adds.
    pub fn new_task(&self, typed: &str, cx: &App) -> Deed {
        let now = now_ms();
        let profile = side_of(typed, self.hub.read(cx));
        actions::add(parse_capture(typed, None, &local(now)), &profile, now)
    }

    // Chooses something over the words, and the menu closes.
    fn set_new(&self, label: String, on: bool, act: impl Fn(&mut NewTask) + 'static, cx: &Context<Self>) -> Entry {
        let me = cx.weak_entity();
        Entry::toggle(label, on, move |_, cx| {
            let _ = me.update(cx, |t, cx| {
                t.new.open = None;
                act(&mut t.new);
                cx.notify();
            });
        })
    }

    fn chip(
        &self,
        id: &'static str,
        prop: Prop,
        hint: &'static str,
        entries: Vec<Entry>,
        cx: &Context<Self>,
    ) -> AnyElement {
        let me = cx.weak_entity();
        SearchMenu::new(id, prop, entries)
            .placeholder(hint)
            .open(self.new.open == Some(id))
            .on_open_change(move |open, _, cx| {
                let _ = me.update(cx, |t, cx| {
                    t.new.open = open.then_some(id);
                    cx.notify();
                });
            })
            .into_any_element()
    }

    fn chips(&self, new: Option<&Capture>, cx: &Context<Self>) -> Vec<AnyElement> {
        let now = now_ms();
        let at = new.map_or_else(|| self.new.at.flatten(), |n| n.at);
        let day = |label: &str, shift: Shift| {
            let to = shift.at(now);
            let entry = self.set_new(label.into(), at.is_some() && at == to, move |n| n.at = Some(to), cx);
            entry.note(to.map_or_else(String::new, |t| week_day(t, now)))
        };
        let today = at_hour(now, 0, crate::time::MORNING);
        let mut days = vec![
            self.set_new("Today".into(), at == Some(today), move |n| n.at = Some(Some(today)), cx)
                .note(week_day(today, now)),
        ];
        if Shift::Tonight.at(now).is_some_and(|t| t > now) {
            days.push(day("Tonight 19:00", Shift::Tonight));
        }
        days.push(day("Tomorrow", Shift::Tomorrow));
        days.push(day("Next week", Shift::NextWeek));
        days.push(
            self.set_new("No date".into(), at.is_none(), |n| n.at = Some(None), cx)
                .apart(),
        );
        let when = Prop::new("new-day", when_words(at, now)).icon("calendar");

        let who = self.new.who.clone();
        let mut people = vec![self.set_new("You".into(), who.is_empty(), |n| n.who.clear(), cx)];
        let mordin = self.set_new(MORDIN.into(), who == MORDIN, |n| n.who = MORDIN.into(), cx);
        people.push(mordin.about("Starts a session with this task"));
        people.extend(names(self.hub.read(cx)).into_iter().map(|name| {
            let to = name.clone();
            self.set_new(name.clone(), who == name, move |n| n.who.clone_from(&to), cx)
        }));
        let person = if who.is_empty() { "You".to_owned() } else { who };
        let person = Prop::new("new-who", person).icon("person");

        let profile = self.profile(&self.add.text(cx), cx);
        let sides = ["work", "personal"].map(|p| {
            let me = cx.weak_entity();
            Entry::toggle(profile_label(p), profile == p, move |_, cx| {
                let _ = me.update(cx, |t, cx| {
                    t.new.open = None;
                    t.read_as(t.off.clone(), Some(p.to_owned()), cx);
                });
            })
        });
        let side = Prop::new("new-side", profile_label(&profile)).icon("folder");

        let due = at.map(local);
        let rule = new.and_then(|n| n.repeat.clone());
        let mut repeats: Vec<Entry> = REPEATS
            .map(|c| {
                let label = cadence_words(c, due.as_ref(), &local(now));
                self.set_new(label, self.new.repeat == Some(c), move |n| n.repeat = Some(c), cx)
            })
            .into();
        let never = self.set_new("Does not repeat".into(), rule.is_none(), |n| n.repeat = None, cx);
        repeats.push(never.apart());
        let repeat = rule.map_or_else(|| "Repeat".into(), |r| crate::format::capital(&rule_words(&r)));
        let repeat = Prop::new("new-repeat", repeat).icon("sync");

        let min = new.and_then(|n| estimate_min(&n.title)).or(self.new.takes);
        let lengths = LENGTHS.map(|m| self.set_new(length_words(m), min == Some(m), move |n| n.takes = Some(m), cx));
        let takes = min.map_or_else(
            || "Takes".into(),
            |m| format!("Takes {}", length_words(m).to_lowercase()),
        );
        let takes = Prop::new("new-takes", takes).icon("history");
        vec![
            self.chip("new-day-menu", when, "Choose a day", days, cx),
            self.chip("new-who-menu", person, "Who does it?", people, cx),
            self.chip("new-side-menu", side, "Work or personal", sides.into(), cx),
            self.chip("new-repeat-menu", repeat, "How often?", repeats, cx),
            self.chip("new-takes-menu", takes, "How long?", lengths.into(), cx),
        ]
    }

    // The window for a new task, over the page that shows.
    pub fn add_window(&self, cx: &mut Context<Self>) -> Option<Modal> {
        if !self.adding {
            return None;
        }
        let new = self.typed(cx);
        let tags = new.as_ref().map(|n| n.tags.clone()).unwrap_or_default();
        let tags = tags
            .into_iter()
            .enumerate()
            .map(|(i, t)| Tag::new(("new-tag", i), format!("#{t}")));
        // A press on it takes the words of the time back into the title.
        let words = new.as_ref().and_then(|n| n.words.clone()).map(|words| {
            let c = crate::theme::Theme::of(cx).c;
            let off = words.clone();
            kit::action("new-off", format!("“{words}” is no time"), "", &c).on_click(cx.listener(
                move |t, _, window, cx| {
                    t.read_as(Some(off.clone()), t.side.clone(), cx);
                    t.add.input.update(cx, |i, cx| i.focus(window, cx));
                },
            ))
        });
        let add = Button::new("task-new-add", "Add task")
            .primary()
            .disabled(new.is_none())
            .on_click(cx.listener(|t, _, window, cx| t.capture(window, cx)));
        let close = cx.listener(|t, _: &ClickEvent, _, cx| t.stop_adding(cx));
        let body = div()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_8)
            .child(
                div()
                    .mx(-tokens::SPACE_12)
                    .text_size(tokens::TEXT_TITLE)
                    .font_weight(FontWeight::MEDIUM)
                    .child(Input::new(&self.add.input).appearance(false)),
            )
            .child(
                div()
                    .mx(-tokens::SPACE_12)
                    .child(Textarea::new(&self.note_in).appearance(false)),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(tokens::SPACE_4)
                    .pt(tokens::SPACE_8)
                    .children(self.chips(new.as_ref(), cx))
                    .children(tags)
                    .children(words),
            );
        Some(
            Modal::new("new-task", "New task", close)
                .width(WINDOW_W)
                .focus(&self.add.input.focus_handle(cx))
                .child(body)
                .button(add),
        )
    }
}
