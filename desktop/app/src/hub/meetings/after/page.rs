// The page of a meeting that is over: what came out of it with the tasks to approve, what was said, and your notes, each
// under its tab, with its facts in the column beside them.
use gpui_kit::prelude::*;
use gpui_kit::*;
use hubstore::sync::{Row, text};

use super::super::groups::calendar_url;
use super::super::notes_page::is_notes;
use super::super::page::length;
use super::super::rules::{actions_of, list_of, people_count, people_of, pins_of, series_of};
use super::super::side::when_line;
use super::super::text::{SUMMARY_TEMPLATES, template_for, to_markdown};
use super::super::{ACTIONS, AskMordin, Meetings, View};
use super::rules::{
    Part, Press, has_summary, is_untold, message, missing, remaking, room_left_open, told_patch, untold, untold_line,
};
use crate::hub::look;
use crate::hub::rows::{key, meeting_title};
use crate::hub::undo::Change;
use crate::theme::menu::{self, Entry};
use crate::theme::press::{found, on, pill, press};
use crate::theme::{Theme, kit, tokens};
use crate::time::now_ms;
use tilework_gpui::{Banner, Button, Choices, Tone};

// Their names in the menu are the ones of the meeting's own page.
const TABS: [(&str, Option<Part>); 3] = [
    ("Summary", None),
    ("What was said", Some(Part::Transcript)),
    ("My notes", Some(Part::Notes)),
];

impl Meetings {
    pub(in crate::hub::meetings) fn after_page(&mut self, m: Row, narrow: bool, cx: &mut Context<Self>) -> Div {
        let part = match &self.view {
            View::Part(_, part) => Some(*part),
            _ => None,
        };
        let all = actions_of(self.items(cx), &m);
        let write = has_summary(&m).then(|| {
            press("follow-up", "Write to everybody", pill, false, cx, |p, window, cx| {
                p.start_writing(window, cx);
            })
        });
        let entries = self.after_menu(&m, &all, cx);
        let head = self.meeting_head(meeting_title(&m), entries, write.into_iter().collect(), cx);
        let kept = self.kept_el(cx);
        let (me, k) = (cx.weak_entity(), key(&m));
        let at = TABS.iter().position(|t| t.1 == part);
        let tabs = Choices::pills("meeting-tabs", "Views", TABS.map(|t| t.0), at).on_pick(move |i, window, cx| {
            let view = match TABS[*i].1 {
                Some(part) => View::Part(k.clone(), part),
                None => View::Meeting(k.clone()),
            };
            let _ = me.update(cx, |p, cx| p.turn(view, window, cx));
        });
        let find = (part == Some(Part::Transcript)).then(|| {
            look::round("said-find", "search", "Search in what was said", cx, |p, window, cx| {
                p.find_in_said(window, cx);
            })
        });
        let bar = look::bar_row().child(tabs).child(div().flex_1()).children(find);
        let page = look::page().child(head).children(kept).child(bar);
        if part == Some(Part::Transcript) {
            return page
                .children(self.said_bar(&m, cx))
                .child(div().flex_1().min_h_0().child(self.transcript_page(&m, cx)));
        }
        let notes = self.notes.input.focus_handle(cx);
        let name = if part.is_some() { "after-notes" } else { "after" };
        self.page.set(vec![(name.into(), Some(notes))], None);
        let list = self.page.view(cx.processor(move |p: &mut Self, _: usize, window, cx| {
            if part.is_some() {
                return Self::columns(p.notes_el(&m, false, cx), None, narrow).into_any_element();
            }
            let main = p.after_el(&m, window, cx);
            let side = p.side_el(&m, None, narrow, cx);
            Self::columns(main, Some(side), narrow).into_any_element()
        }));
        page.child(div().flex_1().min_h_0().child(list))
    }

