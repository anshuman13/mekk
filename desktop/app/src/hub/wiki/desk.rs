// What the Library does to a fact: approve, replace or refuse one that waits, change it, confirm it, and put it under
// Before or take it back, with the note that takes the last one back.
use std::collections::HashMap;
use std::rc::Rc;

use gpui_kit::component::input::TextareaState;
use gpui_kit::prelude::*;
use gpui_kit::*;
use hubstore::sync::{Row, text};
use serde_json::{Value, json};

use super::claims::edited_claim_text;
use super::never_store::never_store;
use super::rules;
use crate::held::{Field, Pick};
use crate::hub::Hub;
use crate::hub::memo::Memo;
use crate::hub::rows::key;
use crate::hub::undo::{Change, Note, obj};
use crate::time::now_ms;

pub struct Desk {
    hub: Entity<Hub>,
    pub note: Note,
    pub edit: Field<TextareaState>,
    // The fact whose words are open in the window, by row key.
    pub editing: Option<String>,
    similar: Memo<u64, HashMap<String, Row>>,
}

fn count(n: usize) -> String {
    if n == 1 { "1 fact".into() } else { format!("{n} facts") }
}

impl Desk {
    pub fn new(hub: Entity<Hub>, window: &mut Window, cx: &mut App) -> Self {
        let edit = cx.new(|cx| TextareaState::new(window, cx).auto_grow(3, 10));
        Self {
            hub,
            note: Note::default(),
            edit: Field::new(edit),
            editing: None,
            similar: Memo::default(),
        }
    }

