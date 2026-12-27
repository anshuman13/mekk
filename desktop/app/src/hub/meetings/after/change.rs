// The two dialogs of a task that waits for a yes: Change the task, with its words, its day and who does it, and Who does
// this?, which gives it to somebody at once.
use gpui_kit::component::input::{Input, InputEvent, InputState, Position};
use gpui_kit::prelude::*;
use gpui_kit::*;
use hubstore::sync::{Row, text};
use serde_json::{Value, json};
use tilework_gpui::{Button, Modal};

use super::super::Meetings;
use super::super::rules::first_name;
use super::rules::{Someone, give_patch, who_first, who_named};
use crate::hub::rows::key;
use crate::hub::tasks::actions::{Deed, Shift};
use crate::hub::tasks::date::{DateDialog, Picked};
use crate::hub::tasks::moves::when_words;
use crate::hub::tasks::parts::{join_title, task_title};
use crate::hub::undo::Change;
use crate::theme::menu::{self, Entry};
use crate::theme::{Colors, Theme, kit, tokens};
use crate::time::{MORNING, at_hour, at_time, now_ms};

const W: Pixels = px(480.);

pub struct Changing {
    row: Row,
    // The key of its meeting.
    of: String,
    title: Entity<InputState>,
    at: Option<i64>,
    // The question who does it is open, over the task.
    who: bool,
    find: Entity<InputState>,
    dating: Option<(Entity<DateDialog>, Subscription)>,
    _subs: [Subscription; 2],
}

impl Changing {
    pub fn state(&self, cx: &App) -> Value {
        json!({ "title": self.title.read(cx).value(), "at": self.at, "who": self.who })
    }

    // What was changed, as a patch of the task.
    fn patch(&self, cx: &App) -> Row {
        let mut out = Row::new();
        let typed = self.title.read(cx).value().trim().to_string();
        if typed != task_title(&self.row) && !typed.is_empty() {
            out.insert("title".into(), json!(join_title(text(&self.row, "title"), &typed)));
        }
        if self.at != at_time(self.row.get("at")) {
            out.insert("at".into(), json!(self.at));
        }
        out
    }
}

impl Meetings {
    pub(super) fn change_task(&mut self, r: &Row, window: &mut Window, cx: &mut Context<Self>) {
        let Some(of) = self.open_key().map(str::to_string) else {
            return;
        };
        let words = task_title(r);
        let end = words.encode_utf16().count() as u32;
        let title = cx.new(|cx| {
            let mut title = InputState::new(window, cx).default_value(words);
            title.set_cursor_position(Position::new(0, end), window, cx);
            title
        });
        let find = cx.new(|cx| InputState::new(window, cx).placeholder("Find or add a person"));
        let subs = [
            cx.subscribe_in(&title, window, |p: &mut Self, _, ev: &InputEvent, _, cx| match ev {
                InputEvent::PressEnter { .. } => p.save_change(cx),
                InputEvent::Change => cx.notify(),
                _ => {}
            }),
            cx.subscribe_in(&find, window, |p: &mut Self, _, ev: &InputEvent, _, cx| match ev {
                InputEvent::PressEnter { .. } => p.take_first(cx),
                InputEvent::Change => cx.notify(),
                _ => {}
            }),
        ];
        self.after.changing = Some(Changing {
            row: r.clone(),
            of,
            title,
            at: at_time(r.get("at")),
            who: false,
            find,
            dating: None,
            _subs: subs,
        });
        cx.notify();
    }

    pub(in crate::hub::meetings) fn close_change(&mut self, cx: &mut Context<Self>) {
        self.after.changing = None;
        cx.notify();
    }

    // The task still waits for you after it.
    fn save_change(&mut self, cx: &mut Context<Self>) {
        let Some(ch) = &self.after.changing else { return };
        if ch.title.read(cx).value().trim().is_empty() {
            return;
        }
        let (row, patch) = (ch.row.clone(), ch.patch(cx));
        self.close_change(cx);
        if !patch.is_empty() {
            self.run(
                Deed {
                    said: "Task changed".into(),
                    changes: vec![Change::new("items", &row, Value::Object(patch))],
                },
                cx,
            );
        }
    }

