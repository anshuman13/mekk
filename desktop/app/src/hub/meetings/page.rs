// One meeting under its held title. Before it and while it runs come Prep and the notes, after it the summary, the
// decisions, the actions, the notes and the transcript. A part without content does not show; what can be added stands as
// a button at the end.
use std::rc::Rc;

use gpui_kit::component::input::Textarea;
use gpui_kit::component::text::TextView;
use gpui_kit::prelude::*;
use gpui_kit::*;
use hubstore::sync::{Row, text};

use super::acts::add_line;
use super::after::card;
use super::after::rules::Part as Behind;
use super::deeds::points_for;
use super::groups::{calendar_url, join_url};
use super::list::{Part, back_bar, group, header, titled, wrapped};
use super::rules::{
    Prior, Question, State, actions_of, display_name, first_name, host, is_call, is_solo, links_of, list_of,
    meeting_state, my_actions, open_questions, others_of, page_time, people_count, people_of, pins_of, prior_with,
    starts, to_review,
};
use super::text::{NOTES_TEMPLATES, agenda_markdown, notes_template_chips, to_markdown};
use super::{ACTIONS, Meetings, NOTES, View};
use crate::hub::long::in_column;
use crate::hub::rows::{key, meeting_title, written};
use crate::hub::tasks::parts::task_title;
use crate::theme::kit::Tip as _;
use crate::theme::menu::{self, Entry};
use crate::theme::{Theme, kit, tokens};
use crate::time::{now_ms, week_day};

// Between two parts of the page.
const GAP: Pixels = tokens::SPACE_24;
// The key of Prep among the groups that show all their rows.
const PREP: &str = "Prep";

// The last two meetings with the same people or title, and what is still open from them.
pub struct Prep {
    prior: Vec<Prior>,
    questions: Vec<Question>,
    // Points that wait for this meeting.
    points: Vec<Row>,
}

impl Meetings {
    // A row with something said in a meeting. It opens the meeting, at the line itself when that is a decision.
    pub(super) fn said_in(
        &self,
        id: &str,
        said: &str,
        under: String,
        m: &Row,
        decision: bool,
        cx: &mut Context<Self>,
    ) -> kit::Stop {
        let c = Theme::of(cx).c;
        let (to, line) = (m.clone(), decision.then(|| said.trim().to_string()));
        kit::stop(kit::row(SharedString::from(id.to_string()), &c), &c, cx)
            .child(wrapped(said.to_string(), Some(under), &c))
            .on_click(cx.listener(move |p, _, window, cx| match &line {
                Some(line) => p.open_decision(key(&to), line.clone(), window, cx),
                None => p.open_meeting(&to, window, cx),
            }))
    }

    fn prep_of(&self, m: &Row, cx: &App) -> Rc<Prep> {
        self.prep.get((self.hub.read(cx).stamp(), key(m)), || {
            let meetings = self.meetings(cx);
            let prior = prior_with(m, meetings, self.items(cx));
            let questions = open_questions(meetings, now_ms())
                .into_iter()
                .filter(|q| prior.iter().any(|p| key(&p.meeting) == key(&q.meeting)))
                .collect();
            Prep {
                points: points_for(m, self.items(cx), meetings),
                prior,
                questions,
            }
        })
    }

    pub(super) fn agenda_text(&self, m: &Row, cx: &App) -> String {
        let prep = self.prep_of(m, cx);
        let open = prep.prior.iter().flat_map(|p| p.open.iter().map(task_title));
        let asked: Vec<String> = prep.questions.iter().map(|q| q.text.clone()).collect();
        let raise = |r: &Row| {
            let who = first_name(&display_name(text(r, "people")));
            format!("{who}: {}", task_title(r))
        };
        let to_raise: Vec<String> = prep.points.iter().map(raise).collect();
        agenda_markdown(m, &to_raise, &open.collect::<Vec<_>>(), &asked)
    }

