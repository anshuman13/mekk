// The list of routines: those that failed, those that are on by their next run, the checks a session set, and those that
// are off. Without any it offers three to start from.
use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::*;
use hubstore::sync::{Row, num, text};
use tilework_gpui::{Button, GroupHeader};

use super::rules::{PRESETS, can_run_now, failed_run, job_name, row_ends};
use super::{Back, CONTEXT, EditPrompt, JobRuns, Jobs, New, PAGE, Remove, RunNow, Switch};
use crate::hub::look;
use crate::hub::memory::OpenSession;
use crate::hub::rows::key;
use crate::theme::Colors;
use crate::theme::kit::Tip as _;
use crate::theme::menu::{self, Entry};
use crate::theme::press::on;
use crate::theme::{Theme, dialog, keys, kit, tokens};
use crate::time::now_ms;

const FAILED: &str = "Failed";
const ON: &str = "On";
const SET: &str = "Set by a session";
const OFF: &str = "Off";

#[derive(Clone)]
enum Item {
    Head(&'static str, usize),
    // A routine by its place in the list, and a check of a session.
    Job(usize),
    Cron(usize),
    End,
}

pub fn entry(
    label: &'static str,
    icon: &'static str,
    cx: &Context<Jobs>,
    run: impl Fn(&mut Jobs, &mut Window, &mut Context<Jobs>) + 'static,
) -> Entry {
    let me = cx.entity().downgrade();
    Entry::new(label, icon, move |window, cx| {
        let _ = me.update(cx, |p, cx| run(p, window, cx));
    })
}

pub fn delete_entry(j: &Row, cx: &Context<Jobs>) -> Entry {
    let row = j.clone();
    entry("Delete", "trash", cx, move |p, _, cx| p.ask_delete(&row, cx)).danger()
}

// The keys that act on one routine, on its row in the list and anywhere on its page.
fn with_keys<E: InteractiveElement>(el: E, j: &Row, cx: &Context<Jobs>) -> E {
    let (run, flip, delete) = (j.clone(), j.clone(), j.clone());
    el.on_action(cx.listener(move |p, _: &RunNow, _, cx| p.run_now(&run, cx)))
        .on_action(cx.listener(move |p, _: &Switch, _, cx| p.flip(&flip, cx)))
        .on_action(cx.listener(move |p, _: &Remove, _, cx| p.ask_delete(&delete, cx)))
}

// "in 20 min", or when.
fn in_time(at: i64, now: i64) -> String {
    let min = (at - now + 59_999) / 60_000;
    match min {
        ..=0 => "now".into(),
        1..60 => format!("in {min} min"),
        _ => crate::time::meeting_when(at, now),
    }
}

fn ends(about: String, next: String, c: &Colors) -> [Div; 2] {
    let about = div()
        .min_w_0()
        .max_w(relative(0.5))
        .text_size(tokens::TEXT_META)
        .text_color(c.fg_muted)
        .child(kit::cut(about));
    let next = look::fact(next, c.fg_muted).min_w(px(72.)).flex().justify_end();
    [about, next]
}

impl Jobs {
    fn job_row(&self, (j, runs): &JobRuns, cx: &mut Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        let now = now_ms();
        let (about, next) = row_ends(j, runs, now, &self.hub.read(cx).paused);
        let is_on = num(j, "enabled") != 0;
        let k = key(j);
        let (open, flip) = (j.clone(), j.clone());
        let row = look::line(SharedString::from(format!("job-{k}")), &c).cursor_pointer();
        let turn = cx.listener(move |p, _: &ClickEvent, _, cx| {
            // The row it sits in stays shut.
            cx.stop_propagation();
            p.flip(&flip, cx);
        });
        let switch = kit::toggle(ElementId::Name(format!("job-on-{k}").into()), job_name(j), is_on, &c)
            .tip(if is_on { "Turn off" } else { "Turn on" })
            .on_click(turn);
        let row = with_keys(kit::stop(row, &c, cx), j, cx)
            .child(kit::icon("history", tokens::ICON_ROW, c.fg_muted))
            .child(look::name(job_name(j), &c))
            .children(ends(about, next, &c))
            .child(switch)
            .on_click(cx.listener(move |p, _, window, cx| p.open_job(&open, window, cx)));
        let mut entries = Vec::new();
        if can_run_now(j, text(j, "prompt"), runs, now) {
            let run = j.clone();
            entries.push(entry("Run now", "play", cx, move |p, _, cx| p.run_now(&run, cx)));
        }
        entries.push(delete_entry(j, cx));
        menu::on_right_click(&k, row, Rc::new(entries))
    }