    // With what was changed before. You alone goes back to the task.
    fn give(&mut self, who: &str, cx: &mut Context<Self>) {
        let Some(ch) = &self.after.changing else { return };
        let row = ch.row.clone();
        let mut patch = ch.patch(cx);
        if let Value::Object(give) = give_patch(&row, who) {
            patch.extend(give);
        }
        self.close_change(cx);
        self.run(
            Deed {
                said: format!("Given to {}", first_name(who)),
                changes: vec![Change::new("items", &row, Value::Object(patch))],
            },
            cx,
        );
    }

    fn ask_who(&mut self, open: bool, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(ch) = &mut self.after.changing {
            ch.who = open;
            let find = ch.find.clone();
            find.update(cx, |i, cx| i.set_value("", window, cx));
            cx.notify();
        }
    }

    fn people_for(&self, ch: &Changing, cx: &App) -> Vec<Someone> {
        let Some(m) = self.find(&ch.of, cx) else {
            return Vec::new();
        };
        let typed = ch.find.read(cx).value().trim().to_string();
        let meetings = self.meetings(cx);
        if typed.is_empty() {
            return who_first(&m, meetings, now_ms());
        }
        who_named(&typed, &m, meetings, self.items(cx))
    }

    // Enter takes the first one a search found, or adds the name.
    fn take_first(&mut self, cx: &mut Context<Self>) {
        let Some(ch) = &self.after.changing else { return };
        let typed = ch.find.read(cx).value().trim().to_string();
        if typed.is_empty() {
            return;
        }
        let first = self.people_for(ch, cx).into_iter().next().map_or(typed, |s| s.name);
        self.give(&first, cx);
    }

    fn set_due(&mut self, at: Option<i64>, cx: &mut Context<Self>) {
        if let Some(ch) = &mut self.after.changing {
            ch.at = at;
            ch.dating = None;
            cx.notify();
        }
    }

    fn pick_due(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let dialog = cx.new(|cx| DateDialog::new(window, cx));
        let sub = cx.subscribe(&dialog, |p: &mut Self, _, picked: &Picked, cx| {
            let had = p.after.changing.as_ref().and_then(|ch| ch.at);
            p.set_due(picked.0.or(had), cx);
        });
        if let Some(ch) = &mut self.after.changing {
            ch.dating = Some((dialog, sub));
        }
        cx.notify();
    }

    // The day it has, the near days, a date and none.
    fn due_el(&self, ch: &Changing, cx: &Context<Self>) -> impl IntoElement + use<> {
        let now = now_ms();
        let set = |label: String, at: Option<i64>| self.entry(label, "", move |p, _, cx| p.set_due(at, cx), cx);
        let near = [
            ("Today", Some(at_hour(now, 0, MORNING))),
            ("Tomorrow", Shift::Tomorrow.at(now)),
            ("Next week", Shift::NextWeek.at(now)),
        ];
        let mut entries: Vec<Entry> = Vec::new();
        if ch.at.is_some() && !near.iter().any(|(_, at)| *at == ch.at) {
            entries.push(set(when_words(ch.at, now), ch.at).on(true));
        }
        entries.extend(near.map(|(label, at)| set(label.into(), at).on(at == ch.at)));
        entries.push(self.entry("Pick a date", "", |p, window, cx| p.pick_due(window, cx), cx));
        entries.push(set("No date".into(), None).on(ch.at.is_none()).apart());
        menu::choose("change-due", entries)
    }

