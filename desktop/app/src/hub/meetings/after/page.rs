// The meeting's own page once it is over: the summary, what was decided, the tasks to approve and the words that lead to
// the rest. Without a summary it says why, over your notes.
use gpui_kit::component::input::Textarea;
use gpui_kit::prelude::*;
use gpui_kit::*;
use hubstore::sync::{Row, text};
use tilework_gpui::{Banner, Button, Tone};

use super::super::frame::section;
use super::super::groups::{calendar_url, join_url};
use super::super::list::{Part as RowPart, wrapped};
use super::super::rules::{
    actions_of, display_name, ends, first_name, is_call, links_of, list_of, people_of, series_of, starts,
};
use super::super::text::{NOTES_TEMPLATES, SUMMARY_TEMPLATES, notes_template_chips, template_for, to_markdown};
use super::super::{ACTIONS, Meetings, View};
use super::rules::{
    DECIDED, Kind, Part, Press, asks_room, blocks, fold_at, has_summary, is_untold, message, missing, remaking,
    room_left_open, told_patch, untold, untold_line, words,
};
use crate::hub::long::in_text;
use crate::hub::rows::{key, meeting_title, written};
use crate::hub::undo::Change;
use crate::theme::menu::{self, Entry};
use crate::theme::press::{edged, found, on, press};
use crate::theme::{Theme, kit, tokens};
use crate::time::{clock, day_start, now_ms, week_day};

const GAP: Pixels = tokens::SPACE_24;
// More names than this end in how many there are.
const NAMES: usize = 3;
const SUMMARY: &str = "Summary";
pub(in crate::hub::meetings) const DECIDED_KEY: &str = "Decided";

// "Today 10:30 to 11:00", or "Ended at 11:00" while there is no summary.
fn when_line(m: &Row, now: i64) -> String {
    let (Some(from), to) = (starts(m), ends(m)) else {
        return String::new();
    };
    let today = day_start(from) == day_start(now);
    let day = if today { "Today".into() } else { week_day(from, now) };
    if !has_summary(m) && today {
        return format!("Ended at {}", clock(to.unwrap_or(from)));
    }
    match to.filter(|t| *t > from) {
        Some(to) => format!("{day} {} to {}", clock(from), clock(to)),
        None => format!("{day} {}", clock(from)),
    }
}

impl Meetings {
    pub(in crate::hub::meetings) fn after_page(&mut self, m: Row, cx: &mut Context<Self>) -> Div {
        let notes = self.notes.input.focus_handle(cx);
        self.page.set(vec![("after".into(), Some(notes))], None);
        let list = self.page.view(cx.processor(move |p: &mut Self, _: usize, _, cx| {
            in_text(p.after_el(&m, cx), tokens::SPACE_24)
                .pb(tokens::SPACE_48)
                .into_any_element()
        }));
        self.framed(None, list, cx)
    }

    fn after_el(&self, m: &Row, cx: &mut Context<Self>) -> Div {
        let all = actions_of(self.items(cx), m);
        let summed = has_summary(m);
        div()
            .debug_selector(|| "after-page".into())
            .flex()
            .flex_col()
            .gap(GAP)
            .child(self.after_head(m, &all, cx))
            .children(self.untold_el(m, &all, cx))
            .when(summed, |d| {
                d.children(self.remaking_el(m, cx))
                    .child(self.summary_text(m, cx))
                    .children(self.decided_el(m, cx))
            })
            .when(!summed, |d| d.children(self.missing_el(m, cx)))
            .children(self.room_el(m, cx))
            .children(self.approve_el(m, false, cx))
            .children((!summed).then(|| self.after_notes(m, true, cx)))
            .children(self.words_el(m, &all, cx))
    }

    fn after_head(&self, m: &Row, all: &[Row], cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let k = key(m);
        let follow = has_summary(m).then(|| {
            press("follow-up", Part::FollowUp.label(), edged, false, cx, {
                let k = k.clone();
                move |p, window, cx| p.open_part_of(&k, Part::FollowUp, window, cx)
            })
        });
        let more = menu::more("after-more", self.after_menu(m, all, cx));
        let title = kit::title_bar(meeting_title(m), None, &c).children(follow).child(more);
        div().flex().flex_col().child(title).child(self.after_line(m, cx))
    }