    // What to know before the meeting: points to raise, then the open actions, open questions and decisions of the last
    // two meetings with its people or title.
    fn prep_el(&self, m: &Row, cx: &mut Context<Self>) -> Option<Div> {
        let c = Theme::of(cx).c;
        let now = now_ms();
        let prep = self.prep_of(m, cx);
        let Prep {
            prior,
            questions,
            points,
        } = &*prep;
        let title = meeting_title(m);
        let from = |what: &str, of: &Row| {
            let day = starts(of).map(|s| week_day(s, now)).unwrap_or_default();
            let of = meeting_title(of);
            if of == title {
                format!("{what} {day}")
            } else {
                format!("{what} {day} in {of}")
            }
        };
        let raise_to = self.raise_to(m, None, cx);
        let mut rows = self.point_rows(points, false, cx);
        for (i, p) in prior.iter().enumerate() {
            for (j, r) in p.open.iter().enumerate() {
                let id = format!("prep-a{i}-{j}");
                let under = from("Open since", &p.meeting);
                let row = self.said_in(&id, &task_title(r), under, &p.meeting, false, cx);
                rows.push(Part::with_menu(&id, row, self.action_menu(r, &p.meeting, cx)));
            }
        }
        for (i, q) in questions.iter().enumerate() {
            let id = format!("prep-q{i}");
            let row = self.said_in(&id, &q.text, from("Asked", &q.meeting), &q.meeting, false, cx);
            rows.push(self.said_row(&id, row, &q.text, m, &raise_to, cx));
        }
        for (i, p) in prior.iter().enumerate() {
            for (j, d) in p.decisions.iter().enumerate() {
                let id = format!("prep-d{i}-{j}");
                let row = self.said_in(&id, d, from("Decided", &p.meeting), &p.meeting, true, cx);
                rows.push(self.said_row(&id, row, d, m, &raise_to, cx));
            }
        }
        if rows.is_empty() {
            return None;
        }
        let k = key(m);
        let copy = kit::action("copy-agenda", "Copy agenda", "copy", &c)
            .on_click(cx.listener(move |p, _, window, cx| p.go(View::Part(k.clone(), Behind::Agenda), window, cx)));
        let rows = self.folded(PREP, rows, cx);
        Some(group(header(PREP, &c).child(copy), rows, &c))
    }

    // Shows a part that is empty, with the focus in its field.
    pub(super) fn open_part(&mut self, part: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.opened.insert(part.to_string());
        let field = if part == NOTES {
            self.notes.input.focus_handle(cx)
        } else {
            self.action.input.focus_handle(cx)
        };
        field.focus(window, cx);
        cx.notify();
    }

    // The notes, which save by themselves. Empty ones show only before the meeting, or when asked for.
    fn notes_el(&self, m: &Row, ahead: bool, cx: &mut Context<Self>) -> Option<Div> {
        let c = Theme::of(cx).c;
        let empty = self.notes.text(cx).trim().is_empty();
        let clash = self.notes.line(
            "meeting-notes-line",
            text(m, "notes"),
            &written(m, "notes", now_ms()),
            cx.listener(|p, pick, window, cx| p.settle_notes(*pick, window, cx)),
            &c,
            cx,
        );
        if empty && !ahead && clash.is_none() && !self.opened.contains(NOTES) {
            return None;
        }
        let chips = empty.then(|| {
            let picks = Default::default();
            div()
                .flex()
                .gap(tokens::SPACE_6)
                .children(notes_template_chips(m, &picks).into_iter().map(|(k, _)| {
                    let label = NOTES_TEMPLATES.iter().find(|t| t.0 == k).map_or(k, |t| t.1);
                    kit::chip(SharedString::from(format!("template-{k}")), label, false, &c)
                        .on_click(cx.listener(move |p, _, window, cx| p.use_template(k, window, cx)))
                }))
        });
        let saved = self.saved.is_some().then(|| div().flex_none().child("Saved"));
        let head = header("Notes", &c).children(saved).children(self.unmade_el(m, cx));
        let field = kit::card(&c)
            .p(tokens::SPACE_4)
            .child(Textarea::new(&self.notes.input).appearance(false))
            .children(clash);
        Some(kit::group(head, field).children(chips))
    }