    fn after_el(&self, m: &Row, window: &Window, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let all = actions_of(self.items(cx), m);
        let summed = has_summary(m);
        let n = people_of(m).len();
        let people = (n > 0).then(|| people_count(n));
        let facts: Vec<String> = length(m).into_iter().chain(people).collect();
        let time = when_line(m, now_ms());
        let start = time.split(" to ").next().unwrap_or_default().to_string();
        let mut pins = Vec::new();
        for r in &pins_of(&all) {
            pins.push(self.pin_line(r, cx));
        }
        div()
            .debug_selector(|| "after-page".into())
            .flex()
            .flex_col()
            .child(look::title(meeting_title(m), &c))
            .child(Self::under_title(start, facts.join(", "), &c))
            .children(self.untold_el(m, &all, cx).map(|b| div().pt(tokens::SPACE_16).child(b)))
            .children(
                self.remaking_el(m, cx)
                    .filter(|_| summed)
                    .map(|b| div().pt(tokens::SPACE_16).child(b)),
            )
            .children((!pins.is_empty()).then(|| div().pt(tokens::SPACE_16).children(pins)))
            .when(summed, |d| {
                d.child(self.summary_text(m, window, cx).pt(tokens::SPACE_16))
            })
            .when(!summed && !is_notes(m), |d| {
                d.children(
                    self.missing_el(m, cx)
                        .into_iter()
                        .map(|el| div().pt(tokens::SPACE_16).child(el)),
                )
            })
            .children(self.approve_el(m, cx))
            .children(self.mine_el(m, false, cx))
            .children(self.decided_el(m, cx))
            .children(self.others_el(m, &all, cx))
            .children((!summed).then(|| self.notes_el(m, true, cx)))
    }

    fn after_menu(&self, m: &Row, all: &[Row], cx: &mut Context<Self>) -> Vec<Entry> {
        let now = now_ms();
        let mut out = Vec::new();
        let looks = self.after.looks(&key(m));
        if has_summary(m) {
            let (of, now_is) = (m.clone(), template_for(m, &series_of(self.meetings(cx), m)));
            let kinds = SUMMARY_TEMPLATES.iter().map(|(kind, label, _)| {
                let of = of.clone();
                self.entry(*label, "", move |p, _, cx| p.make_kind(&of, kind, cx), cx)
                    .on(*kind == now_is)
                    .disabled(looks)
            });
            out.push(Entry::within("Another kind of summary", kinds.collect()));
            let of = m.clone();
            let again = self.entry("Look again", "sync", move |p, _, cx| p.read_again(&of, cx), cx);
            out.push(again.disabled(looks));
        }
        let md = to_markdown(m, all);
        out.push(self.entry(
            "Copy as text",
            "copy",
            move |p, _, cx| p.copy(md.clone(), "Meeting", cx),
            cx,
        ));
        if let Some(url) = calendar_url(m) {
            let link = url.clone();
            out.push(self.entry(
                "Copy link",
                "link",
                move |p, _, cx| p.copy(link.clone(), "Link", cx),
                cx,
            ));
            out.push(self.entry("Open the calendar", "calendar", move |_, _, cx| cx.open_url(&url), cx));
        }
        let of = m.clone();
        out.push(self.entry(
            "Ask about this meeting",
            "sparkle",
            move |p, _, cx| {
                p.save_typed(cx);
                let words = format!(
                    "About the meeting \"{}\", {}: ",
                    meeting_title(&of),
                    when_line(&of, now_ms())
                );
                cx.emit(AskMordin { words, profile: None });
            },
            cx,
        ));
        out.push(self.entry(
            "Add a task",
            "add",
            |p, window, cx| p.open_part(ACTIONS, window, cx),
            cx,
        ));
        if self.is_series(m, cx) {
            let of = m.clone();
            let like = move |p: &mut Self, window: &mut Window, cx: &mut Context<Self>| p.open_series(&of, window, cx);
            out.push(self.entry("All meetings like this", "history", like, cx));
        }
        let gone: Vec<Entry> = all
            .iter()
            .filter(|r| text(r, "status") == "dismissed")
            .map(|r| {
                let row = r.clone();
                let back = move |p: &mut Self, _: &mut Window, cx: &mut Context<Self>| {
                    p.run(crate::hub::tasks::actions::restore(&row), cx);
                };
                self.entry(crate::hub::tasks::parts::task_title(r), "", back, cx)
            })
            .collect();
        if !gone.is_empty() {
            out.push(Entry::within("Bring back a task", gone));
        }
        if room_left_open(m, now) {
            for (label, me) in [
                ("I was in the meeting room", true),
                ("I was not in the meeting room", false),
            ] {
                let of = m.clone();
                let answer = self.entry(label, "mic", move |p, _, cx| p.answer_room(&of, me, cx), cx);
                out.push(answer.disabled(looks && me));
            }
        }
        out.extend(self.delete_notes_entry(cx));
        out
    }

