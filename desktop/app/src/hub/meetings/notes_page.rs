// Notes for a meeting that is in no calendar. They are a meeting of their own, which is made with the first words, so an
// empty page leaves nothing behind.
use gpui_kit::component::input::Textarea;
use gpui_kit::prelude::*;
use gpui_kit::*;
use hubstore::sync::{Row, text};
use serde_json::{Value, json};
use tilework_gpui::SearchMenu;

use super::rules::{display_name, people_of};
use super::side::when_line;
use super::{Meetings, View};
use crate::hub::look;
use crate::hub::rows::{key, written};
use crate::hub::tasks::actions::Deed;
use crate::hub::tasks::add::names;
use crate::hub::undo::{Change, obj};
use crate::theme::menu::Entry;
use crate::theme::press::{filled, press};
use crate::theme::{Theme, kit, tokens};
use crate::time::now_ms;

const NOTES: &str = "note:";

// Notes of yours, also those made on the phone.
pub fn is_notes(m: &Row) -> bool {
    let id = text(m, "id");
    !id.starts_with("cal:") && !id.starts_with("block:")
}

// The page in the hub's own words, before there is anything to save.
fn blank(now: i64) -> Row {
    obj(json!({
        "id": format!("{NOTES}{}", uuid::Uuid::new_v4()),
        "profile": "work",
        "version": 0,
        "title": "",
        "starts_at": now,
        "ends_at": now,
        "updated_at": now,
        "deleted": 0,
    }))
}