    // The checks and timers of the chats that are open, by their next run.
    fn checks(&self, cx: &App) -> Vec<(String, String, String, Option<i64>)> {
        let live = &self.store.read(cx).chats.live;
        let of = |c: &crate::net::ChatCron| {
            let chat = live.iter().find(|l| l.id == c.chat)?;
            Some((c.text.clone(), chat.title.clone(), chat.session_id.clone()?, c.next))
        };
        let mut out: Vec<_> = self.crons.iter().filter_map(of).collect();
        out.sort_by_key(|(.., next)| next.unwrap_or(i64::MAX));
        out
    }

    fn cron_row(
        &self,
        i: usize,
        (words, title, session, next): (String, String, String, Option<i64>),
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let c = Theme::of(cx).c;
        let next = next.map_or_else(String::new, |at| in_time(at, now_ms()));
        kit::stop(look::line(("job-cron", i), &c).cursor_pointer(), &c, cx)
            .child(kit::icon("history", tokens::ICON_ROW, c.fg_muted))
            .child(look::name(words, &c))
            .children(ends(title, next, &c))
            .on_click(cx.listener(move |_, _, _, cx| cx.emit(OpenSession(session.clone()))))
            .into_any_element()
    }

    fn group_head(&self, name: &'static str, n: usize, cx: &mut Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        let fold = on(cx, move |p: &mut Self, _, cx| {
            if !p.folded.remove(name) {
                p.folded.insert(name);
            }
            cx.notify();
        });
        let (icon, tone) = match name {
            FAILED => ("error", c.err),
            SET => ("comment", c.fg_muted),
            OFF => ("mark-empty", c.fg_muted),
            _ => ("history", c.fg_muted),
        };
        let head = GroupHeader::new(format!("jobs-{name}"), name)
            .mark(icon, tone)
            .count(n)
            .on_fold(!self.folded.contains(name), move |_, window, cx| fold(window, cx));
        div()
            .px(tokens::SPACE_8)
            .pb(tokens::SPACE_2)
            .child(head)
            .into_any_element()
    }

    fn list_el(&self, cx: &mut Context<Self>) -> List {
        let jobs = self.jobs(cx);
        let checks = self.checks(cx);
        let now = now_ms();
        let place = |(j, runs): &JobRuns| {
            if num(j, "enabled") == 0 {
                OFF
            } else if failed_run(j, runs, now).is_some() {
                FAILED
            } else {
                ON
            }
        };
        let mut items: Vec<(Item, String)> = Vec::new();
        for name in [FAILED, ON, SET, OFF] {
            let rows: Vec<(Item, String)> = if name == SET {
                (0..checks.len())
                    .map(|i| (Item::Cron(i), format!("cron:{i}")))
                    .collect()
            } else {
                let of = jobs.iter().enumerate().filter(|(_, j)| place(j) == name);
                of.map(|(i, (j, _))| (Item::Job(i), key(j))).collect()
            };
            if rows.is_empty() {
                continue;
            }
            items.push((Item::Head(name, rows.len()), name.to_owned()));
            if !self.folded.contains(name) {
                items.extend(rows);
            }
        }
        items.push((Item::End, "end".into()));
        self.list
            .set(items.iter().map(|(_, k)| (k.clone(), None)).collect(), None);
        self.list.view(cx.processor(move |p: &mut Self, i: usize, _, cx| {
            let el = match &items[i].0 {
                Item::Head(name, n) => p.group_head(name, *n, cx),
                Item::Job(i) => p.job_row(&jobs[*i], cx),
                Item::Cron(i) => p.cron_row(*i, checks[*i].clone(), cx),
                Item::End => div().h(tokens::SPACE_24).into_any_element(),
            };
            div().child(el).into_any_element()
        }))
    }

    // Three to start from, and one of your own.
    fn first_el(&self, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let over = c.background_row_hover;
        // The checks of sessions run without a routine too.
        let checks = self.checks(cx);
        let checks = (!checks.is_empty()).then(|| {
            let rows: Vec<AnyElement> = checks
                .into_iter()
                .enumerate()
                .map(|(i, check)| self.cron_row(i, check, cx))
                .collect();
            div()
                .flex_none()
                .pt(tokens::SPACE_8)
                .child(self.group_head(SET, rows.len(), cx))
                .children((!self.folded.contains(SET)).then_some(rows).into_iter().flatten())
        });
        let cards = PRESETS.iter().enumerate().map(|(i, p)| {
            div()
                .id(("job-preset", i))
                .role(Role::Button)
                .aria_label(p.name)
                .flex()
                .flex_col()
                .flex_1()
                .min_w(px(180.))
                .gap(tokens::SPACE_4)
                .p(tokens::SPACE_16)
                .rounded(tokens::R_CONTROL)
                .border_1()
                .border_color(c.border)
                .cursor_pointer()
                .hover(move |d| d.bg(over))
                .text_size(tokens::TEXT_SMALL)
                .child(
                    div()
                        .pb(tokens::SPACE_12)
                        .child(kit::icon("history", tokens::ICON_ROW, c.fg_muted)),
                )
                .child(
                    div()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(c.fg_strong)
                        .child(p.name),
                )
                .child(div().text_color(c.fg_muted).child(p.about))
                .on_click(cx.listener(move |p, _, window, cx| p.start_new(Some(i), window, cx)))
        });
        let own = on(cx, |p: &mut Self, window, cx| p.add(window, cx));
        let first = div().flex().flex_1().min_h_0().items_center().justify_center();
        div().flex().flex_col().size_full().children(checks).child(
            first.child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(tokens::SPACE_24)
                    .w_full()
                    .max_w(look::TEXT_W)
                    .px(tokens::SPACE_24)
                    .child(look::title("What should Mordin do by itself?", &c))
                    .child(div().flex().flex_wrap().w_full().gap(tokens::SPACE_8).children(cards))
                    .child(
                        Button::new("job-first", "Write your own")
                            .primary()
                            .round()
                            .on_click(move |_, window, cx| own(window, cx)),
                    ),
            ),
        )
    }

    fn list_page(&self, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let new = on(cx, |p: &mut Self, window, cx| p.add(window, cx));
        let head = look::head("sync", "Routines", &c).child(
            Button::new("job-new", "New routine")
                .icon("add")
                .round()
                .on_click(move |_, window, cx| new(window, cx)),
        );
        let hub = self.hub.read(cx);
        let read = hub.tables.contains_key("jobs");
        let none = self.jobs(cx).is_empty();
        let body = if !read {
            div()
                .p(tokens::SPACE_16)
                .child(kit::loading_lines("jobs-loading", 6))
                .into_any_element()
        } else if none && !hub.unread() {
            self.first_el(cx).into_any_element()
        } else {
            div()
                .size_full()
                .pt(tokens::SPACE_8)
                .child(self.list_el(cx))
                .into_any_element()
        };
        look::page()
            .child(head)
            .children(look::not_synced(&self.hub, "This list", &c, cx))
            .child(div().flex_1().min_h_0().child(body))
    }

    fn question(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let row = self.deleting.clone()?;
        let ask = dialog::dialog(
            "job-delete",
            "Delete this routine and its runs?",
            "The tasks it added stay.",
            "Delete",
            cx.listener(move |p, _, window, cx| {
                p.deleting = None;
                p.remove(&row, window, cx);
            }),
            cx.listener(|p, _, _, cx| {
                p.deleting = None;
                cx.notify();
            }),
        );
        Some(ask.deletes().into_any_element())
    }
}

