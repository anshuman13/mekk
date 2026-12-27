// How the Tasks page draws: its head, the tabs with the search and the filter, the groups with their rows, and the bar of a
// selection. The page of one task is in task_view.rs, the window for a new one in add.rs.
use std::collections::HashSet;
use std::rc::Rc;

use gpui_kit::component::input::{Escape, Input};
use gpui_kit::prelude::*;
use gpui_kit::*;
use hubstore::sync::{Row, text};
use tilework_gpui::{Button, Choices, Filter, FilterBar, GroupHeader, IconButton, SearchMenu};

use super::actions::{self, Bulk, Deed, Shift, other_profile, profile_label};
use super::line::facts;
use super::moves::first_due;
use super::old::Answer;
use super::pages::{Kind, Only, Page, Part, View, closed, late, row_end};
use super::parts::task_title;
use super::search::{match_hits, parse_query};
use super::{TaskDrag, Tasks, pickable};
use crate::hub::look;
use crate::hub::rows::{key, live};
use crate::ops::mcp::CONNECTORS_URL;
use crate::theme::Colors;
use crate::theme::menu::{self, Entry};
use crate::theme::press::{filled, on, pill, press};
use crate::theme::{Theme, kit, tokens};
use crate::time::{day, now_ms};
use crate::workspace::files::char_ranges;

// A new task that the hub does not have, while it cannot be reached.
const ONLY_HERE: &str = "Only on this device so far";
const LOADING: usize = 6;

// One line of the list: a group's head, one of its tasks, the line to more of them, or the room under them all.
#[derive(Clone, Copy, Debug)]
enum Item {
    Head(usize),
    Task(usize, usize),
    More(usize),
    End,
}

// Lets an open task be dragged to another day.
fn dragged(row: Stateful<Div>, r: &Row) -> Stateful<Div> {
    row.on_drag(TaskDrag(r.clone()), |d, _, _, cx| {
        let title = task_title(&d.0);
        cx.new(|_| kit::Dragged::new(title))
    })
}

fn mark_of(kind: Kind, c: &Colors) -> (&'static str, Hsla) {
    match kind {
        Kind::Late | Kind::NoDate => ("mark-dashed", c.fg_muted),
        Kind::Today => ("mark-half", c.mark_going),
        Kind::Open => ("mark-empty", c.fg_muted),
        Kind::Waiting => ("history", c.fg_muted),
        Kind::Done => ("pass-filled", c.mark_done),
        Kind::Person => ("person", c.fg_muted),
    }
}

