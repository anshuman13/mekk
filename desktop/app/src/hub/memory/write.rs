// The window with a field: a new memory for all folders or one, other words for a memory, or one memory in place of two.
// What is typed stays until it is saved, also while Mordin's Mac does not answer.
use gpui_kit::prelude::*;
use gpui_kit::*;
use hubstore::sync::{Row, text};
use tilework_gpui::{Button, Modal, Prop, SearchMenu};

use super::Memory;
use super::ask::{approved, corrected, written};
use super::groups::name_of;
use crate::held::Pick;
use crate::hub::pair::{WINDOW_W, quiet, words_field};
use crate::hub::rows::written as written_at;
use crate::hub::tasks::actions::profile_label;
use crate::hub::undo::Change;
use crate::hub::wiki::claims::state;
use crate::hub::wiki::never_store::never_store;
use crate::hub::wiki::rules::restated_claim;
use crate::theme::menu::Entry;
use crate::theme::{Theme, kit, tokens};
use crate::time::now_ms;

const NEW: &str = "memory:new";

#[derive(Debug, Clone, PartialEq)]
pub enum Form {
    New,
    // Other words for a memory, by its key.
    Words(String),
    // One memory in place of two, by their keys.
    Again(String, String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Failed {
    // The Mac with the hub does not answer.
    Away,
    Why(String),
}

impl Memory {
    pub fn start(&mut self, form: Form, window: &mut Window, cx: &mut Context<Self>) {
        self.stash(cx);
        self.failed = None;
        self.saving = false;
        self.menu = None;
        if form == Form::New {
            // For the ones the list shows, and for the folder that is open.
            self.side = self.filter.profile().unwrap_or("work");
            let shows = self.shows(cx);
            self.folder_to = shows.and_then(|k| k.strip_prefix("folder:").map(str::to_owned));
        }
        self.form = Some(form);
        let (k, row) = self.words_of(cx);
        self.words.fill(k, &row, window, cx);
        self.words.input.update(cx, |i, cx| i.focus(window, cx));
        cx.notify();
    }

    // Closes the window and keeps its words.
    pub(super) fn close_form(&mut self, cx: &mut Context<Self>) {
        self.stash(cx);
        self.form = None;
        self.failed = None;
        self.saving = false;
        cx.notify();
    }

    // The words the field starts with, and what they are kept under until they are saved.
    fn words_of(&self, cx: &App) -> (String, String) {
        match &self.form {
            Some(Form::Words(k)) => (format!("memory:words:{k}"), self.text_of(k, cx)),
            Some(Form::Again(new, old)) => (format!("memory:again:{new}:{old}"), self.text_of(new, cx)),
            _ => (NEW.into(), String::new()),
        }
    }

    fn text_of(&self, k: &str, cx: &App) -> String {
        self.fact(k, cx)
            .map_or_else(String::new, |f| text(&f, "text").to_owned())
    }

    // A field that was not typed in shows what its memory says now.
    pub(super) fn follow_words(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.form, Some(Form::Words(_) | Form::Again(..))) {
            let (_, row) = self.words_of(cx);
            if !row.is_empty() {
                self.words.follow(&row, window, cx);
            }
        }
    }

    fn typed(&self, cx: &App) -> String {
        // A memory is one line of what a session is told.
        let typed = self.words.text(cx);
        typed.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    // The memory that a new one takes the place of.
    fn restated(&self, cx: &App) -> Option<Row> {
        let new = self.form == Some(Form::New) && self.folder_to.is_none();
        new.then(|| restated_claim(&self.typed(cx), self.facts(cx), self.side).cloned())?
    }

    fn changes(&self, words: &str, cx: &App) -> Vec<Change> {
        let (facts, now) = (self.facts(cx), now_ms());
        let id = || uuid::Uuid::new_v4().to_string();
        match &self.form {
            Some(Form::Words(k)) => match self.fact(k, cx) {
                Some(f) if state(&f) == Some("proposed") => approved(&f, Some(words), facts, now),
                Some(f) if matches!(state(&f), None | Some("live")) => vec![corrected(&f, words, now)],
                _ => Vec::new(),
            },
            Some(Form::Again(new, old)) => match (self.fact(new, cx), self.fact(old, cx)) {
                (Some(new), Some(old)) => written(id(), words, text(&new, "profile"), &[&new, &old], now),
                _ => Vec::new(),
            },
            Some(Form::New) => {
                let old = self.restated(cx);
                written(id(), words, self.side, &old.iter().collect::<Vec<_>>(), now)
            }
            None => Vec::new(),
        }
    }

    // Asks the hub whether it answers, as the last sync may be a minute old. `save_answered` writes the words then.
    pub(super) fn save_words(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let words = self.typed(cx);
        if self.saving || words.is_empty() || self.form.is_none() {
            return;
        }
        cx.notify();
        if self.refuse(&words) {
            return;
        }
        // They stay here whatever comes, also when the app ends.
        self.words.stash(cx);
        if let Some(folder) = self.folder_to.clone().filter(|_| self.form == Some(Form::New)) {
            return self.save_rule(folder, words, window, cx);
        }
        let locked = {
            let hub = self.hub.read(cx);
            (!hub.ready).then(|| hub.message.clone())
        };
        if let Some(why) = locked {
            self.failed = Some(Failed::Why(format!("Not saved. {why}")));
            return;
        }
        self.saving = true;
        self.hub.update(cx, |h, cx| h.sync(cx));
    }

    // One folder only: the words are a rule in its own file.
    fn save_rule(&mut self, folder: String, words: String, window: &mut Window, cx: &mut Context<Self>) {
        self.saving = true;
        let task = self.folder.update(cx, |f, cx| f.add_rule(folder, words, cx));
        cx.spawn_in(window, async move |this, cx| {
            let got = task.await;
            let _ = this.update_in(cx, |m, window, cx| {
                m.saving = false;
                match got {
                    Ok(undo) => {
                        m.words.clear(window, cx);
                        m.close_form(cx);
                        m.focus.focus(window, cx);
                        m.folder.update(cx, |f, cx| f.added(undo, cx));
                    }
                    Err(e) => m.failed = Some(Failed::Why(format!("Not saved: {e}"))),
                }
                cx.notify();
            });
        })
        .detach();
    }

    // Words that hold a secret are never saved.
    fn refuse(&mut self, words: &str) -> bool {
        let kind = never_store(words);
        if let Some(kind) = kind {
            self.failed = Some(Failed::Why(format!("Not saved. It contains {kind}.")));
        }
        kind.is_some()
    }

    pub(super) fn save_answered(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rule = self.folder_to.is_some() && self.form == Some(Form::New);
        if !self.saving || rule || self.hub.read(cx).syncing {
            return;
        }
        self.saving = false;
        cx.notify();
        if self.hub.read(cx).unsynced.is_some() {
            self.failed = Some(Failed::Away);
            return;
        }
        self.failed = None;
        // More may have been typed meanwhile.
        let words = self.typed(cx);
        if words.is_empty() || self.refuse(&words) {
            return;
        }
        let (_, row) = self.words_of(cx);
        // The line under the field asks which of the two texts stays.
        if !row.is_empty() && !self.words.may_save(&row, cx) {
            return;
        }
        let live = match &self.form {
            Some(Form::Words(k)) => self.fact(k, cx).is_some_and(|f| state(&f) != Some("proposed")),
            _ => false,
        };
        // Saved as they were, there is nothing to take back. For one that waits or may be out of date it is the answer.
        let waits = self.shows(cx).is_some_and(|k| k.starts_with("old:"));
        let same = live && !waits && words == row;
        let changes = if same { Vec::new() } else { self.changes(&words, cx) };
        if changes.is_empty() && !same {
            self.failed = Some(Failed::Why(
                "Not saved. This memory is gone. Your words stay here.".into(),
            ));
            return;
        }
        let made = match &self.form {
            Some(Form::New | Form::Again(..)) => changes.last().map(|c| crate::hub::rows::key(&c.row)),
            Some(Form::Words(k)) => Some(k.clone()),
            None => None,
        };
        self.words.clear(window, cx);
        self.close_form(cx);
        self.focus.focus(window, cx);
        self.at = made;
        self.list.ask();
        self.answer(changes, "Every new session is told this", cx);
    }

    pub(super) fn failed_line(&self) -> Option<String> {
        Some(match self.failed.as_ref()? {
            Failed::Away => "Not saved. Your words stay here.".into(),
            Failed::Why(why) => why.clone(),
        })
    }

    fn chip(&self, id: &'static str, prop: Prop, entries: Vec<Entry>, cx: &Context<Self>) -> AnyElement {
        let me = cx.weak_entity();
        SearchMenu::new(id, prop, entries)
            .placeholder("Who is told it?")
            .open(self.menu == Some(id))
            .on_open_change(move |open, _, cx| {
                let open = *open;
                let _ = me.update(cx, |m, cx| {
                    m.menu = open.then_some(id);
                    cx.notify();
                });
            })
            .into_any_element()
    }

    // For all folders or one, and for work or personal.
    fn chips(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        let me = cx.weak_entity();
        let entry = |label: String, on: bool, act: Box<dyn Fn(&mut Self)>| {
            let me = me.clone();
            Entry::toggle(label, on, move |_, cx| {
                let _ = me.update(cx, |m, cx| {
                    m.menu = None;
                    act(m);
                    cx.notify();
                });
            })
        };
        let mut folders = vec![entry(
            "All folders".into(),
            self.folder_to.is_none(),
            Box::new(|m| m.folder_to = None),
        )];
        folders.extend(self.folders.list.iter().map(|f| {
            let (path, on) = (f.path.clone(), self.folder_to.as_ref() == Some(&f.path));
            entry(
                name_of(&f.path).to_owned(),
                on,
                Box::new(move |m| m.folder_to = Some(path.clone())),
            )
        }));
        let to = self.folder_to.as_deref().map_or("All folders", name_of).to_owned();
        let mut out = vec![self.chip(
            "memory-folder-menu",
            Prop::new("memory-folder", to).icon("folder"),
            folders,
            cx,
        )];
        if self.folder_to.is_none() {
            let sides = ["work", "personal"]
                .map(|p| entry(profile_label(p).into(), self.side == p, Box::new(move |m| m.side = p)));
            let side = Prop::new("memory-side", profile_label(self.side)).icon("person");
            out.push(self.chip("memory-side-menu", side, sides.into(), cx));
        }
        out
    }

    pub(super) fn form_el(&self, cx: &mut Context<Self>) -> Option<Modal> {
        let c = Theme::of(cx).c;
        let form = self.form.as_ref()?;
        let proposed = |k: &str| self.fact(k, cx).is_some_and(|f| state(&f) == Some("proposed"));
        let (title, save) = match form {
            Form::New => ("Remember this", "Save"),
            Form::Words(k) if proposed(k) => ("Change it before you say yes", "Save"),
            Form::Words(_) => ("Change the words", "Save"),
            Form::Again(..) => ("Write it again", "Save"),
        };
        let old: Vec<Row> = match form {
            Form::New => self.restated(cx).into_iter().collect(),
            Form::Again(new, old) => [old, new].iter().filter_map(|k| self.fact(k, cx)).collect(),
            Form::Words(_) => Vec::new(),
        };
        let (_, row) = self.words_of(cx);
        let clash = if let Form::Words(k) = form
            && let Some(f) = self.fact(k, cx)
        {
            let settle = cx.listener(move |m, pick: &Pick, window, cx| {
                m.words.settle(&row, *pick, window, cx);
                cx.notify();
            });
            let from = written_at(&f, "text", now_ms());
            self.words.line("memory-words", text(&f, "text"), &from, settle, &c, cx)
        } else {
            None
        };
        let chips = (*form == Form::New).then(|| {
            div()
                .flex()
                .flex_wrap()
                .gap(tokens::SPACE_4)
                .pt(tokens::SPACE_8)
                .children(self.chips(cx))
        });
        let old = old
            .iter()
            .map(|o| quiet(format!("In place of: {}", text(o, "text")), &c));
        let failed = self.failed_line().map(|t| kit::notice(&c).text_color(c.fg).child(t));
        let off = self.saving || self.typed(cx).is_empty();
        let label = if self.failed == Some(Failed::Away) {
            "Retry"
        } else {
            save
        };
        let button = Button::new("memory-save", label)
            .primary()
            .round()
            .disabled(off)
            .on_click(cx.listener(|m, _, window, cx| m.save_words(window, cx)));
        let close = cx.listener(|m, _: &ClickEvent, window, cx| {
            m.close_form(cx);
            m.focus.focus(window, cx);
        });
        let body = div()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_8)
            .child(words_field(&self.words.input))
            .children(clash)
            .children(old)
            .children(chips)
            .children(failed);
        Some(
            Modal::new("memory-window", title, close)
                .width(WINDOW_W)
                .focus(&self.words.input.focus_handle(cx))
                .child(body)
                .button(button),
        )
    }
}