    // The meeting under its held title, before it is over.
    pub fn page_list(&mut self, m: Row, cx: &mut Context<Self>) -> Div {
        let notes = self.notes.input.focus_handle(cx);
        self.page.set(vec![("page".to_string(), Some(notes))], None);
        let head = self.head_el(&m, cx);
        let list = self.page.view(cx.processor(move |p: &mut Self, _: usize, _, cx| {
            in_column(p.page_el(&m, cx), tokens::SPACE_4)
                .pb(tokens::SPACE_48)
                .into_any_element()
        }));
        kit::held(head, list)
    }

    // Back, the title with Join, Copy and Calendar, and under it the time and who is in it.
    fn head_el(&self, m: &Row, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let now = now_ms();
        let join = join_url(m, now)
            .map(|url| kit::primary("meeting-join", "Join", "play", &c).on_click(move |_, _, cx| cx.open_url(&url)));
        let calendar = calendar_url(m).map(|url| {
            kit::icon_button("meeting-calendar", "Open in calendar", "calendar", &c)
                .tip("Open in calendar")
                .on_click(move |_, _, cx| cx.open_url(&url))
        });
        let md = to_markdown(m, &actions_of(self.items(cx), m));
        let copy = kit::icon_button("meeting-copy", "Copy as Markdown", "copy", &c)
            .tip("Copy as Markdown")
            .on_click(cx.listener(move |p, _, _, cx| p.copy(md.clone(), "Meeting", cx)));
        let series = self.is_series(m, cx).then(|| {
            let to = m.clone();
            kit::button("open-series", "The whole series", &c)
                .on_click(cx.listener(move |p, _, window, cx| p.open_series(&to, window, cx)))
        });
        let title = kit::title_bar(meeting_title(m), None, &c)
            .children(join)
            .children(series)
            .child(copy)
            .children(calendar);

        let people = people_of(m);
        let mut names: Vec<String> = Vec::new();
        let mut entries: Vec<Entry> = Vec::new();
        for p in &people {
            let name = display_name(p);
            let who = p.clone();
            let open = move |pg: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                pg.go(View::Person(who.clone()), window, cx);
            };
            entries.push(self.entry(name.clone(), "person", open, cx));
            names.push(name);
        }
        let mut at = page_time(m, now);
        let count = (!people.is_empty()).then(|| {
            let label = people_count(people.len());
            menu::count("meeting-people", label, names.join(", "), entries, c.fg_muted)
        });
        if count.is_some() && !at.is_empty() {
            at.push_str(" \u{b7}");
        }
        let under = div()
            .flex()
            .items_center()
            .text_color(c.fg_muted)
            .child(div().min_w_0().truncate().child(at))
            .children(count);
        let title = div().flex().flex_col().child(title).child(under);
        titled(back_bar(self.back_label(), cx), title)
    }

    fn summary_el(&self, m: &Row, cx: &App) -> Option<Div> {
        let c = Theme::of(cx).c;
        let summary = text(m, "summary").trim().to_string();
        if summary.is_empty() {
            return None;
        }
        let id = ElementId::Name(format!("summary-{}", key(m)).into());
        let body = kit::card(&c)
            .px(kit::ROW_PAD)
            .py(tokens::SPACE_12)
            .text_color(c.fg)
            .child(TextView::markdown(id, summary));
        Some(kit::group(header("Summary", &c), body))
    }

    fn decisions_el(&self, m: &Row, cx: &mut Context<Self>) -> Option<Div> {
        let c = Theme::of(cx).c;
        let decisions = list_of(text(m, "decisions"));
        let raise_to = self.raise_to(m, None, cx);
        let mut rows = Vec::new();
        for (i, d) in decisions.iter().enumerate().filter(|(_, d)| !d.trim().is_empty()) {
            let id = format!("decision-{i}");
            let mut row = kit::still_row(SharedString::from(id.clone())).child(wrapped(d.clone(), None, &c));
            if self.marked.as_ref().is_some_and(|(said, _)| said == d.trim()) {
                row = self.page.mark(row).bg(c.accent_soft);
            }
            rows.push(self.said_row(&id, row, d, m, &raise_to, cx));
        }
        (!rows.is_empty()).then(|| group(header("Decisions", &c), rows, &c))
    }

    // What the others in the meeting said they would do.
    pub(super) fn others_el(&self, m: &Row, cx: &mut Context<Self>) -> Option<Div> {
        let c = Theme::of(cx).c;
        let mut rows = Vec::new();
        for (i, (who, what)) in others_of(m).iter().enumerate() {
            let id = format!("other-{i}");
            let row = kit::still_row(SharedString::from(id.clone()))
                .child(wrapped(what.clone(), None, &c))
                .child(kit::meta(display_name(who), c.fg_muted));
            let to = self.raise_to(m, Some(who), cx);
            rows.push(self.said_row(&id, row, what, m, &to, cx));
        }
        (!rows.is_empty()).then(|| card("They said they would", None, rows, &c))
    }

    // The documents of the meeting. Its call is behind Join.
    pub(super) fn links_el(&self, m: &Row, cx: &App) -> Option<Div> {
        let c = Theme::of(cx).c;
        let mut rows = Vec::new();
        for (i, (title, url)) in links_of(m).into_iter().filter(|(_, url)| !is_call(url)).enumerate() {
            let row = kit::stop(kit::row(("link", i), &c), &c, cx)
                .child(kit::lines(title, None, &c))
                .child(kit::meta(host(&url).to_string(), c.fg_muted))
                .on_click(move |_, _, cx| cx.open_url(&url));
            rows.push(Part::plain(row));
        }
        (!rows.is_empty()).then(|| card("Links", None, rows, &c))
    }

    // Everything of the meeting but its title and transcript.
    fn page_el(&self, m: &Row, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let state = meeting_state(m, now_ms());
        let ahead = matches!(state, State::Upcoming | State::Live);
        let all = actions_of(self.items(cx), m);

        let mut pins = Vec::new();
        for r in &pins_of(&all) {
            pins.push(self.pin_row(r, &c, cx));
        }
        let mut mine = Vec::new();
        for r in &my_actions(&all) {
            mine.push(self.action_row(r, m, cx));
        }
        let adding = self.opened.contains(ACTIONS) || !self.action.text(cx).trim().is_empty();
        if adding {
            mine.push(Part::plain(add_line("action-field", "add", &self.action.input, &c)));
        }
        let mut review = Vec::new();
        for r in &to_review(&all) {
            review.push(self.review_row(r, m, cx));
        }
        let part = |label: &str, rows: Vec<Part>| (!rows.is_empty()).then(|| group(header(label, &c), rows, &c));

        let prep = if ahead && !is_solo(m) {
            self.prep_el(m, cx)
        } else {
            None
        };
        let notes = self.notes_el(m, ahead, cx);
        let mut adds = Vec::new();
        if !adding {
            let add = kit::action("add-action", "Add an action", "add", &c);
            adds.push(add.on_click(cx.listener(|p, _, window, cx| p.open_part(ACTIONS, window, cx))));
        }
        if notes.is_none() {
            let add = kit::action("add-notes", "Write notes", "add", &c);
            adds.push(add.on_click(cx.listener(|p, _, window, cx| p.open_part(NOTES, window, cx))));
        }
        let (first, last) = if ahead { (notes, None) } else { (None, notes) };
        div()
            .flex()
            .flex_col()
            .gap(GAP)
            .children(prep)
            .children(first)
            .children(self.summary_el(m, cx))
            .children(part("Pinned", pins))
            .children(self.decisions_el(m, cx))
            .children(part("My actions", mine))
            .children(part("To review", review))
            .children(self.others_el(m, cx))
            .children(last)
            .children(self.links_el(m, cx))
            .when(!adds.is_empty(), |d| {
                d.child(div().flex().ml(-tokens::SPACE_4).gap(tokens::SPACE_4).children(adds))
            })
    }
}
