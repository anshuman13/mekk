// How the page of one task draws: its head with Give it to Mordin and Done, the title and note, the steps, the message that
// asked for it with the reply, what happened, and its properties in the column beside them.
use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::component::Sizable;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::component::input::{IndentInline, Input, OutdentInline, Textarea};
use gpui_kit::component::menu::DropdownMenu as _;
use gpui_kit::prelude::*;
use gpui_kit::*;
use hubstore::sync::{Row, text};
use tilework_gpui::{Breadcrumbs, Moment, Timeline};

use super::actions::{self, profile_label};
use super::add::names;
use super::from::{chat_of, from_label, read_note};
use super::line::steps_of;
use super::moves::{date, first_due, trail, when_words};
use super::old;
use super::pages::{closed, late, made};
use super::parts::{length_words, note_of, plain_title, task_title};
use super::repeat::{is_repeat, repeat_words};
use super::rules::{Check, Proof, check_items, closed_on, is_link, kept_open, maybe_done, toggle_check};
use super::task::{TaskEvent, TaskPage};
use super::{NextField, PrevField, TASK};
use crate::hub::home::draft_of;
use crate::hub::look::{self, page_head};
use crate::hub::rows::{asked, person, status_time, title_of, written};
use crate::store::UNDO;
use crate::theme::Colors;
use crate::theme::menu::{self, Entry};
use crate::theme::press::{filled, on, pill, press};
use crate::theme::{Theme, kit, tokens};
use crate::time::{at_time, now_ms, stamp};

// A field's own room at its left, so that its text starts where the page does.
const FIELD_PAD: Pixels = px(-10.);

fn boxed(c: &Colors) -> Div {
    div()
        .p(tokens::SPACE_12)
        .rounded(tokens::R_CARD)
        .border_1()
        .border_color(c.border)
}

fn muted(line: impl Into<SharedString>, c: &Colors) -> Div {
    div()
        .text_size(tokens::TEXT_SMALL)
        .text_color(c.fg_muted)
        .child(line.into())
}

fn pressed(el: Stateful<Div>, c: &Colors) -> Stateful<Div> {
    let hover = c.background_row_hover;
    el.cursor_pointer().hover(move |d| d.bg(hover))
}

// A row of the side column that opens a menu.
fn opens(row: Stateful<Div>, id: &'static str, entries: Vec<Entry>) -> AnyElement {
    let entries = Rc::new(entries);
    let button = gpui_kit::component::button::Button::new(id)
        .ghost()
        .p_0()
        .w_full()
        .child(row.mx_0().w_full());
    let button = button.dropdown_menu_with_anchor(Anchor::TopRight, move |m, window, cx| {
        menu::fill(m, &entries, window, cx)
    });
    div().mx(-tokens::SPACE_8).child(button).into_any_element()
}