impl Tasks {
    fn row_el(&self, r: &Row, p: &Part, query: &str, cx: &mut Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        let now = now_ms();
        let k = key(r);
        let picking = self.picked.is_some();
        let picked = self.picked.as_ref().is_some_and(|p| p.contains(&k));
        let done = closed(r);
        let title = Some(task_title(r))
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| "Untitled".into());
        let hits = match_hits(&title, &parse_query(query).words.join(" "));
        let words = StyledText::new(title.clone()).with_highlights(char_ranges(&title, &hits, c.accent));
        let name = div()
            .flex_1()
            .min_w_0()
            .truncate()
            .font_weight(FontWeight::MEDIUM)
            .text_color(if done { c.fg_muted } else { c.fg_strong })
            .child(words);
        // A note found by the search has no done state to switch.
        let marks = picking || pickable(r) || done;
        let mark = if !marks {
            kit::icon("note", tokens::ICON_ROW, c.fg_muted).into_any_element()
        } else if picking {
            kit::check(picked, &c).rounded(tokens::R_ROW).into_any_element()
        } else {
            look::ring(done, &c).into_any_element()
        };
        let (toggle, open) = (r.clone(), r.clone());
        let mark = div()
            .id(SharedString::from(format!("check-{k}")))
            .flex_none()
            .cursor_pointer()
            .child(mark)
            .on_click(cx.listener(move |t, _, window, cx| {
                cx.stop_propagation();
                if t.picked.is_some() {
                    t.open(&toggle, window, cx);
                } else {
                    t.toggle_done(&toggle, cx);
                }
            }));
        let here = self.hub.read(cx).only_here(r).then_some(ONLY_HERE);
        let first = first_due(r)
            .filter(|_| p.kind == Kind::Late)
            .map(|at| format!("First due {}", day(at, now)));
        let tone = if late(r, now).is_some() { c.err } else { c.fg_muted };
        let end = row_end(r, p.end, now);
        let by_mordin = done && text(r, "tags").split(' ').any(|t| t == hubstore::sync::AUTO_DONE);
        let here_now = self.cursor.as_ref() == Some(&k);
        let row = look::line(SharedString::from(format!("task-{k}")), &c)
            .cursor_pointer()
            .when(here_now, |d| d.bg(c.background_row_hover))
            .when(picked, |d| d.bg(c.background_picked))
            .child(mark)
            .child(name)
            .children(here.map(|t| look::fact(t, c.fg_muted)))
            .children(by_mordin.then(|| look::fact("Mordin closed it", c.fg_muted)))
            .children(first.map(|t| look::fact(t, c.fg_muted)))
            .children(facts(r, self.facts, &c))
            .children(end.map(|t| look::fact(t, tone)))
            .on_click(cx.listener(move |t, ev: &ClickEvent, window, cx| {
                t.focus.focus(window, cx);
                if ev.modifiers().platform {
                    t.pick(&open, cx);
                } else {
                    t.open(&open, window, cx);
                }
            }));
        let row = if pickable(r) { dragged(row, r) } else { row };
        let row = self.takes_drop(row, p, cx);
        if picking {
            return row.into_any_element();
        }
        menu::on_right_click(&k, row, self.menu(r, cx))
    }

    // A task that is dropped on a group with a day is due on it.
    fn takes_drop<E: InteractiveElement>(&self, el: E, p: &Part, cx: &Context<Self>) -> E {
        let Some(day) = p.day else { return el };
        let (label, over) = (p.label.clone(), Theme::of(cx).c.background_row_hover);
        el.drag_over::<TaskDrag>(move |d, _, _, _| d.bg(over))
            .on_drop(cx.listener(move |t, d: &TaskDrag, _, cx| t.drop_on_day(&d.0, day, &label, cx)))
    }

    // The row menu, as the phone has it.
    pub(super) fn menu(&self, r: &Row, cx: &Context<Self>) -> Rc<Vec<Entry>> {
        let now = now_ms();
        let entry = |label: &str, icon, act: fn(&Row, i64) -> Deed| {
            let (me, row) = (cx.entity().downgrade(), r.clone());
            Entry::new(label.to_string(), icon, move |_, cx| {
                let _ = me.update(cx, |t, cx| t.run(act(&row, now_ms()), cx));
            })
        };
        let (me, row) = (cx.entity().downgrade(), r.clone());
        let mut out = vec![Entry::new("Open", "arrow-right", move |window, cx| {
            let _ = me.update(cx, |t, cx| t.open(&row, window, cx));
        })];
        if pickable(r) {
            let (me, row) = (cx.entity().downgrade(), r.clone());
            out.push(Entry::new("Select", "check-all", move |window, cx| {
                let _ = me.update(cx, |t, cx| {
                    t.focus.focus(window, cx);
                    t.pick(&row, cx);
                });
            }));
            if late(r, now).is_some() {
                out.push(entry("Move to today", "arrow-up", |r, now| {
                    actions::to_today(std::slice::from_ref(r), now)
                }));
            }
            let (me, row) = (cx.entity().downgrade(), r.clone());
            out.push(Entry::new("Move", "calendar", move |window, cx| {
                let (me, row) = (me.clone(), row.clone());
                // The menu gives the keys back first.
                window.defer(cx, move |window, cx| {
                    let _ = me.update(cx, |t, cx| t.choose_move(vec![row], window, cx));
                });
            }));
        }
        match text(r, "status") {
            "done" => out.push(entry("Not done", "discard", |r, _| actions::reopen(r))),
            "dismissed" => out.push(entry("Restore", "discard", |r, _| actions::restore(r))),
            _ => {}
        }
        let other = format!(
            "Make it {}",
            profile_label(other_profile(text(r, "profile"))).to_lowercase()
        );
        out.push(entry(&other, "arrow-swap", |r, _| actions::move_profile(r)));
        out.push(entry("Delete", "trash", |r, _| actions::remove(r)).danger());
        Rc::new(out)
    }

    fn head_el(&self, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let add = press(
            "tasks-add",
            "New task",
            |b| pill(b).icon("add"),
            false,
            cx,
            |t, window, cx| {
                t.start_add(None, window, cx);
            },
        );
        look::head("pass", "Tasks", &c).child(add)
    }

    fn only_entries(&self, cx: &Context<Self>) -> Vec<Entry> {
        let entry = |only: Only| {
            let me = cx.weak_entity();
            let on = self.ask.only == Some(only);
            Entry::toggle(only.label(), on, move |_, cx| {
                let _ = me.update(cx, |t, cx| {
                    t.filtering = false;
                    t.only((!on).then_some(only), cx);
                });
            })
            .mark(only.icon(), Theme::of(cx).c.fg_muted)
        };
        Only::EACH.map(entry).into()
    }

    fn display_entries(&self, cx: &Context<Self>) -> Vec<Entry> {
        let entry = |label: &'static str, on: bool, act: fn(&mut Self)| {
            let me = cx.weak_entity();
            Entry::toggle(label, on, move |_, cx| {
                let _ = me.update(cx, |t, cx| {
                    act(t);
                    cx.notify();
                });
            })
        };
        vec![
            entry("By day", !self.ask.people, |t| t.ask.people = false),
            entry("By person", self.ask.people, |t| t.ask.people = true),
            entry("Show steps", self.facts.steps, |t| t.facts.steps = !t.facts.steps).apart(),
            entry("Show who asked", self.facts.who, |t| t.facts.who = !t.facts.who),
        ]
    }

    fn bar_el(&self, cx: &mut Context<Self>) -> Div {
        let me = cx.weak_entity();
        let at = View::EACH.iter().position(|v| v.0 == self.ask.view);
        let tabs = Choices::pills("tasks-views", "Views", View::EACH.map(|v| v.1), at).on_pick(move |i, window, cx| {
            let view = View::EACH[*i].0;
            let _ = me.update(cx, |t, cx| t.show(view, window, cx));
        });
        let me = cx.weak_entity();
        let button = IconButton::new("tasks-filter", "Filter", "funnel-lines").round();
        let filter = SearchMenu::new("tasks-filter-menu", button, self.only_entries(cx))
            .placeholder("Filter...")
            .open(self.filtering)
            .on_open_change(move |open, _, cx| {
                let _ = me.update(cx, |t, cx| {
                    t.filtering = *open;
                    cx.notify();
                });
            });
        look::bar_row()
            .child(tabs)
            .child(div().flex_1())
            .child(look::round(
                "tasks-search",
                "search",
                "Search tasks",
                cx,
                |t, window, cx| {
                    t.start_search(window, cx);
                },
            ))
            .child(filter)
            .child(menu::icon(
                "tasks-display",
                "sliders",
                "Display options",
                self.display_entries(cx),
            ))
    }

    // Under the tabs: the search, or the filter that is on.
    fn under_bar(&self, cx: &mut Context<Self>) -> Vec<Div> {
        let c = Theme::of(cx).c;
        let find = self.finding.then(|| {
            let close = look::quiet("tasks-search-close", "close", "Close search", cx, |t, window, cx| {
                t.stop_finding(window, cx);
                t.focus.focus(window, cx);
                cx.notify();
            });
            div().flex_none().px(tokens::SPACE_8).pb(tokens::SPACE_8).child(
                kit::field(&c)
                    .px(tokens::SPACE_8)
                    .gap(tokens::SPACE_4)
                    .child(kit::icon("search", tokens::ICON, c.fg_muted))
                    .child(div().flex_1().child(Input::new(&self.search).appearance(false)))
                    .child(close),
            )
        });
        let only = self.ask.only.map(|only| {
            let clear = || on(cx, |t: &mut Self, _, cx| t.only(None, cx));
            let (remove, clear) = (clear(), clear());
            let filter = Filter::new("only", "Show")
                .icon(only.icon())
                .values(only.label(), self.only_entries(cx))
                .on_remove(move |_, window, cx| remove(window, cx));
            let bar = FilterBar::new("tasks-filters", "Filters")
                .framed()
                .filter(filter)
                .on_clear(move |_, window, cx| clear(window, cx));
            div().flex_none().px(tokens::SPACE_8).pb(tokens::SPACE_8).child(bar)
        });
        find.into_iter().chain(only).collect()
    }

    // The page's lines in order, handed to the list with the one the cursor is on.
    fn items(&self, page: &Page) -> Vec<Item> {
        let mut items = Vec::new();
        let mut cursor = None;
        for (i, p) in page.parts.iter().enumerate() {
            items.push(Item::Head(i));
            if !self.is_open(p) {
                continue;
            }
            for (j, r) in p.rows.iter().enumerate() {
                if self.cursor.as_ref().is_some_and(|c| *c == key(r)) {
                    cursor = Some(items.len());
                }
                items.push(Item::Task(i, j));
            }
            if p.more.is_some() {
                items.push(Item::More(i));
            }
        }
        items.push(Item::End);
        let rows = items.iter().map(|item| match item {
            Item::Head(i) => (format!("head:{}", page.parts[*i].label), None),
            Item::Task(i, j) => (format!("{i}:{}", key(&page.parts[*i].rows[*j])), None),
            Item::More(i) => (format!("more:{}", page.parts[*i].label), None),
            Item::End => ("end".into(), None),
        });
        self.list.set(rows.collect(), cursor);
        items
    }

    fn head_of(&self, p: &Part, cx: &Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let label = p.label.clone();
        let fold = on(cx, move |t: &mut Self, _, cx| {
            if !t.shut.remove(&label) {
                t.shut.insert(label.clone());
            }
            cx.notify();
        });
        let (icon, tone) = mark_of(p.kind, &c);
        let mut head = GroupHeader::new(format!("tasks-{}", p.label), p.label.clone())
            .mark(icon, tone)
            .on_fold(self.is_open(p), move |_, window, cx| fold(window, cx));
        if !p.rows.is_empty() && p.kind != Kind::Today {
            head = head.count(p.rows.len());
        }
        if matches!(p.kind, Kind::Today | Kind::Done) {
            head = head.tinted();
        }
        if let Some(day) = p.day {
            let add = on(cx, move |t: &mut Self, window, cx| t.start_add(Some(day), window, cx));
            head = head.on_add("New task", move |_, window, cx| add(window, cx));
        }
        let more = (p.kind == Kind::Late).then(|| {
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .right(tokens::SPACE_16)
                .flex()
                .items_center()
                .child(menu::more("tasks-late", self.late_entries(&p.rows, cx)))
        });
        let drop = self.takes_drop(div().id(SharedString::from(format!("head-{}", p.label))), p, cx);
        div()
            .relative()
            .px(tokens::SPACE_8)
            .child(drop.child(head))
            .children(more)
    }

    // What can be done with all late tasks at once.
    fn late_entries(&self, rows: &[Row], cx: &Context<Self>) -> Vec<Entry> {
        let rows = Rc::new(rows.to_vec());
        let entry = |label: &'static str, icon: &'static str, answer: Answer| {
            let (me, rows) = (cx.weak_entity(), rows.clone());
            Entry::new(label, icon, move |_, cx| {
                let _ = me.update(cx, |t, cx| t.run(answer.deed(&rows, now_ms()), cx));
            })
        };
        vec![
            entry("Move all to today", "calendar", Answer::Today),
            entry("Move all to tomorrow", "history", Answer::Another(Shift::Tomorrow)),
            entry("Drop all", "close", Answer::Drop),
        ]
    }

    fn item_el(&self, item: Item, page: &Page, cx: &mut Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        match item {
            Item::Head(i) => self.head_of(&page.parts[i], cx).into_any_element(),
            Item::Task(i, j) => {
                let p = &page.parts[i];
                let query = self.query(cx).unwrap_or_default();
                self.row_el(&p.rows[j], p, &query, cx)
            }
            Item::More(i) => {
                let label = page.parts[i].more.clone().unwrap_or_default();
                let more = press(
                    format!("tasks-more-{i}"),
                    label,
                    Button::quiet,
                    false,
                    cx,
                    |t, _, cx| {
                        t.ask.more += 1;
                        cx.notify();
                    },
                );
                let _ = &c;
                div()
                    .flex()
                    .px(tokens::SPACE_8)
                    .py(tokens::SPACE_4)
                    .child(more)
                    .into_any_element()
            }
            Item::End => div().h(tokens::SPACE_24).into_any_element(),
        }
    }

    fn bulk_el(&self, n: usize, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let enabled = n > 0;
        let act = |id: &'static str, label: &'static str, kind: Bulk| {
            Button::new(id, label)
                .disabled(!enabled)
                .on_click(cx.listener(move |t, _, _, cx| t.bulk(kind, cx)))
        };
        let shift = Button::new("bulk-move", "Move").disabled(!enabled);
        let buttons = [
            act("bulk-done", "Done", Bulk::Done),
            shift.on_click(cx.listener(|t, _, window, cx| t.choose_move(t.picked_rows(cx), window, cx))),
            act("bulk-delete", "Delete", Bulk::Delete),
        ];
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(tokens::SPACE_8)
            .mx_auto()
            .mb(tokens::SPACE_12)
            .w_full()
            .max_w(kit::COLUMN_W - px(64.))
            .py(tokens::SPACE_8)
            .px(tokens::SPACE_12)
            .rounded(tokens::R_CARD)
            .border_1()
            .border_color(c.border_card)
            .bg(c.surf_bg)
            .shadow_md()
            .child(
                div()
                    .flex_1()
                    .whitespace_nowrap()
                    .font_weight(FontWeight::MEDIUM)
                    .child(format!("{n} selected")),
            )
            // On a line of their own where they do not fit beside the count.
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(tokens::SPACE_8)
                    .children(buttons)
                    .child(
                        Button::new("bulk-cancel", "Cancel")
                            .quiet()
                            .on_click(cx.listener(|t, _, _, cx| {
                                t.picked = None;
                                cx.notify();
                            })),
                    ),
            )
    }
}