    fn task_dialog(&self, ch: &Changing, c: &Colors, cx: &Context<Self>) -> Modal {
        let label = |s: &'static str| {
            div()
                .text_size(tokens::TEXT_SMALL)
                .font_weight(FontWeight::MEDIUM)
                .text_color(c.fg_strong)
                .child(s)
        };
        let title = kit::field(c).child(div().flex_1().child(Input::new(&ch.title).appearance(false)));
        let who = kit::row("change-who", c)
            .debug_selector(|| "change-who".into())
            .child(div().flex_1().text_color(c.fg_strong).child("Who does it"))
            .child(kit::meta("You", c.fg_muted))
            .child(kit::icon("chevron-right", tokens::ICON, c.fg_muted))
            .on_click(cx.listener(|p, _, window, cx| p.ask_who(true, window, cx)));
        let due = kit::still_row("change-due-row")
            .child(div().flex_1().text_color(c.fg_strong).child("Due"))
            .child(self.due_el(ch, cx));
        let rows = vec![due.into_any_element(), who.into_any_element()];
        let body = div()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_16)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(tokens::SPACE_4)
                    .child(label("Task"))
                    .child(title),
            )
            .child(kit::list(rows, kit::ROW_PAD, c));
        let empty = ch.title.read(cx).value().trim().is_empty();
        Modal::new(
            "change-task",
            "Change the task",
            cx.listener(|p, _, _, cx| p.close_change(cx)),
        )
        .held()
        .width(W)
        .focus(&ch.title.focus_handle(cx))
        .child(body)
        .button(Button::new("change-cancel", "Cancel").on_click(cx.listener(|p, _, _, cx| p.close_change(cx))))
        .button(
            Button::new("change-save", "Save")
                .primary()
                .disabled(empty)
                .on_click(cx.listener(|p, _, _, cx| p.save_change(cx))),
        )
    }

    fn who_dialog(&self, ch: &Changing, c: &Colors, cx: &Context<Self>) -> Modal {
        let typed = ch.find.read(cx).value().trim().to_string();
        let row = |id: String, icon: Option<&str>, name: String, under: Option<String>| {
            let label = id.clone();
            kit::row(SharedString::from(id), c)
                .debug_selector(|| label)
                .tab_index(0)
                .children(icon.map(|i| kit::icon(i, tokens::ICON, c.fg_muted)))
                .child(kit::lines(name, under, c))
        };
        let found = self.people_for(ch, cx);
        let mut rows: Vec<AnyElement> = Vec::new();
        if typed.is_empty() {
            let you = row("who-you".into(), None, "You".into(), None);
            rows.push(
                you.on_click(cx.listener(|p, _, window, cx| p.ask_who(false, window, cx)))
                    .into_any_element(),
            );
        } else if found.is_empty() {
            let name = typed.clone();
            let add = row("who-add".into(), Some("add"), format!("Add {typed}"), None);
            rows.push(
                add.on_click(cx.listener(move |p, _, _, cx| p.give(&name, cx)))
                    .into_any_element(),
            );
        }
        rows.extend(found.into_iter().enumerate().map(|(i, s)| {
            let under = s.there.then(|| "Was there".to_string());
            row(format!("who-{i}"), None, s.name.clone(), under)
                .on_click(cx.listener(move |p, _, _, cx| p.give(&s.name, cx)))
                .into_any_element()
        }));
        let body = div()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_12)
            .child(kit::search(&ch.find, c))
            .child(kit::list(rows, kit::ROW_PAD, c));
        let close = cx.listener(|p, _, window, cx| p.ask_who(false, window, cx));
        Modal::new("who-does-it", "Who does this?", close)
            .width(W)
            .focus(&ch.find.focus_handle(cx))
            .child(body)
    }

    // The dialog that is open, one at a time.
    pub(in crate::hub::meetings) fn change_el(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let c = Theme::of(cx).c;
        let ch = self.after.changing.as_ref()?;
        if let Some((dates, _)) = &ch.dating {
            return Some(dates.clone().into_any_element());
        }
        Some(if ch.who {
            self.who_dialog(ch, &c, cx).into_any_element()
        } else {
            self.task_dialog(ch, &c, cx).into_any_element()
        })
    }

    // Whether the open task is still there to change: another device may have handled it.
    pub(in crate::hub::meetings) fn check_change(&mut self, cx: &mut Context<Self>) {
        let gone = self.after.changing.as_ref().is_some_and(|ch| {
            let k = key(&ch.row);
            let now = self.items(cx).iter().find(|r| key(r) == k);
            now.is_none_or(|r| !matches!(text(r, "status"), "suggested" | "unassigned"))
        });
        if gone {
            self.close_change(cx);
        }
    }
}