impl TaskPage {
    // What the menu does, in the order the phone has it.
    fn entries(&self, row: &Row, cx: &Context<Self>) -> Vec<Entry> {
        let me = cx.weak_entity();
        // The menu gives the keys back first, then a field or a list of choices takes them.
        let entry = |label: String, act: fn(&mut Self, &mut Window, &mut Context<Self>)| {
            let me = me.clone();
            Entry::new(label, "", move |window, cx| {
                let me = me.clone();
                window.defer(cx, move |window, cx| {
                    let _ = me.update(cx, |t, cx| act(t, window, cx));
                });
            })
        };
        let status = text(row, "status");
        let mut out = Vec::new();
        if matches!(status, "suggested" | "unassigned") && !old::waits(row) && self.answers_it(row) {
            out.push(entry("Not mine".into(), |t, _, cx| {
                t.finish(|r, _| actions::dismiss(r), cx)
            }));
        }
        out.push(entry("Add a step".into(), |t, window, cx| t.start_step(window, cx)));
        let url = text(row, "source_url").to_owned();
        if is_link(&url) {
            let label = if text(row, "source") == "slack" {
                "Open in Slack"
            } else {
                "Open where it came from"
            };
            let copied = url.clone();
            out.push(Entry::new("Copy link", "link", move |_, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(copied.clone()));
            }));
            out.push(Entry::new(label, "link-external", move |_, cx| cx.open_url(&url)));
        }
        out.push(entry("Delete".into(), |t, _, cx| t.remove(cx)).danger().apart());
        out
    }

    // The one filled button and what stands beside it. A closed task only has the way back.
    fn buttons(&self, row: &Row, cx: &mut Context<Self>) -> Vec<AnyElement> {
        if closed(row) {
            return vec![press("task-reopen", "Not done", pill, false, cx, |t, _, cx| {
                t.act(actions::reopen, cx);
            })];
        }
        let give = press(
            "task-give",
            "Give it to Mordin",
            |b| pill(b).icon("sparkle"),
            false,
            cx,
            |t, _, cx| {
                t.give(cx);
            },
        );
        match text(row, "status") {
            "suggested" | "unassigned" if !old::waits(row) => {
                let no = press("task-not-mine", "Not mine", pill, false, cx, |t, _, cx| {
                    t.finish(|r, _| actions::dismiss(r), cx);
                });
                let yes = press("task-accept", "Add to my tasks", filled, false, cx, |t, _, cx| {
                    t.act(actions::accept, cx);
                });
                vec![no, yes]
            }
            "note" => vec![press("task-make", "Make it a task", filled, false, cx, |t, _, cx| {
                t.act(actions::to_task, cx);
            })],
            _ => {
                let done = press("task-done", "Done", filled, false, cx, |t, _, cx| {
                    t.finish(|r, all| actions::done(r, all, now_ms()), cx);
                });
                vec![give, done]
            }
        }
    }

    fn head_el(&self, row: &Row, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let path = Breadcrumbs::new("task-path").step("Tasks", on(cx, |_, _, cx| cx.emit(TaskEvent::Close)));
        page_head(&c)
            .child(kit::icon("pass", tokens::ICON, c.fg_muted))
            .child(div().min_w_0().child(path.here(task_title(row))))
            .child(menu::more("task-more", self.entries(row, cx)))
            .child(div().flex_1())
            .children(self.buttons(row, cx))
    }

    fn title_el(&self, row: &Row, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let line = self.title.line(
            "task-title-line",
            &plain_title(text(row, "title")),
            &written(row, "title", now_ms()),
            cx.listener(|s, pick, window, cx| s.settle(false, *pick, window, cx)),
            &c,
            cx,
        );
        let field = Textarea::new(&self.title.input)
            .appearance(false)
            .text_size(tokens::TEXT_PAGE_TITLE)
            .line_height(tokens::LINE_TITLE)
            .font_weight(FontWeight::SEMIBOLD);
        div()
            .child(div().mx(FIELD_PAD).text_color(c.fg_strong).child(field))
            .children(line)
    }

    // The words a verdict stands on, with the way to where they were said.
    fn proof_el(proof: Proof, c: &Colors) -> Option<AnyElement> {
        let url = proof.url.filter(|u| is_link(u));
        if proof.reason.is_empty() && url.is_none() {
            return None;
        }
        let reason = Some(proof.reason).filter(|r| !r.is_empty());
        let el = boxed(c)
            .id("task-proof")
            .child(reason.unwrap_or_else(|| "Open where it was said".into()));
        Some(match url {
            Some(url) => pressed(el, c)
                .on_click(move |_, _, cx| cx.open_url(&url))
                .into_any_element(),
            None => el.into_any_element(),
        })
    }

    // Who closed it and why, or that Mordin thinks it is done, or that it now leaves the task alone.
    fn verdict(&self, row: &Row, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let (c, now) = (Theme::of(cx).c, now_ms());
        let (tags, notes) = (text(row, "tags"), text(row, "text"));
        if closed(row) {
            let on = date(status_time(row), now);
            let proof = closed_on(tags, notes);
            let says = match (&proof, text(row, "status")) {
                (Some(_), _) => format!("Closed by Mordin on {on}"),
                (None, "done") => format!("Done on {on}"),
                _ => format!("Not taken on {on}"),
            };
            let line = muted(says, &c).into_any_element();
            let proof = proof.and_then(|p| Self::proof_el(p, &c));
            return std::iter::once(line).chain(proof).collect();
        }
        if let Some(proof) = maybe_done(tags, notes) {
            let not = kit::button("task-not-done", "Not done", &c)
                .on_click(cx.listener(|t, _, _, cx| t.act(actions::not_done, cx)));
            let line = div()
                .flex()
                .items_center()
                .gap(tokens::SPACE_12)
                .child(muted("This may be done already", &c).flex_1())
                .child(not);
            let proof = Self::proof_el(proof, &c);
            return std::iter::once(line.into_any_element()).chain(proof).collect();
        }
        let kept = kept_open(tags).then(|| muted("Mordin will not close it by itself again.", &c).into_any_element());
        kept.into_iter().collect()
    }

    // The note as it is read. A click on a link opens it, anywhere else the note is written.
    fn note_el(&self, row: &Row, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let line = self.notes.line(
            "task-notes-line",
            &note_of(text(row, "text")),
            &written(row, "text", now_ms()),
            cx.listener(|s, pick, window, cx| s.settle(true, *pick, window, cx)),
            &c,
            cx,
        );
        if self.notes_open || line.is_some() {
            let field = div().mx(-px(11.)).child(Textarea::new(&self.notes.input));
            return div().child(field).children(line);
        }
        let note = self.notes.text(cx);
        let note = note.trim();
        if closed(row) && note.is_empty() {
            return div();
        }
        let el = div().id("task-note").cursor_text();
        if note.is_empty() {
            let write = cx.listener(|t: &mut Self, _: &ClickEvent, window, cx| t.write_note(window, cx));
            return div().child(el.text_color(c.fg_muted).child("Add a note...").on_click(write));
        }
        let (shown, links) = read_note(note);
        let (ranges, urls): (Vec<_>, Vec<_>) = links.into_iter().unzip();
        let look = HighlightStyle {
            underline: Some(UnderlineStyle {
                thickness: px(1.),
                color: Some(c.fg_muted),
                wavy: false,
            }),
            ..Default::default()
        };
        let styled = StyledText::new(shown).with_highlights(ranges.iter().map(|r| (r.clone(), look)));
        let followed = Rc::new(Cell::new(false));
        let on_link = followed.clone();
        let read = InteractiveText::new("task-note-text", styled).on_click(ranges, move |i, _, cx| {
            on_link.set(true);
            cx.open_url(&urls[i]);
        });
        let write = cx.listener(move |t, _: &ClickEvent, window, cx| {
            if !followed.take() {
                t.write_note(window, cx);
            }
        });
        div().child(el.child(read).on_click(write))
    }

    fn step_el(i: usize, step: Check, c: &Colors, cx: &mut Context<Self>) -> AnyElement {
        let name = look::name(step.label, c);
        look::tall(("task-step", i), c)
            .cursor_pointer()
            .child(look::ring(step.done, c))
            .child(if step.done { name.text_color(c.fg_muted) } else { name })
            .on_click(cx.listener(move |t, _, window, cx| {
                t.edit_text(|text| toggle_check(text, i), window, cx);
            }))
            .into_any_element()
    }

    fn steps(&self, row: &Row, notes: &str, cx: &mut Context<Self>) -> Option<Div> {
        let c = Theme::of(cx).c;
        let steps = check_items(notes);
        let adding = self.check_open || !self.check.text(cx).trim().is_empty();
        if steps.is_empty() && !adding {
            return None;
        }
        let count = steps_of(row).unwrap_or_default();
        let rows: Vec<_> = steps
            .into_iter()
            .enumerate()
            .map(|(i, s)| Self::step_el(i, s, &c, cx))
            .collect();
        let new = adding.then(|| {
            let field = Input::new(&self.check.input).appearance(false).small();
            look::tall("task-step-new", &c)
                .child(look::ring(false, &c))
                // The field has 8 of the gap itself.
                .child(div().flex_1().min_w_0().ml(-tokens::SPACE_8).child(field))
        });
        let add = look::round("task-step-add", "add", "Add a step", cx, |t, window, cx| {
            t.start_step(window, cx)
        });
        let head = look::sect("Steps", count, &c).child(div().flex_1()).child(add);
        Some(div().flex().flex_col().child(head).children(rows).children(new))
    }

    // The message that asked for it, and the reply under it.
    fn said_el(&self, row: &Row, cx: &mut Context<Self>) -> Div {
        let (c, now) = (Theme::of(cx).c, now_ms());
        let place = text(row, "people").split_once(" · ").map_or("", |p| p.1).trim();
        let place = if place == "DM" { "Direct message" } else { place };
        let at = made(row).map(|at| stamp(at, now));
        let when = [place.to_owned(), at.unwrap_or_default()]
            .into_iter()
            .filter(|w| !w.is_empty());
        let when = when.collect::<Vec<_>>().join(", ");
        look::boxed(&c)
            .child(look::from(person(row), person(row).to_owned(), when, &c))
            .child(self.note_el(row, cx).text_size(tokens::TEXT_READING))
            .children(self.reply_el(row, cx))
    }

    // The reply, to change before it goes.
    fn reply_el(&self, row: &Row, cx: &mut Context<Self>) -> Option<Div> {
        let c = Theme::of(cx).c;
        let part = || div().flex().flex_col().gap(tokens::SPACE_8).mt(tokens::SPACE_12);
        if let Some(out) = self.answers.read(cx).of(&self.key) {
            let waits = !out.gone;
            let says = if waits {
                format!("goes out in {} seconds", UNDO.as_secs())
            } else {
                "sent now".to_owned()
            };
            let words = out.text.clone();
            let undo = waits.then(|| {
                press("task-undo", "Undo", pill, false, cx, |t, _, cx| {
                    let k = t.key.clone();
                    t.answers.update(cx, |a, cx| a.take_back(&k, cx));
                })
            });
            return Some(
                part()
                    .child(look::from("You", "You", says, &c))
                    .child(look::prose(words, &c))
                    .children(undo.map(|b| div().flex().justify_end().child(b))),
            );
        }
        if closed(row) || !self.answers_it(row) {
            return None;
        }
        let (who, by) = draft_of(row).map_or(("You", ""), |_| ("Mordin", "written by Mordin"));
        let empty = self.answer.text(cx).trim().is_empty();
        let field = Textarea::new(&self.answer.input)
            .appearance(false)
            .text_size(tokens::TEXT_READING)
            .line_height(tokens::LINE_READING);
        let send = press("task-send", "Send", filled, empty, cx, |t, _, cx| t.send(cx));
        Some(
            part()
                .child(look::from(who, "Reply", by, &c))
                .child(div().mx(FIELD_PAD).child(field))
                .child(div().flex().justify_end().child(send)),
        )
    }

    // Where it came from and what became of it.
    fn activity(&self, row: &Row, cx: &App) -> Option<Div> {
        let (c, now) = (Theme::of(cx).c, now_ms());
        let from = self
            .from_words(row, cx)
            .filter(|_| asked(row) || !text(row, "meeting_id").is_empty());
        let mut moments = Vec::new();
        if let Some(at) = made(row) {
            let (says, icon) = match from {
                Some(from) => {
                    let from = from
                        .replacen("Chat with", "your chat with", 1)
                        .replacen("Mail from", "a mail from", 1);
                    (format!("Mordin found it in {from}"), "comment")
                }
                None => ("You wrote it".to_owned(), "edit"),
            };
            moments.push(Moment::new(says).when(stamp(at, now)).icon(icon));
        }
        if closed(row) {
            let by_mordin = closed_on(text(row, "tags"), text(row, "text")).is_some();
            let says = match text(row, "status") {
                _ if by_mordin => "Mordin closed it",
                "done" => "You finished it",
                _ => "You did not take it",
            };
            moments.push(Moment::new(says).when(stamp(status_time(row), now)).icon("pass"));
        }
        (!moments.is_empty()).then(|| {
            let head = div()
                .pt(tokens::SPACE_32)
                .pb(tokens::SPACE_12)
                .text_size(tokens::TEXT_READING)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(c.fg_strong)
                .child("Activity");
            div().child(head).child(Timeline::new(moments))
        })
    }

    fn from_words(&self, row: &Row, cx: &App) -> Option<String> {
        let meeting = Some(text(row, "meeting_id")).filter(|m| !m.is_empty());
        let meeting = meeting.map(|m| format!("{}:{m}", text(row, "profile")));
        let title = meeting.and_then(|k| title_of(self.hub.read(cx).rows("meetings"), &k));
        from_label(row, title)
    }

    fn source_el(&self, row: &Row, cx: &mut Context<Self>) -> Option<AnyElement> {
        let c = Theme::of(cx).c;
        let meeting = Some(text(row, "meeting_id")).filter(|m| !m.is_empty());
        let label = self.from_words(row, cx)?;
        let icon = if meeting.is_some() { "calendar" } else { "comment" };
        let icon = kit::icon(icon, tokens::ICON, c.fg_muted);
        let label = if asked(row) && label.starts_with('#') {
            format!("{} in {label}", person(row))
        } else {
            label
        };
        let el = look::side_row("task-from", icon, label, true, &c);
        if let Some(m) = meeting {
            let k = format!("{}:{m}", text(row, "profile"));
            let open = cx.listener(move |_, _: &ClickEvent, _, cx| cx.emit(TaskEvent::Meeting(k.clone())));
            return Some(el.on_click(open).into_any_element());
        }
        if let Some(chat) = chat_of(row) {
            let open = cx.listener(move |_, _: &ClickEvent, _, cx| cx.emit(TaskEvent::Chat(chat.clone())));
            return Some(el.on_click(open).into_any_element());
        }
        let url = text(row, "source_url").to_owned();
        Some(if is_link(&url) {
            el.on_click(move |_, _, cx| cx.open_url(&url)).into_any_element()
        } else {
            el.into_any_element()
        })
    }

    fn who_el(&self, row: &Row, cx: &mut Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        let who = text(row, "assignee").trim().to_owned();
        let entry = |label: String, to: String, on: bool| {
            let me = cx.weak_entity();
            Entry::toggle(label, on, move |_, cx| {
                let _ = me.update(cx, |t, cx| t.give_to(&to, cx));
            })
        };
        let mut entries = vec![entry("You".into(), String::new(), who.is_empty())];
        let me = cx.weak_entity();
        let give = Entry::new("Mordin", "sparkle", move |_, cx| {
            let _ = me.update(cx, |t, cx| t.give(cx));
        });
        entries.push(give.about("Starts a session with this task"));
        let people = names(self.hub.read(cx)).into_iter();
        entries.extend(people.map(|name| entry(name.clone(), name.clone(), name == who)));
        let label = if who.is_empty() { "You".to_owned() } else { who };
        let icon = kit::icon("person", tokens::ICON, c.fg_muted);
        opens(
            look::side_row("task-who", icon, label, true, &c),
            "task-who-menu",
            entries,
        )
    }

    // The column beside the page.
    fn side_el(&self, row: &Row, notes: &str, narrow: bool, cx: &mut Context<Self>) -> Div {
        let (c, now) = (Theme::of(cx).c, now_ms());
        let icon = |name: &'static str| kit::icon(name, tokens::ICON, c.fg_muted);
        let done = closed(row);
        let status = look::side_row(
            "task-status",
            look::ring(done, &c),
            match text(row, "status") {
                "done" => "Done",
                "dismissed" => "Not taken",
                "suggested" | "unassigned" => "To confirm",
                "note" => "Note",
                _ => "To do",
            },
            true,
            &c,
        )
        .on_click(cx.listener(move |t, _, _, cx| {
            if done {
                t.act(actions::reopen, cx);
            } else {
                t.finish(|r, all| actions::done(r, all, now_ms()), cx);
            }
        }));
        let at = at_time(row.get("at"));
        let words = when_words(at, now);
        let when = look::side_row("task-when", icon("calendar"), words, at.is_some(), &c)
            .debug_selector(|| "fact-When".into())
            .when(late(row, now).is_some(), |d| d.text_color(c.err))
            .on_click(cx.listener(|_, _, _, cx| cx.emit(TaskEvent::Move)));
        let min = self.minutes(cx);
        let takes = min.map_or_else(
            || "How long it takes".to_owned(),
            |m| format!("Takes {}", length_words(m).to_lowercase()),
        );
        let takes = look::side_row("task-takes", icon("history"), takes, min.is_some(), &c);
        let takes = opens(takes, "task-takes-menu", Self::lengths(&cx.entity(), self.minutes(cx)));
        let repeats = is_repeat(notes);
        let label = if repeats { repeat_words(notes) } else { "Repeat".into() };
        let repeat = look::side_row("task-repeat", icon("sync"), label, repeats, &c);
        let repeat = opens(repeat, "task-repeat-menu", self.repeats(&cx.entity(), cx));
        let profile = text(row, "profile").to_owned();
        let sides = ["work", "personal"].map(|p| {
            let (me, on) = (cx.weak_entity(), profile == p);
            Entry::toggle(profile_label(p), on, move |_, cx| {
                if !on {
                    let _ = me.update(cx, |t, cx| t.become_other(cx));
                }
            })
        });
        let side = look::side_row("task-side", icon("folder"), profile_label(&profile), true, &c);
        let side = opens(side, "task-side-menu", sides.into());
        let who = self.who_el(row, cx);
        let all = [
            status.into_any_element(),
            when.into_any_element(),
            who,
            takes,
            repeat,
            side,
        ];
        let from = self.source_el(row, cx);
        let history = trail(row, now).zip(first_due(row)).map(|(trail, first)| {
            let n = trail.len().saturating_sub(1).max(1);
            let label = format!("First due {}", date(first, now));
            let moves = look::fact(crate::format::plural(n, "move"), c.fg_muted);
            let el = look::side_row("task-moves", icon("history"), label, true, &c).child(moves);
            let rows = trail.into_iter();
            opens(
                el,
                "task-moves-menu",
                rows.map(|(day, what)| Entry::new(what, "", |_, _| {}).note(day))
                    .collect(),
            )
        });
        look::side(narrow)
            .child(look::side_group("Properties", all, &c))
            .children(from.map(|el| look::side_group("From", [el], &c)))
            .children(history.map(|el| look::side_group("History", [el], &c)))
    }

    fn body_el(&self, row: &Row, notes: &str, cx: &mut Context<Self>) -> Div {
        let theirs = asked(row);
        let note = (!theirs).then(|| {
            self.note_el(row, cx)
                .pt(tokens::SPACE_8)
                .text_size(tokens::TEXT_READING)
        });
        div()
            .flex()
            .flex_col()
            .child(self.title_el(row, cx))
            .children(
                self.verdict(row, cx)
                    .into_iter()
                    .map(|el| div().pt(tokens::SPACE_12).child(el)),
            )
            .children(note)
            .children(self.steps(row, notes, cx))
            .children(theirs.then(|| self.said_el(row, cx)))
            .children(self.activity(row, cx))
    }
}