    // When it was and with whom. A name opens the person.
    fn after_line(&self, m: &Row, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let people = people_of(m);
        let shown = if people.len() > NAMES { NAMES - 1 } else { people.len() };
        let mut line = when_line(m, now_ms());
        if !people.is_empty() {
            line.push_str(if line.is_empty() { "With " } else { ", with " });
        }
        let name = |i: usize, p: &String| {
            let to = p.clone();
            let last = i + 1 == people.len();
            let sep = match (last, i + 2 == people.len()) {
                (true, _) => "",
                (_, true) => " and ",
                _ => ", ",
            };
            let id = SharedString::from(format!("after-person-{i}"));
            let link = div()
                .id(id.clone())
                .debug_selector(|| id.to_string())
                .cursor_pointer()
                .hover(|d| d.text_color(c.fg_strong).underline())
                .child(first_name(&display_name(p)))
                .on_click(cx.listener(move |p, _, window, cx| p.go(View::Person(to.clone()), window, cx)));
            div().flex().flex_none().child(link).child(div().child(sep.to_string()))
        };
        let names: Vec<Div> = people.iter().take(shown).enumerate().map(|(i, p)| name(i, p)).collect();
        let rest = &people[shown..];
        let more = (!rest.is_empty()).then(|| {
            let entry = |p: &String| {
                let to = p.clone();
                self.entry(
                    display_name(p),
                    "person",
                    move |pg: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                        pg.go(View::Person(to.clone()), window, cx);
                    },
                    cx,
                )
            };
            let entries: Vec<Entry> = rest.iter().map(entry).collect();
            let tip: Vec<String> = rest.iter().map(|p| display_name(p)).collect();
            menu::count(
                "after-people",
                format!("{} more", rest.len()),
                tip.join(", "),
                entries,
                c.fg_muted,
            )
        });
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .text_color(c.fg_muted)
            // A flex row drops the space at the end of its parts.
            .child(div().whitespace_nowrap().child(line.replace(' ', "\u{a0}")))
            .children(names)
            .children(more)
    }

    fn after_menu(&self, m: &Row, all: &[Row], cx: &mut Context<Self>) -> Vec<Entry> {
        let now = now_ms();
        let mut out = Vec::new();
        if let Some(url) = join_url(m, now) {
            out.push(Entry::new("Join", "play", move |_, cx| cx.open_url(&url)));
        }
        let of = m.clone();
        out.push(self.entry(
            "Add a task",
            "add",
            move |p, window, cx| {
                p.open_part_of(&key(&of), Part::Mine, window, cx);
                p.open_part(ACTIONS, window, cx);
            },
            cx,
        ));
        if self.is_series(m, cx) {
            let of = m.clone();
            out.push(self.entry(
                "The whole series",
                "history",
                move |p, window, cx| p.open_series(&of, window, cx),
                cx,
            ));
        }
        if let Some(url) = calendar_url(m) {
            out.push(Entry::new("Open in calendar", "calendar", move |_, cx| {
                cx.open_url(&url)
            }));
        }
        let md = to_markdown(m, all);
        out.push(self.entry(
            "Copy as Markdown",
            "copy",
            move |p, _, cx| p.copy(md.clone(), "Meeting", cx),
            cx,
        ));
        let looks = self.after.looks(&key(m));
        if has_summary(m) {
            let (of, now_is) = (m.clone(), template_for(m, &series_of(self.meetings(cx), m)));
            let kinds = SUMMARY_TEMPLATES.iter().map(|(kind, label, _)| {
                let of = of.clone();
                self.entry(*label, "", move |p, _, cx| p.make_kind(&of, kind, cx), cx)
                    .on(*kind == now_is)
                    .disabled(looks)
            });
            out.push(Entry::within("Kind of summary", kinds.collect()));
            let of = m.clone();
            let again = self.entry("Look again", "sync", move |p, _, cx| p.read_again(&of, cx), cx);
            out.push(again.disabled(looks));
        }
        // For a week the page asks it.
        if room_left_open(m, now) && !asks_room(m, now) {
            for (label, me) in [("I was on the room's microphone", true), ("I was not on it", false)] {
                let of = m.clone();
                let answer = self.entry(label, "mic", move |p, _, cx| p.answer_room(&of, me, cx), cx);
                out.push(answer.disabled(looks && me));
            }
        }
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

    fn summary_text(&self, m: &Row, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let all = blocks(text(m, "summary"));
        let fold = fold_at(&all).filter(|_| !self.opened.contains(SUMMARY));
        let shown = fold.unwrap_or(all.len());
        let lines = all.into_iter().take(shown).map(|b| {
            let strong = HighlightStyle {
                font_weight: Some(FontWeight::SEMIBOLD),
                ..Default::default()
            };
            let words = StyledText::new(b.text).with_highlights(b.bold.into_iter().map(|r| (r, strong)));
            match b.kind {
                Kind::Heading => div()
                    .pt(tokens::SPACE_4)
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(c.fg_strong)
                    .child(words),
                Kind::Text => div().child(words),
                Kind::Bullet => div()
                    .flex()
                    .gap(tokens::SPACE_8)
                    .child(div().flex_none().text_color(c.fg_muted).child("\u{2022}"))
                    .child(div().flex_1().min_w_0().child(words)),
            }
        });
        let more = fold.map(|_| {
            self.fold_line(
                "summary-all",
                "Show all",
                |p, _, cx| {
                    p.opened.insert(SUMMARY.into());
                    cx.notify();
                },
                cx,
            )
        });
        div()
            .debug_selector(|| "after-summary".into())
            .flex()
            .flex_col()
            .gap(tokens::SPACE_6)
            .text_color(c.fg)
            .children(lines)
            .children(more)
    }

    fn decided_el(&self, m: &Row, cx: &mut Context<Self>) -> Option<Div> {
        let c = Theme::of(cx).c;
        let said: Vec<String> = list_of(text(m, "decisions"))
            .into_iter()
            .filter(|d| !d.trim().is_empty())
            .collect();
        let n = said.len();
        let raise_to = self.raise_to(m, None, cx);
        let mut rows = Vec::new();
        for (i, d) in said.iter().enumerate() {
            let id = format!("decision-{i}");
            let mut row = kit::still_row(SharedString::from(id.clone())).child(wrapped(d.clone(), None, &c));
            if self.marked.as_ref().is_some_and(|(said, _)| said == d.trim()) {
                row = self.page.mark(row).bg(c.accent_soft);
            }
            rows.push(self.said_row(&id, row, d, m, &raise_to, cx));
        }
        if n > DECIDED && !self.opened.contains(DECIDED_KEY) {
            rows.truncate(DECIDED);
            rows.push(RowPart::plain(self.all_row(DECIDED_KEY, n, cx)));
        }
        (n > 0).then(|| card("Decided", None, rows, &c))
    }

    fn room_el(&self, m: &Row, cx: &mut Context<Self>) -> Option<Div> {
        if !asks_room(m, now_ms()) || self.after.looks(&key(m)) {
            return None;
        }
        let c = Theme::of(cx).c;
        let answer = |id: &'static str, label: &'static str, me: bool| {
            let of = m.clone();
            press(id, label, edged, false, cx, move |p: &mut Self, _, cx| {
                p.answer_room(&of, me, cx);
            })
        };
        let ask = format!("Were you on the microphone in {}?", text(m, "room").trim());
        Some(
            div().child(section(ask, &c)).child(
                div()
                    .flex()
                    .gap(tokens::SPACE_8)
                    .child(answer("room-no", "No", false))
                    .child(answer("room-yes", "Yes", true)),
            ),
        )
    }

    // Your notes, which save by themselves. On the meeting's page they have a heading.
    pub(super) fn after_notes(&self, m: &Row, headed: bool, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let clash = self.notes.line(
            "after-notes-line",
            text(m, "notes"),
            &written(m, "notes", now_ms()),
            cx.listener(|p, pick, window, cx| p.settle_notes(*pick, window, cx)),
            &c,
            cx,
        );
        let chips = self.notes.text(cx).trim().is_empty().then(|| {
            let picks = Default::default();
            let chip = |k: &'static str| {
                let label = NOTES_TEMPLATES.iter().find(|t| t.0 == k).map_or(k, |t| t.1);
                kit::chip(SharedString::from(format!("template-{k}")), label, false, &c)
                    .on_click(cx.listener(move |p, _, window, cx| p.use_template(k, window, cx)))
            };
            let chips = notes_template_chips(m, &picks).into_iter().map(|(k, _)| chip(k));
            div().flex().pt(tokens::SPACE_8).gap(tokens::SPACE_6).children(chips)
        });
        let saved = self.saved.is_some().then(|| {
            let said = div().text_size(tokens::TEXT_SMALL).text_color(c.fg_muted);
            said.child("Saved")
        });
        let field = kit::card(&c)
            .p(tokens::SPACE_4)
            .child(Textarea::new(&self.notes.input).appearance(false))
            .children(clash);
        let end = div()
            .flex()
            .items_center()
            .gap(tokens::SPACE_8)
            .children(saved)
            .children(self.unmade_el(m, cx));
        let head = if headed {
            section(Part::Notes.label(), &c).justify_between().child(end)
        } else {
            div().flex().justify_end().child(end)
        };
        div().child(head).child(field).children(chips)
    }

    // What is behind the page, one word each. Follow-up is a button at the title.
    fn words_el(&self, m: &Row, all: &[Row], cx: &mut Context<Self>) -> Option<Div> {
        let links = links_of(m).iter().filter(|(_, url)| !is_call(url)).count();
        let shown = words(m, all, links).into_iter().filter(|w| *w != Part::FollowUp);
        let k = key(m);
        let quiet: Vec<AnyElement> = shown
            .map(|part| {
                let k = k.clone();
                press(
                    format!("word-{}", part.code()),
                    part.label(),
                    Button::quiet,
                    false,
                    cx,
                    move |p: &mut Self, window, cx| p.open_part_of(&k, part, window, cx),
                )
            })
            .collect();
        (!quiet.is_empty()).then(|| {
            div()
                .debug_selector(|| "after-words".into())
                .flex()
                .flex_wrap()
                .ml(-tokens::SPACE_12)
                .gap(tokens::SPACE_4)
                .children(quiet)
        })
    }
}

// A heading with its button over a card of rows.
pub(in crate::hub::meetings) fn card(
    head: &str,
    end: Option<AnyElement>,
    rows: Vec<RowPart>,
    c: &crate::theme::Colors,
) -> Div {
    let n = rows.len();
    let rows = rows.into_iter().enumerate().map(|(i, r)| r.draw(i, n, c));
    div()
        .child(section(head.to_string(), c).justify_between().children(end))
        .child(div().children(rows))
}
