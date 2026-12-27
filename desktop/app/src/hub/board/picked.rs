// The tasks that are picked together, the bar over the foot of the page while there are any, and what can be done with them.
use gpui_kit::prelude::*;
use gpui_kit::*;
use serde_json::json;
use tilework_gpui::{ActionBar, Button, Command, CommandPalette};

use super::bar::Open;
use super::looks::Look;
use super::rules::{COLUMNS, Card, FIRST_COLUMN, column_label, drop_order};
use super::view::{mark_of, titled};
use super::{
    Board, Delete, DropFilter, NewTask, OpenDisplay, OpenFilter, Pick, PickAll, SetProject, SetStatus, moved_patch,
};
use crate::hub::undo::Change;
use crate::shell::OpenPalette;
use crate::theme::Theme;
use crate::theme::press::on;

// A list to choose from, for the picked tasks or the one the keys are on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Ask {
    Actions,
    Status,
    Project,
}

#[derive(Default)]
pub(super) struct Picked {
    ids: Vec<String>,
    // Where a run picked with Shift starts.
    from: Option<String>,
    pub ask: Option<Ask>,
    // What the list acts on when it was opened from a row that is not picked.
    of: Option<String>,
}

impl Picked {
    pub fn has(&self, id: &str) -> bool {
        self.ids.iter().any(|i| i == id)
    }

    // False when there was nothing to let go.
    pub fn clear(&mut self) -> bool {
        self.from = None;
        !std::mem::take(&mut self.ids).is_empty()
    }
}

fn tasks(n: usize) -> String {
    if n == 1 {
        "1 task".to_owned()
    } else {
        format!("{n} tasks")
    }
}

impl Board {
    // Picks a task or lets it go. With `run` it picks all from the last one to this one.
    pub(super) fn pick(&mut self, id: &str, run: bool, cx: &mut Context<Self>) {
        let ids = self.listed(cx);
        let at = |id: &str| ids.iter().position(|i| i == id);
        let from = self.picked.from.as_deref().filter(|_| run).and_then(at);
        match (from, at(id)) {
            (Some(a), Some(b)) => {
                for id in &ids[a.min(b)..=a.max(b)] {
                    if !self.picked.has(id) {
                        self.picked.ids.push(id.clone());
                    }
                }
            }
            _ if self.picked.has(id) => self.picked.ids.retain(|i| i != id),
            _ => self.picked.ids.push(id.to_owned()),
        }
        self.picked.from = Some(id.to_owned());
        self.cursor = Some(id.to_owned());
        cx.notify();
    }

    pub(super) fn pick_all(&mut self, cx: &mut Context<Self>) {
        self.picked.ids = self.listed(cx);
        cx.notify();
    }

    pub(super) fn pick_column(&mut self, col: &str, cx: &mut Context<Self>) {
        let shown = self.shown(cx);
        let of = shown.columns.iter().filter(|(c, _)| *c == col);
        self.picked.ids = of.flat_map(|(_, cards)| cards).map(|card| card.id.clone()).collect();
        cx.notify();
    }

    // The keys that act on the tasks of a list. None does anything while a task, the search or the list of projects shows.
    pub(super) fn pick_keys(&self, el: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        let lists = self.task.is_none() && !self.find.on && (!self.projects.on || self.projects.open.is_some());
        if !lists {
            return el.on_action(cx.listener(|b, _: &NewTask, window, cx| b.new_task(FIRST_COLUMN, window, cx)));
        }
        let el = el
            .on_action(cx.listener(|b, _: &Pick, _, cx| {
                if let Some(id) = b.cursor.clone() {
                    b.pick(&id, false, cx);
                }
            }))
            .on_action(cx.listener(|b, _: &PickAll, _, cx| b.pick_all(cx)))
            .on_action(cx.listener(|b, _: &OpenPalette, _, cx| {
                // Without picked tasks the app's own palette opens.
                if b.picked.ids.is_empty() {
                    cx.propagate();
                } else {
                    b.ask(Ask::Actions, cx);
                }
            }))
            .on_action(cx.listener(|b, _: &SetStatus, _, cx| b.ask(Ask::Status, cx)))
            .on_action(cx.listener(|b, _: &SetProject, _, cx| b.ask(Ask::Project, cx)))
            .on_action(cx.listener(|b, _: &Delete, _, cx| {
                b.picked.of = None;
                let cards = b.targets(cx);
                b.delete_all(&cards, cx);
            }))
            .on_action(cx.listener(|b, _: &NewTask, window, cx| b.new_task(FIRST_COLUMN, window, cx)));
        if !self.on_board() {
            return el;
        }
        el.on_action(cx.listener(|b, _: &OpenFilter, _, cx| {
            b.opened = Some(Open::Filter);
            cx.notify();
        }))
        .on_action(cx.listener(|b, _: &OpenDisplay, _, cx| {
            b.opened = Some(Open::Display);
            cx.notify();
        }))
        .on_action(cx.listener(|b, _: &DropFilter, _, cx| b.relook(Look::drop_last, cx)))
    }

    pub(super) fn ask(&mut self, ask: Ask, cx: &mut Context<Self>) {
        self.picked.of = None;
        if !self.targets(cx).is_empty() {
            self.picked.ask = Some(ask);
            cx.notify();
        }
    }

    // The same from a row: for the picked tasks when it is one of them, else for itself.
    pub(super) fn ask_of(&mut self, id: &str, ask: Ask, cx: &mut Context<Self>) {
        self.picked.of = (!self.picked.has(id)).then(|| id.to_owned());
        self.picked.ask = Some(ask);
        cx.notify();
    }