impl Tasks {
    // A page without rows, and why.
    fn nothing_el(&self, page: &Page, cx: &mut Context<Self>) -> Option<Div> {
        let c = Theme::of(cx).c;
        if page.blank && self.ask.view != View::Week && self.query(cx).is_none() {
            let new = press("tasks-first", "New task", filled, false, cx, |t, window, cx| {
                t.start_add(None, window, cx);
            });
            let reads = press(
                "tasks-reads",
                "Choose what Mordin reads",
                pill,
                false,
                cx,
                |_, _, cx| {
                    cx.open_url(CONNECTORS_URL);
                },
            );
            let line = "Write one here, or let Mordin find them in your meetings, Slack and mail.";
            return Some(look::nothing("stack", "No tasks yet", line, [new, reads], &c));
        }
        let none = page.parts.iter().all(|p| p.rows.is_empty() && p.day.is_none());
        let says = match self.ask.view {
            _ if self.query(cx).is_some() || self.ask.only.is_some() => "No task matches.",
            View::Done => "Nothing is finished yet.",
            _ => "No tasks",
        };
        none.then(|| look::nothing("pass", says, "", [], &c))
    }

    fn list_el(&self, note: Option<Div>, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let page = self.shows(cx);
        let picked_n = self.picked.as_ref().map(|p| {
            let open: HashSet<String> = live(self.hub.read(cx).rows("items"))
                .filter(|r| pickable(r))
                .map(key)
                .collect();
            p.iter().filter(|k| open.contains(*k)).count()
        });
        let hub = self.hub.read(cx);
        // While the sync fails a page may only look empty, and the line over it says so.
        let (reading, unread) = (hub.reading(), hub.unread());
        let body = if reading {
            div()
                .px(tokens::SPACE_16)
                .child(kit::loading_lines("tasks-loading", LOADING))
                .into_any_element()
        } else if unread {
            div().into_any_element()
        } else if let Some(none) = self.nothing_el(&page, cx) {
            none.size_full().into_any_element()
        } else {
            let items = self.items(&page);
            let rows = page.clone();
            self.list
                .view(cx.processor(move |t, i: usize, _, cx| t.item_el(items[i], &rows, cx)))
                .into_any_element()
        };
        let list = div()
            .id("task-list")
            .key_context(super::CONTEXT)
            .track_focus(&self.focus)
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .on_action(cx.listener(Self::next_row))
            .on_action(cx.listener(Self::prev_row))
            .on_action(cx.listener(Self::move_before))
            .on_action(cx.listener(Self::move_after))
            .on_action(cx.listener(Self::open_row))
            .on_action(cx.listener(Self::pick_key))
            .on_action(cx.listener(Self::add_key))
            .on_action(cx.listener(Self::search_key))
            .on_action(cx.listener(Self::week_key))
            .child(self.head_el(cx))
            .children(look::not_synced(&self.hub, "Your list", &c, cx))
            .child(self.bar_el(cx))
            .children(self.under_bar(cx))
            .child(div().flex_1().min_h_0().child(body));
        div()
            .flex()
            .flex_col()
            .size_full()
            .child(
                // The note stays over the list, above the bar of a selection.
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .child(list)
                    .children(note),
            )
            .children(picked_n.map(|n| self.bulk_el(n, cx)))
    }
}

impl Render for Tasks {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = Theme::of(cx).c;
        let close = cx.listener(|t, yes: &bool, window, cx| t.close_note(*yes, window, cx));
        let note = self.note.el("tasks-note", close, &c);
        let page = match self.task.clone() {
            Some(task) => {
                let room = self.room;
                task.update(cx, |t, _| t.room = room);
                div().size_full().child(task).children(note)
            }
            None => self.list_el(note, cx),
        };
        div()
            .id("tasks")
            .relative()
            .size_full()
            .on_action(cx.listener(|t, _: &Escape, window, cx| t.cancel(window, cx)))
            // From the list or the open task.
            .on_action(cx.listener(Self::cancel_key))
            .on_action(cx.listener(Self::done_key))
            .on_action(cx.listener(Self::move_key))
            .on_action(cx.listener(Self::remove_key))
            .child(page)
            .children(self.choosing.as_ref().map(|c| c.0.clone()))
            .children(self.dating.as_ref().map(|d| d.0.clone()))
    }
}