impl Meetings {
    pub(super) fn new_notes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.save_typed(cx);
        let row = blank(now_ms());
        let k = key(&row);
        self.blank = Some(row);
        self.go(View::Meeting(k), window, cx);
        self.titled.input.update(cx, |i, cx| i.focus(window, cx));
    }

    // Writes to a meeting. The first words of new notes bring the times and the name along that make them a meeting.
    pub(super) fn write_meeting(&mut self, m: Row, patch: Value, cx: &mut Context<Self>) {
        let mut patch = obj(patch);
        if self.blank.as_ref().is_some_and(|b| key(b) == key(&m)) {
            for field in ["title", "starts_at", "ends_at"] {
                let value = m.get(field).cloned().unwrap_or(Value::Null);
                patch.entry(field.to_string()).or_insert(value);
            }
            if let Some(blank) = &mut self.blank {
                blank.extend(patch.clone());
            }
        }
        self.hub.update(cx, |h, cx| h.edit_row("meetings", m, patch, cx));
    }

    pub(super) fn save_title(&mut self, cx: &mut Context<Self>) {
        let Some(m) = self.noted(cx).filter(is_notes) else {
            return;
        };
        if let Some(typed) = self.titled.take(
            text(&m, "title"),
            |t| t.split_whitespace().collect::<Vec<_>>().join(" "),
            cx,
        ) {
            self.write_meeting(m, json!({ "title": typed }), cx);
        }
    }

    // Your notes of a meeting go. Notes that are a meeting of their own go with it. The note can bring them back.
    pub(super) fn delete_notes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.deleting = false;
        self.save_typed(cx);
        let Some(m) = self.noted(cx) else { return };
        let was = self.notes.text(cx);
        let own = is_notes(&m);
        let patch = if own {
            json!({ "deleted": 1 })
        } else {
            json!({ "notes": "" })
        };
        let mut change = Change::new("meetings", &m, patch);
        if !own {
            // What was typed just now may not be read back yet.
            change.undo.insert("notes".into(), json!(was));
        }
        if own {
            self.blank = None;
            self.notes_for = None;
            self.back(window, cx);
        }
        self.run(
            Deed {
                said: "Notes deleted".into(),
                changes: vec![change],
            },
            cx,
        );
    }

    fn add_person(&mut self, m: &Row, name: &str, cx: &mut Context<Self>) {
        let mut people = people_of(m);
        if !people.iter().any(|p| super::rules::same_name(p, name)) {
            people.push(name.to_string());
            let list = serde_json::to_string(&people).unwrap_or_default();
            self.write_meeting(m.clone(), json!({ "people": list }), cx);
        }
        cx.notify();
    }

    fn take_person(&mut self, m: &Row, at: usize, cx: &mut Context<Self>) {
        let mut people = people_of(m);
        if at < people.len() {
            people.remove(at);
            let list = serde_json::to_string(&people).unwrap_or_default();
            self.write_meeting(m.clone(), json!({ "people": list }), cx);
        }
        cx.notify();
    }

    pub(super) fn notes_page(&mut self, m: Row, narrow: bool, cx: &mut Context<Self>) -> Div {
        let title = self.titled.text(cx);
        let title = if title.trim().is_empty() {
            "New notes".to_string()
        } else {
            title
        };
        let done = press("notes-done", "Done", filled, false, cx, |p, window, cx| {
            p.up_to(&View::List, window, cx);
        });
        let entries = self.delete_notes_entry(cx).into_iter().collect();
        let head = self.meeting_head(title, entries, vec![done], cx);
        let kept = self.kept_el(cx);
        let field = self.notes.input.focus_handle(cx);
        self.page.set(vec![("notes".to_string(), Some(field))], None);
        let list = self.page.view(cx.processor(move |p: &mut Self, _: usize, _, cx| {
            let c = Theme::of(cx).c;
            let clash = p.titled.line(
                "notes-title-line",
                text(&m, "title"),
                &written(&m, "title", now_ms()),
                cx.listener(|p, pick, window, cx| {
                    if let Some(m) = p.noted(cx) {
                        p.titled.settle(text(&m, "title"), *pick, window, cx);
                        p.save_title(cx);
                        cx.notify();
                    }
                }),
                &c,
                cx,
            );
            let name = Textarea::new(&p.titled.input)
                .appearance(false)
                .text_size(tokens::TEXT_PAGE_TITLE)
                .line_height(tokens::LINE_TITLE)
                .font_weight(FontWeight::SEMIBOLD);
            let main = div()
                .flex()
                .flex_col()
                .child(div().mx(px(-11.)).text_color(c.fg_strong).child(name))
                .children(clash)
                .child(p.notes_el(&m, true, cx))
                .children(p.mine_el(&m, true, cx));
            let side = p.notes_side(&m, narrow, cx);
            Self::columns(main, Some(side), narrow).into_any_element()
        }));
        look::page()
            .child(head)
            .children(kept)
            .child(div().flex_1().min_h_0().child(list))
    }

    fn notes_side(&self, m: &Row, narrow: bool, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let icon = kit::icon("calendar", tokens::ICON, c.fg_muted);
        let time = look::side_row("side-time", icon, when_line(m, now_ms()), true, &c).cursor_default();
        let mut rows = vec![time.into_any_element()];
        for (i, p) in people_of(m).iter().enumerate() {
            let (name, of) = (display_name(p), m.clone());
            let away = kit::icon_button(SharedString::from(format!("person-away-{i}")), "Take away", "close", &c)
                .on_click(cx.listener(move |p, _, _, cx| p.take_person(&of, i, cx)));
            rows.push(
                look::side_row(("side-person", i), look::face(&name), name, true, &c)
                    .cursor_default()
                    .child(away)
                    .into_any_element(),
            );
        }
        let entries: Vec<Entry> = names(self.hub.read(cx))
            .into_iter()
            .map(|name| {
                let (of, who) = (m.clone(), name.clone());
                self.entry(name, "person", move |p, _, cx| p.add_person(&of, &who, cx), cx)
            })
            .collect();
        let add = tilework_gpui::Button::new("notes-person", "Add a person")
            .quiet()
            .icon("add");
        let menu = SearchMenu::new("notes-person-menu", add, entries).placeholder("Name...");
        rows.push(div().flex().ml(-tokens::SPACE_8).child(menu).into_any_element());
        look::side(narrow).child(look::side_group("Properties", rows, &c))
    }
}

#[cfg(test)]
mod tests {
    use hubstore::LocalStore;
    use hubstore::sync::text;
    use serde_json::json;

    use super::super::{decisions, topics};
    use super::blank;
    use crate::hub::undo::obj;

    #[test]
    fn what_a_page_adds_by_itself_is_stored() {
        let dir = std::env::temp_dir().join(format!("mekk-notes-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let store = LocalStore::new();
        store.open(&dir.join("a.db"), "1").unwrap();
        let notes = obj(json!({ "notes": "Ask for power" }));
        store.edit_row("meetings", &blank(5), &notes, 5).unwrap();
        let topic = topics::follow("Rye flour", &[], 5, 5).unwrap();
        store.edit_row("briefs", &topic.row, &topic.patch, 5).unwrap();
        let settled = decisions::brief_row("settled:m:x".into(), "work", 5);
        store
            .edit_row("briefs", &settled, &obj(json!({ "text": "both" })), 5)
            .unwrap();
        assert_eq!(text(&store.read("meetings", 6).unwrap()[0], "notes"), "Ask for power");
        assert_eq!(store.read("briefs", 6).unwrap().len(), 2);
        store.close();
        let _ = std::fs::remove_dir_all(dir);
    }
}