impl Render for Jobs {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = Theme::of(cx).c;
        let job = self.job(cx);
        let (body, scroll) = match &job {
            Some(j) => {
                let scroll = self.page.show(self.open.as_deref().unwrap_or_default(), true).clone();
                let page = div()
                    .id("job-page")
                    .size_full()
                    .overflow_y_scroll()
                    .restrict_scroll_to_axis()
                    .track_scroll(&scroll)
                    .child(self.page_el(j, cx));
                let body = look::page()
                    .child(self.page_head(j, cx))
                    .children(look::not_synced(&self.hub, "This page", &c, cx))
                    .child(div().flex_1().min_h_0().child(page));
                (body, Some(scroll))
            }
            None => (self.list_page(cx), None),
        };
        let note = self.note.clone().map(|n| {
            let undo = self.undo.is_some().then(|| {
                kit::action("jobs-undo", "Undo", "history", &c).on_click(cx.listener(|p, _, _, cx| p.undo_last(cx)))
            });
            let close =
                kit::icon_button("jobs-note-close", "Close", "close", &c).on_click(cx.listener(|p, _, _, cx| {
                    p.note = None;
                    p.undo = None;
                    cx.notify();
                }));
            kit::note(n, c.fg_strong, undo.into_iter().chain([close]).collect(), &c)
        });
        let context = if job.is_some() { PAGE } else { CONTEXT };
        let root = keys::over(div().id("jobs"), context, scroll.as_ref());
        let root = match &job {
            Some(j) => {
                with_keys(root, j, cx).on_action(cx.listener(|p, _: &EditPrompt, window, cx| p.edit_prompt(window, cx)))
            }
            None => root.on_action(cx.listener(|p, _: &New, window, cx| p.add(window, cx))),
        };
        root.track_focus(&self.focus)
            .on_action(cx.listener(|p, _: &Back, window, cx| p.escape(window, cx)))
            .on_action(cx.listener(|p, _: &gpui_kit::component::input::Escape, window, cx| p.escape(window, cx)))
            .size_full()
            .child(kit::noted(body, note))
            .children(self.question(cx))
            .children(self.new_el(cx))
    }
}