    // The task you gave away last, until its message is copied.
    fn untold_el(&self, m: &Row, all: &[Row], cx: &mut Context<Self>) -> Option<Banner> {
        let row = untold(all)?.clone();
        let of = m.clone();
        let copy = Button::new("copy-message", "Copy a message").on_click({
            let act = on(cx, move |p: &mut Self, _: &mut Window, cx: &mut Context<Self>| {
                p.copy_message(&row, &of, cx);
            });
            move |_, window, cx| act(window, cx)
        });
        let line = untold_line(text(untold(all)?, "assignee"));
        Some(Banner::new("untold", Tone::Neutral, line).button(copy))
    }

    // The words that were copied stand in the line, so nothing is copied that you have not seen.
    pub(super) fn copy_message(&mut self, r: &Row, m: &Row, cx: &mut Context<Self>) {
        let words = message(r, m, now_ms());
        cx.write_to_clipboard(ClipboardItem::new_string(words.clone()));
        if is_untold(r) {
            let told = [Change::new("items", r, told_patch(r))];
            self.hub.update(cx, |h, cx| h.apply(&told, cx));
        }
        self.say(format!("Copied: {words}"), cx);
    }

    fn remaking_el(&self, m: &Row, cx: &mut Context<Self>) -> Option<Banner> {
        let (_, look) = self.after.looks.get(&key(m))?;
        let line = Banner::new("remaking", Tone::Neutral, remaking(look));
        Some(line.button(self.look_button(m, Press::Stop, false, cx)))
    }

    fn look_button(&self, m: &Row, act: Press, main: bool, cx: &Context<Self>) -> Button {
        let of = m.clone();
        let run = on(
            cx,
            move |p: &mut Self, _: &mut Window, cx: &mut Context<Self>| match act {
                Press::Again => p.read_again(&of, cx),
                Press::Stop => p.stop_look(&of, cx),
                Press::UseNotes => p.use_notes(&of, cx),
            },
        );
        let button = Button::new(act.label(), act.label()).on_click(move |_, window, cx| run(window, cx));
        if main { button.primary() } else { button }
    }

    // Why there is no summary, and what you can do.
    fn missing_el(&self, m: &Row, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let c = Theme::of(cx).c;
        let k = key(m);
        let look = self.after.looks.get(&k).map(|l| &l.1);
        let notes = !self.notes.text(cx).trim().is_empty();
        let says = missing(m, look, self.after.nothing.contains(&k), notes);
        let line = if says.failed {
            Banner::new("no-summary", Tone::Err, says.line).into_any_element()
        } else {
            div()
                .debug_selector(|| "no-summary".into())
                .text_color(c.fg_strong)
                .child(says.line)
                .into_any_element()
        };
        let buttons = says.presses.into_iter().enumerate().map(|(i, act)| {
            let button = self.look_button(m, act, says.led && i == 0, cx);
            found(act.label(), button)
        });
        let buttons = div().flex().gap(tokens::SPACE_8).children(buttons);
        vec![line, buttons.into_any_element()]
    }

    fn decided_el(&self, m: &Row, cx: &mut Context<Self>) -> Option<Div> {
        let c = Theme::of(cx).c;
        let said = list_of(text(m, "decisions"));
        let said = said.iter().map(|d| d.trim()).filter(|d| !d.is_empty());
        let raise_to = self.raise_to(m, None, cx);
        let mut rows = Vec::new();
        for (i, d) in said.enumerate() {
            let id = format!("decision-{i}");
            let here = self.marked.as_ref().is_some_and(|(said, _)| said == d);
            let row = look::tall(SharedString::from(id.clone()), &c)
                .child(kit::icon("check", tokens::ICON_ROW, c.fg))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(c.fg_strong)
                        .child(d.to_string()),
                );
            let row = if here {
                self.page.mark(row).bg(c.accent_soft)
            } else {
                row
            };
            let (words, of) = (d.to_string(), m.clone());
            let mut entries = vec![self.entry(
                "Put it in the Library",
                "book",
                move |p, _, cx| p.add_to_library(&words, &of, cx),
                cx,
            )];
            let k = key(m);
            entries.extend(self.said_menu(d, m, &raise_to, cx).iter().cloned());
            let hear = move |p: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                p.turn(View::Part(k.clone(), Part::Transcript), window, cx);
            };
            entries.insert(2, self.entry("Hear where it was said", "comment", hear, cx));
            rows.push(menu::on_right_click(&id, row, std::rc::Rc::new(entries)));
        }
        self.sect_el(DECIDED_KEY, rows, cx)
    }
}

pub(in crate::hub::meetings) const DECIDED_KEY: &str = "Decided";