    fn rows<'a>(&self, table: &str, cx: &'a App) -> &'a [Row] {
        self.hub.read(cx).rows(table)
    }

    // By proposal, the live claim it repeats.
    pub fn similar(&self, cx: &App) -> Rc<HashMap<String, Row>> {
        self.similar.get(self.hub.read(cx).rev, || {
            let facts = self.rows("facts", cx);
            rules::similar_live(&rules::proposals(facts), facts)
        })
    }

    pub fn find(&self, k: &str, cx: &App) -> Option<Row> {
        self.rows("facts", cx).iter().find(|f| key(f) == k).cloned()
    }

    // Applies the changes and keeps their undo for the note's Undo.
    pub fn run(&mut self, changes: Vec<Change>, done: impl Into<String>, cx: &mut App) {
        self.hub.update(cx, |h, cx| h.apply(&changes, cx));
        self.note.say(done, changes);
    }

    pub fn edit_one(
        &mut self,
        table: &'static str,
        row: &Row,
        patch: Value,
        undo: Value,
        done: impl Into<String>,
        cx: &mut App,
    ) {
        let change = Change {
            table,
            row: row.clone(),
            patch: obj(patch),
            undo: obj(undo),
        };
        self.run(vec![change], done, cx);
    }

    pub fn close_note(&mut self, undo: bool, cx: &mut App) {
        self.note.close(undo, &self.hub, cx);
    }

    pub fn approve(&mut self, list: &[Row], cx: &mut App) {
        let changes = rules::approve_all_changes(list, self.rows("pages", cx), self.rows("facts", cx), now_ms());
        self.run(changes, format!("{} in the Library", count(list.len())), cx);
    }

    pub fn replace(&mut self, fact: &Row, old: &Row, cx: &mut App) {
        let mut f = fact.clone();
        f.insert("replaces".into(), json!(text(old, "id")));
        let mut changes = rules::approve_changes(&f, self.rows("pages", cx), self.rows("facts", cx), now_ms());
        changes[0].patch.insert("replaces".into(), json!(text(old, "id")));
        changes[0].undo.insert("replaces".into(), Value::Null);
        self.run(changes, "The old one is under Before", cx);
    }

    pub fn reject(&mut self, list: &[Row], reason: Option<&str>, cx: &mut App) {
        let changes = rules::reject_changes(list, self.rows("pages", cx), self.rows("facts", cx), reason, now_ms());
        self.run(changes, format!("{} not in the Library", count(list.len())), cx);
    }

    pub fn confirm(&mut self, f: &Row, cx: &mut App) {
        let undo = json!({ "at": f.get("at").cloned().unwrap_or(Value::Null) });
        self.edit_one("facts", f, json!({ "at": now_ms() }), undo, "Checked today", cx);
    }

    pub fn set_state(&mut self, f: &Row, retire: bool, cx: &mut App) {
        let (to, from, done) = if retire {
            (json!("retired"), Value::Null, "Moved under Before")
        } else {
            (Value::Null, json!("retired"), "It is true again")
        };
        self.edit_one("facts", f, json!({ "state": to }), json!({ "state": from }), done, cx);
    }

    pub fn resolve(&mut self, f: &Row, cx: &mut App) {
        let undo = json!({ "contested": f.get("contested").cloned().unwrap_or(Value::Null) });
        self.edit_one("facts", f, json!({ "contested": null }), undo, "Marked as settled", cx);
    }

    pub fn close(&mut self) {
        self.editing = None;
    }

    // The fact whose words are open, with the words it has.
    pub fn edited(&self, cx: &App) -> Option<(Row, String)> {
        let f = self.find(self.editing.as_ref()?, cx)?;
        let words = text(&f, "text").to_owned();
        Some((f, words))
    }

    // An open field that was not typed in shows what its fact says now.
    pub fn follow(&mut self, window: &mut Window, cx: &mut App) {
        if let Some((_, row)) = self.edited(cx) {
            self.edit.follow(&row, window, cx);
        }
    }

    pub fn start_edit(&mut self, f: &Row, window: &mut Window, cx: &mut App) {
        self.editing = Some(key(f));
        self.edit
            .fill(format!("claim:{}:text", key(f)), text(f, "text"), window, cx);
        self.edit.input.update(cx, |i, cx| i.focus(window, cx));
    }

    // The text wins or gives way in the open field.
    pub fn settle(&mut self, pick: Pick, window: &mut Window, cx: &mut App) {
        if let Some((_, row)) = self.edited(cx) {
            self.edit.settle(&row, pick, window, cx);
        }
        self.edit.input.update(cx, |i, cx| i.focus(window, cx));
    }

    // The fact, its words and what was typed, once that may be written. The field is emptied then.
    fn typed(&mut self, window: &mut Window, cx: &mut App) -> Option<(Row, String, String)> {
        let Some((f, row)) = self.edited(cx) else {
            self.note.say("Not saved: this fact is gone", Vec::new());
            return None;
        };
        self.edit.follow(&row, window, cx);
        let typed = self.edit.text(cx).trim().to_owned();
        if typed.is_empty() || !self.edit.may_save(&row, cx) {
            return None;
        }
        if let Some(kind) = never_store(&typed) {
            self.note.say(format!("Not saved: it contains {kind}"), Vec::new());
            return None;
        }
        self.edit.clear(window, cx);
        self.editing = None;
        Some((f, row, typed))
    }

    // True once the window is done with. `sure` is false for words that may be right as well: both are said then.
    pub fn save_edit(&mut self, sure: bool, window: &mut Window, cx: &mut App) -> bool {
        let Some((f, row, typed)) = self.typed(window, cx) else {
            return false;
        };
        if !sure {
            let note = if typed == row { "" } else { &typed };
            let c = json!({ "by": "you", "at": now_ms(), "note": note }).to_string();
            let undo = json!({ "contested": f.get("contested").cloned().unwrap_or(Value::Null) });
            self.edit_one(
                "facts",
                &f,
                json!({ "contested": c }),
                undo,
                "Marked as not settled",
                cx,
            );
        } else if let Some(next) = edited_claim_text(Some(&row), &typed) {
            let old = json!({ "text": row });
            self.edit_one("facts", &f, json!({ "text": next }), old, "Saved", cx);
        }
        true
    }

    // Approves the open fact with the words that were typed.
    pub fn approve_edit(&mut self, window: &mut Window, cx: &mut App) -> Option<Row> {
        let (f, row, typed) = self.typed(window, cx)?;
        let list = std::slice::from_ref(&f);
        let mut changes = rules::approve_all_changes(list, self.rows("pages", cx), self.rows("facts", cx), now_ms());
        if let (Some(next), Some(first)) = (edited_claim_text(Some(&row), &typed), changes.first_mut()) {
            first.patch.insert("text".into(), json!(next));
            first.undo.insert("text".into(), json!(row));
        }
        self.run(changes, format!("{} in the Library", count(1)), cx);
        Some(f)
    }
}