impl Render for TaskPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = Theme::of(cx).c;
        let narrow = self.room < look::NARROW;
        // A row that was just made is not in the copy yet.
        let (head, body) = match self.row(cx) {
            Some(row) => {
                let notes = self.texts.now(text(&row, "text"));
                let column = div()
                    .flex_1()
                    .min_w_0()
                    .max_w(look::TEXT_W)
                    .child(self.body_el(&row, &notes, cx));
                let side = self.side_el(&row, &notes, narrow, cx);
                let both = div()
                    .flex()
                    .when(narrow, |d| d.flex_col())
                    .gap(tokens::SPACE_48)
                    .max_w(look::TEXT_W + px(348.) + tokens::SPACE_48)
                    .mx_auto()
                    .px(tokens::SPACE_48)
                    .pt(tokens::SPACE_24)
                    .pb(tokens::SPACE_48)
                    .child(column)
                    .child(side);
                (self.head_el(&row, cx), both)
            }
            None => (page_head(&c), div()),
        };
        div()
            .id("task-page")
            .key_context(TASK)
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::leave_field))
            .on_action(cx.listener(Self::edit_title))
            // A text field would type the Tab.
            .capture_action(cx.listener(|s, _: &IndentInline, window, cx| s.next_field(true, window, cx)))
            .capture_action(cx.listener(|s, _: &OutdentInline, window, cx| s.next_field(false, window, cx)))
            .on_action(cx.listener(|s, _: &NextField, window, cx| s.next_field(true, window, cx)))
            .on_action(cx.listener(|s, _: &PrevField, window, cx| s.next_field(false, window, cx)))
            .flex()
            .flex_col()
            .size_full()
            .child(head)
            .child(
                div()
                    .id("task-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .restrict_scroll_to_axis()
                    .track_scroll(&self.scroll)
                    .child(body),
            )
    }
}