    fn targets(&self, cx: &App) -> Vec<Card> {
        let shown = self.shown(cx);
        let ids: Vec<&String> = match &self.picked.of {
            Some(id) => vec![id],
            None if self.picked.ids.is_empty() => self.cursor.iter().collect(),
            None => self.picked.ids.iter().collect(),
        };
        ids.into_iter().filter_map(|id| shown.card(id)).cloned().collect()
    }

    // The picked tasks when `card` is one of them, else only it.
    pub(super) fn with_picked(&self, card: &Card, cx: &App) -> Vec<Card> {
        if !self.picked.has(&card.id) {
            return vec![card.clone()];
        }
        let shown = self.shown(cx);
        let ids = self.picked.ids.iter();
        ids.filter_map(|id| shown.card(id)).cloned().collect()
    }

    pub(super) fn set_status(&mut self, cards: &[Card], to: &'static str, cx: &mut Context<Self>) {
        if let [card] = cards {
            return self.move_to(card, to, cx);
        }
        let shown = self.shown(cx);
        let there: Vec<Card> = shown
            .cards
            .iter()
            .filter(|c| c.column == to && c.parent.is_none())
            .cloned()
            .collect();
        let last = drop_order(&there, usize::MAX);
        let moved = cards.iter().filter(|c| c.column != to).enumerate();
        let changes: Vec<Change> = moved
            .map(|(i, card)| {
                let patch = if card.parent.is_some() {
                    json!({ "board": to })
                } else {
                    json!({ "board": to, "board_order": last + i as f64 })
                };
                Change::new("items", &card.row, moved_patch(card, patch))
            })
            .collect();
        if !changes.is_empty() {
            let text = format!("Moved {} to {}", tasks(changes.len()), column_label(to));
            self.say(text, changes, cx);
        }
    }

    // A subtask is in the project of its task.
    pub(super) fn set_projects(&mut self, cards: &[Card], to: Option<&str>, cx: &mut Context<Self>) {
        let own = cards
            .iter()
            .filter(|c| c.parent.is_none() && c.project.as_deref() != to);
        let changes: Vec<Change> = own
            .map(|c| Change::new("items", &c.row, json!({ "group_name": to })))
            .collect();
        if changes.is_empty() {
            return;
        }
        let n = tasks(changes.len());
        let text = match to {
            Some(name) => format!("Added {n} to {name}"),
            None => format!("Took {n} out of the project"),
        };
        self.say(text, changes, cx);
    }

    pub(super) fn delete_all(&mut self, cards: &[Card], cx: &mut Context<Self>) {
        let changes: Vec<Change> = cards
            .iter()
            .map(|c| Change::new("items", &c.row, json!({ "deleted": 1 })))
            .collect();
        if changes.is_empty() {
            return;
        }
        let text = if let [_] = cards {
            "Task deleted".to_owned()
        } else {
            format!("{} deleted", tasks(cards.len()))
        };
        self.picked.clear();
        self.say(text, changes, cx);
    }

    pub(super) fn picked_bar(&self, cx: &Context<Self>) -> ActionBar {
        let none = on(cx, |b, _, cx| {
            b.picked.clear();
            cx.notify();
        });
        let ask = on(cx, |b, _, cx| b.ask(Ask::Actions, cx));
        ActionBar::new("board-picked", self.picked.ids.len(), move |_, window, cx| {
            none(window, cx);
        })
        .child(
            Button::new("board-actions", "Actions")
                .icon("command")
                .on_click(move |_, window, cx| ask(window, cx)),
        )
    }

    pub(super) fn ask_el(&self, cx: &Context<Self>) -> Option<CommandPalette> {
        let ask = self.picked.ask?;
        let c = Theme::of(cx).c;
        let cards = self.targets(cx);
        let about = match cards.as_slice() {
            [] => return None,
            [card] => titled(card),
            cards => tasks(cards.len()),
        };
        let next = |label: &'static str, icon: &'static str, ask: Ask| {
            let act = on(cx, move |b, _, cx| {
                b.picked.ask = Some(ask);
                cx.notify();
            });
            Command::new(label, icon, act)
        };
        let (id, hint, commands) = match ask {
            Ask::Actions => {
                let gone = cards.clone();
                let delete = on(cx, move |b, _, cx| b.delete_all(&gone, cx));
                let commands = vec![
                    next("Change status...", "mark-half", Ask::Status).keys("s"),
                    next("Add to project...", "cube", Ask::Project).keys("shift-p"),
                    Command::new("Delete...", "trash", delete).keys("secondary-backspace"),
                ];
                ("board-ask", "Type a command or search...", commands)
            }
            Ask::Status => {
                let commands = COLUMNS.map(|col| {
                    let cards = cards.clone();
                    let (icon, color) = mark_of(col, &c);
                    let act = on(cx, move |b, _, cx| b.set_status(&cards, col, cx));
                    Command::new(column_label(col), icon, act).mark(color)
                });
                ("board-ask-status", "Change status...", commands.into())
            }
            Ask::Project => {
                let shown = self.shown(cx);
                let names = shown.projects.iter().cloned().map(Some);
                let commands = [None].into_iter().chain(names).map(|name| {
                    let (cards, label) = (cards.clone(), name.clone().unwrap_or_else(|| "No project".to_owned()));
                    let act = on(cx, move |b, _, cx| b.set_projects(&cards, name.as_deref(), cx));
                    Command::new(label, "cube", act)
                });
                ("board-ask-project", "Add to project...", commands.collect())
            }
        };
        let close = on(cx, |b, _, cx| {
            b.picked.ask = None;
            cx.notify();
        });
        let none = on(cx, |b, _, cx| {
            b.picked.ask = None;
            b.picked.clear();
            cx.notify();
        });
        Some(
            CommandPalette::new(id, close)
                .placeholder(hint)
                .about(about, none)
                .commands(commands),
        )
    }
}
