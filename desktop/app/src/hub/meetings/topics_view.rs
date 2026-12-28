// The Topics tab: what you follow and the meetings that repeat at the left, and the chosen one at the right with its open
// questions, what was decided and its meetings.
use std::collections::HashMap;
use std::rc::Rc;

use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::*;
use hubstore::sync::{Row, text};
use tilework_gpui::{Button, Modal};

use super::decisions::decided_in;
use super::find::{Todo, held, rhythm, todos};
use super::rules::{
    Question, in_series, next_in_series, open_questions, question_key, series_meetings, series_title, starts,
};
use super::tabs::{Mode, held_at, said_on};
use super::topics::{self, Kind, Topic};
use super::{Meetings, View};
use crate::format::plural;
use crate::hub::home::OpenTask;
use crate::hub::look;
use crate::hub::memo::Memo;
use crate::hub::rows::{key, live, meeting_title};
use crate::hub::tasks::actions::Deed;
use crate::hub::undo::Change;
use crate::theme::menu::{self, Entry};
use crate::theme::press::{filled, press};
use crate::theme::{Theme, group_line, kit, tokens};
use crate::time::{local, now_ms};

const LIST_W: Pixels = px(481.);
const ROW: Pixels = px(36.);
const DIALOG_W: Pixels = px(480.);
// Rows of a part until Show all.
const SHOWN: usize = 10;

#[derive(Clone, PartialEq, Debug)]
pub enum Pick {
    // The id of its row.
    Topic(String),
    Series(String, String),
}

// One meeting that repeats.
pub struct Repeat {
    pub profile: String,
    pub series: String,
    pub title: String,
    pub often: String,
}

pub struct Both {
    pub topics: Vec<(Topic, usize)>,
    pub repeats: Vec<Repeat>,
}

// What the right side shows.
pub struct Detail {
    title: String,
    under: String,
    questions: Vec<Question>,
    todos: Vec<Todo>,
    // By their place in the log.
    decided: Vec<(usize, usize)>,
    next: Option<Row>,
    meetings: Vec<Row>,
    // What the Library knows about it.
    claims: Vec<Row>,
}

#[derive(Default)]
pub struct TopicsView {
    pub picked: Option<Pick>,
    both: Memo<(u64, i64), Both>,
    detail: Memo<((u64, i64), Pick, usize, usize), Detail>,
    // How much was new when it was opened, so that the row still says it.
    was_new: HashMap<String, usize>,
    // The questions that are answered, as the server keeps them for all devices.
    answered: Option<Rc<Vec<String>>>,
    // The dialog with the field, for a new topic or the row to rename.
    naming: Option<(Option<Row>, Entity<InputState>, Subscription)>,
}

// The meetings that come back, the one met last first.
fn repeats(meetings: &[Row], now: i64) -> Vec<Repeat> {
    let inside = in_series(meetings);
    let mut by: HashMap<(String, String), Vec<Row>> = HashMap::new();
    for m in live(meetings).filter(|m| inside.contains(&key(m))) {
        let of = (text(m, "profile").to_string(), series_title(text(m, "title")));
        by.entry(of).or_default().push(m.clone());
    }
    let mut out: Vec<(i64, Repeat)> = by
        .into_iter()
        .filter_map(|((profile, series), mut rows)| {
            rows.sort_by_key(|m| std::cmp::Reverse(starts(m)));
            let next = rows.iter().rev().find(|m| starts(m) > Some(now));
            let last = rows.iter().find(|m| starts(m) <= Some(now));
            let line = rhythm(&rows, next);
            let often = line
                .split(" at ")
                .next()
                .filter(|_| line.starts_with("Every"))
                .unwrap_or("");
            let title = meeting_title(last.or(next)?);
            let at = last.and_then(starts).unwrap_or(0);
            let often = often.to_string();
            Some((
                at,
                Repeat {
                    profile,
                    series,
                    title,
                    often,
                },
            ))
        })
        .collect();
    out.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.title.cmp(&b.1.title)));
    out.into_iter().map(|r| r.1).collect()
}

fn since(meetings: &[Row]) -> String {
    let first = meetings.iter().filter_map(starts).min();
    let first = first.map(|at| format!(" since {}", super::find::month_name(at, now_ms())));
    format!("In {}{}", plural(meetings.len(), "meeting"), first.unwrap_or_default())
}

impl Meetings {
    fn both(&self, cx: &App) -> Rc<Both> {
        let hub = self.hub.read(cx);
        self.topics.both.get(hub.stamp(), || {
            let (now, meetings) = (now_ms(), hub.rows("meetings"));
            let list = topics::followed(hub.rows("briefs"));
            let fresh = topics::fresh(&list, meetings, hub.rows("facts"), now);
            Both {
                topics: list.into_iter().zip(fresh).collect(),
                repeats: repeats(meetings, now),
            }
        })
    }

    // What is chosen, else the first there is.
    fn picked_topic(&self, cx: &App) -> Option<Pick> {
        let both = self.both(cx);
        let there = |p: &Pick| match p {
            Pick::Topic(id) => both.topics.iter().any(|(t, _)| text(&t.row, "id") == id),
            Pick::Series(..) => true,
        };
        let first = both.topics.first().map(|(t, _)| Pick::Topic(text(&t.row, "id").into()));
        let repeat = both.repeats.first();
        let repeat = repeat.map(|r| Pick::Series(r.profile.clone(), r.series.clone()));
        self.topics.picked.clone().filter(there).or(first).or(repeat)
    }

    pub(super) fn topic_keys(&self, cx: &App) -> Vec<String> {
        let both = self.both(cx);
        let topics = both.topics.iter().map(|(t, _)| text(&t.row, "id").to_string());
        let repeats = both
            .repeats
            .iter()
            .map(|r| format!("repeat:{}:{}", r.profile, r.series));
        topics.chain(repeats).collect()
    }

    pub(super) fn pick_topic_key(&mut self, k: &str, _: &mut Window, cx: &mut Context<Self>) {
        let both = self.both(cx);
        if let Some((t, new)) = both.topics.iter().find(|(t, _)| text(&t.row, "id") == k) {
            self.topics.picked = Some(Pick::Topic(k.to_string()));
            self.topics.was_new.insert(k.to_string(), *new);
            if *new > 0 {
                let seen = Change::new("briefs", &t.row, serde_json::json!({ "to_at": now_ms() }));
                self.hub.update(cx, |h, cx| h.apply(&[seen], cx));
            }
            let words = t.name.clone();
            self.topic_heard.update(cx, |h, cx| h.ask(words, None, cx));
        } else if let Some(r) = both
            .repeats
            .iter()
            .find(|r| format!("repeat:{}:{}", r.profile, r.series) == k)
        {
            self.topics.picked = Some(Pick::Series(r.profile.clone(), r.series.clone()));
        }
        self.cursor = Some(k.to_string());
        self.opened.clear();
        self.page.top();
        self.load_answered(cx);
        cx.notify();
    }

    pub fn open_series(&mut self, m: &Row, window: &mut Window, cx: &mut Context<Self>) {
        self.set_mode(Mode::Topics, cx);
        self.topics.picked = Some(Pick::Series(text(m, "profile").into(), series_title(text(m, "title"))));
        self.load_answered(cx);
        self.go(View::List, window, cx);
    }

    // Topics that an older version kept on this Mac move to Mordin once its rows are read.
    pub(super) fn move_topics(&mut self, cx: &mut Context<Self>) {
        let hub = self.hub.read(cx);
        if hub.reading() || !hub.tables.contains_key("briefs") {
            return;
        }
        let Some(path) = self.old_topics.take() else { return };
        let moved = topics::move_old(&path, hub.rows("briefs"), now_ms());
        if !moved.is_empty() {
            self.hub.update(cx, |h, cx| h.apply(&moved, cx));
        }
        let _ = std::fs::rename(&path, path.with_extension("json.moved"));
    }

    fn load_answered(&mut self, cx: &mut Context<Self>) {
        if self.topics.answered.is_some() {
            return;
        }
        let api = self.hub.read(cx).api();
        cx.spawn(async move |this, cx| {
            let got = cx.background_spawn(async move { api.answered_questions() }).await;
            let _ = this.update(cx, |p, cx| {
                if let Ok(keys) = got {
                    p.topics.answered = Some(Rc::new(keys));
                    cx.notify();
                }
            });
        })
        .detach();
    }

    // Whether you said that a question is answered, on any device.
    pub(super) fn is_answered(&self, q: &Question) -> bool {
        let k = question_key(q);
        self.topics.answered.as_ref().is_some_and(|all| all.contains(&k))
    }

    pub(super) fn answer_question(&mut self, k: String, cx: &mut Context<Self>) {
        let api = self.hub.read(cx).api();
        let asked = k.clone();
        cx.spawn(async move |this, cx| {
            let sent = cx.background_spawn(async move { api.answer_question(&asked) }).await;
            let _ = this.update(cx, |p, cx| match sent {
                Ok(()) => {
                    let mut all = p.topics.answered.as_deref().cloned().unwrap_or_default();
                    all.push(k);
                    p.topics.answered = Some(Rc::new(all));
                    p.say("Marked as answered", cx);
                }
                Err(e) => p.say(format!("Could not save it: {e}"), cx),
            });
        })
        .detach();
    }

    fn detail(&self, pick: &Pick, cx: &App) -> Rc<Detail> {
        let hub = self.hub.read(cx);
        let both = self.both(cx);
        let topic = both.topics.iter().find_map(|(t, _)| match pick {
            Pick::Topic(id) if text(&t.row, "id") == id => Some(t.clone()),
            _ => None,
        });
        let heard: Vec<String> = topic.as_ref().map_or_else(Vec::new, |t| {
            let hits = self.topic_heard.read(cx).hits(&t.name);
            hits.iter().map(|h| h.meeting.clone()).collect()
        });
        let answered = self.topics.answered.as_ref().map_or(0, |a| a.len());
        let k = (hub.stamp(), pick.clone(), heard.len(), answered);
        self.topics.detail.get(k, || {
            let (now, meetings) = (now_ms(), hub.rows("meetings"));
            let open = |mut questions: Vec<Question>| {
                questions.retain(|q| !self.is_answered(q));
                questions
            };
            match pick {
                Pick::Topic(_) => {
                    let name = topic.map(|t| t.name).unwrap_or_default();
                    let events = topics::timeline(&name, meetings, hub.rows("facts"), i64::MAX);
                    let of = |kind: Kind| events.iter().filter(move |e| e.kind == kind).map(|e| e.row.clone());
                    let mut rows: Vec<Row> = of(Kind::Meeting).collect();
                    let have: Vec<String> = rows.iter().map(key).collect();
                    let said = live(meetings).filter(|m| heard.contains(&key(m)) && !have.contains(&key(m)));
                    rows.extend(said.cloned());
                    rows.sort_by_key(|m| std::cmp::Reverse(starts(m)));
                    let log = self.log(cx);
                    let words = crate::hub::wiki::rules::query_words(&name);
                    Detail {
                        under: since(&rows),
                        questions: open(topics::questions(&name, meetings, now)),
                        todos: Vec::new(),
                        decided: super::decisions::with_words(&log.groups, &words, &[]),
                        next: None,
                        meetings: rows,
                        claims: of(Kind::Claim).collect(),
                        title: name,
                    }
                }
                Pick::Series(profile, series) => {
                    let mut members = series_meetings(&held(meetings, now), profile, series, now);
                    if members.is_empty() {
                        members = series_meetings(meetings, profile, series, now);
                    }
                    let next = next_in_series(meetings, profile, series, now);
                    let mut all = members.clone();
                    all.extend(next.clone());
                    Detail {
                        title: members.first().or(next.as_ref()).map(meeting_title).unwrap_or_default(),
                        under: rhythm(&all, next.as_ref()),
                        questions: open(open_questions(&members, now)),
                        todos: todos(&members, hub.rows("items")),
                        decided: decided_in(&self.log(cx).groups, &members),
                        next,
                        meetings: members,
                        claims: Vec::new(),
                    }
                }
            }
        })
    }

    pub(super) fn start_following(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.name_topic(None, window, cx);
    }

    fn name_topic(&mut self, row: Option<Row>, window: &mut Window, cx: &mut Context<Self>) {
        let field = cx.new(|cx| InputState::new(window, cx).placeholder("A word or two"));
        if let Some(row) = &row {
            field.update(cx, |i, cx| i.set_value(text(row, "text").to_string(), window, cx));
        }
        field.update(cx, |i, cx| i.focus(window, cx));
        let sub = cx.subscribe_in(&field, window, |p, _, ev: &InputEvent, window, cx| match ev {
            InputEvent::PressEnter { .. } => p.save_topic(window, cx),
            InputEvent::Change => cx.notify(),
            _ => {}
        });
        self.topics.naming = Some((row, field, sub));
        cx.notify();
    }

    fn save_topic(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((row, field, _)) = &self.topics.naming else {
            return;
        };
        let typed = field.read(cx).value().trim().to_string();
        if typed.is_empty() {
            return;
        }
        let (row, now) = (row.clone(), now_ms());
        self.topics.naming = None;
        if let Some(row) = row {
            let change = Change::new("briefs", &row, serde_json::json!({ "text": typed }));
            self.hub.update(cx, |h, cx| h.apply(&[change], cx));
        } else if let Some(change) = topics::follow(&typed, self.hub.read(cx).rows("briefs"), now, now) {
            let id = text(&change.row, "id").to_string();
            self.topics.picked = Some(Pick::Topic(id));
            self.hub.update(cx, |h, cx| h.apply(&[change], cx));
            self.topic_heard.update(cx, |h, cx| h.ask(typed, None, cx));
            self.load_answered(cx);
        }
        self.focus.focus(window, cx);
        cx.notify();
    }

    pub(super) fn naming_el(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (row, field, _) = self.topics.naming.as_ref()?;
        let c = Theme::of(cx).c;
        let (title, save) = if row.is_some() {
            ("Rename the topic", "Save")
        } else {
            ("Follow a topic", "Follow")
        };
        let empty = field.read(cx).value().trim().is_empty();
        let close = cx.listener(|p, _, _, cx| {
            p.topics.naming = None;
            cx.notify();
        });
        let body = div()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_8)
            .child(kit::field(&c).child(div().flex_1().child(Input::new(field).appearance(false))))
            .child(look::fact("Looks in names, decisions and what was said", c.fg_muted));
        Some(
            Modal::new("topic-name", title, close)
                .width(DIALOG_W)
                .focus(&field.focus_handle(cx))
                .child(body)
                .button(
                    Button::new("topic-save", save)
                        .primary()
                        .disabled(empty)
                        .on_click(cx.listener(|p, _, window, cx| p.save_topic(window, cx))),
                )
                .into_any_element(),
        )
    }

    fn topic_row(&self, k: String, name: String, meta: String, on: bool, cx: &Context<Self>) -> Stateful<Div> {
        let c = Theme::of(cx).c;
        self.row_of(&k, cx)
            .h(ROW)
            .when(on, |d| d.bg(c.list_selected))
            .child(look::name(name, &c))
            .child(look::fact(meta, c.fg_muted))
    }

    fn topic_list(&self, picked: Option<&Pick>, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let both = self.both(cx);
        let head = |id: &'static str, label: &'static str, n: usize, cx: &Context<Self>| {
            let open = !self.turned.contains(id);
            let line = group_line(id, label, n, open, &c).on_click(cx.listener(move |p, _, _, cx| {
                if !p.turned.remove(id) {
                    p.turned.insert(id.to_string());
                }
                cx.notify();
            }));
            (div().px(tokens::SPACE_8).child(line), open)
        };
        let mut out = div().flex().flex_col().pb(tokens::SPACE_24);
        if !both.topics.is_empty() {
            let (line, open) = head("topics-followed", "You follow", both.topics.len(), cx);
            out = out.child(line);
            for (t, new) in both.topics.iter().filter(|_| open) {
                let id = text(&t.row, "id").to_string();
                let new = self.topics.was_new.get(&id).copied().unwrap_or(0).max(*new);
                let meta = if new > 0 {
                    format!("{new} new")
                } else {
                    "Nothing new".to_string()
                };
                let on = picked == Some(&Pick::Topic(id.clone()));
                let row = self.topic_row(id.clone(), t.name.clone(), meta, on, cx);
                out = out.child(menu::on_right_click(&id, row, Rc::new(self.topic_menu(t, cx))));
            }
        }
        if !both.repeats.is_empty() {
            let (line, open) = head("topics-repeat", "Meetings that repeat", both.repeats.len(), cx);
            out = out.child(line.pt(tokens::SPACE_12));
            for r in both.repeats.iter().filter(|_| open) {
                let k = format!("repeat:{}:{}", r.profile, r.series);
                let on = picked == Some(&Pick::Series(r.profile.clone(), r.series.clone()));
                out = out.child(self.topic_row(k, r.title.clone(), r.often.clone(), on, cx));
            }
        }
        out
    }

    fn topic_menu(&self, t: &Topic, cx: &Context<Self>) -> Vec<Entry> {
        let (rename, stop) = (t.row.clone(), t.row.clone());
        let id = text(&t.row, "id").to_string();
        vec![
            self.entry(
                "Rename",
                "edit",
                move |p, window, cx| p.name_topic(Some(rename.clone()), window, cx),
                cx,
            ),
            self.copy_topic_entry(Pick::Topic(id), cx),
            self.entry(
                "Stop following",
                "close",
                move |p, _, cx| {
                    let change = Change::new("briefs", &stop, serde_json::json!({ "deleted": 1 }));
                    p.run(
                        Deed {
                            said: "Not followed any more".into(),
                            changes: vec![change],
                        },
                        cx,
                    );
                },
                cx,
            )
            .apart(),
        ]
    }

    fn copy_topic_entry(&self, pick: Pick, cx: &Context<Self>) -> Entry {
        self.entry(
            "Copy as text",
            "copy",
            move |p, _, cx| {
                let words = p.topic_text(&pick, cx);
                p.copy(words, "Topic", cx);
            },
            cx,
        )
    }

    fn topic_text(&self, pick: &Pick, cx: &App) -> String {
        let (d, log) = (self.detail(pick, cx), self.log(cx));
        let mut out = vec![format!("# {}", d.title), d.under.clone()];
        let mut part = |label: &str, rows: Vec<String>| {
            if !rows.is_empty() {
                let rows: Vec<String> = rows.iter().map(|r| format!("- {r}")).collect();
                out.push(format!("## {label}\n\n{}", rows.join("\n")));
            }
        };
        let day = |at: i64| local(at).strftime("%Y-%m-%d").to_string();
        part("Not answered yet", d.questions.iter().map(|q| q.text.clone()).collect());
        part(
            "Still to do",
            d.todos.iter().map(|t| format!("{} ({})", t.text, t.who)).collect(),
        );
        let said = d
            .decided
            .iter()
            .filter_map(|(g, j)| log.groups.get(*g).map(|g| (g, *j)));
        part(
            "Decided",
            said.map(|(g, j)| format!("{} ({})", g.said[j].text, day(g.at)))
                .collect(),
        );
        let met = d.next.iter().chain(&d.meetings);
        part(
            "Meetings",
            met.map(|m| format!("{} ({})", meeting_title(m), starts(m).map(day).unwrap_or_default()))
                .collect(),
        );
        out.join("\n\n") + "\n"
    }

    // A part of a page under its name, that folds, with its first rows until Show all.
    pub(super) fn sect_el(&self, label: &'static str, rows: Vec<AnyElement>, cx: &mut Context<Self>) -> Option<Div> {
        self.sect_of(label, rows, SHOWN, cx)
    }

    // The same with all its rows, where one that is out of sight would be handled unseen.
    pub(super) fn sect_all(&self, label: &'static str, rows: Vec<AnyElement>, cx: &mut Context<Self>) -> Option<Div> {
        self.sect_of(label, rows, usize::MAX, cx)
    }

    fn sect_of(&self, label: &'static str, rows: Vec<AnyElement>, most: usize, cx: &mut Context<Self>) -> Option<Div> {
        if rows.is_empty() {
            return None;
        }
        let c = Theme::of(cx).c;
        let open = !self.turned.contains(label);
        let n = rows.len();
        let all = self.opened.contains(label);
        let shown = match (open, all) {
            (false, _) => 0,
            (_, true) => n,
            _ => n.min(most),
        };
        let more = (open && shown < n).then(|| {
            let look: crate::theme::press::Look = Button::quiet;
            press(
                format!("all-{label}"),
                format!("Show all {n}"),
                look,
                false,
                cx,
                move |p, _, cx| {
                    p.opened.insert(label.to_string());
                    cx.notify();
                },
            )
        });
        let arrow = if open { "fold-open" } else { "fold-shut" };
        let head = div()
            .id(label)
            .flex()
            .items_center()
            .gap(tokens::SPACE_6)
            .cursor_pointer()
            .child(kit::icon(arrow, tokens::ICON_SMALL, c.fg_muted))
            .child(label)
            .on_click(cx.listener(move |p, _, _, cx| {
                if !p.turned.remove(label) {
                    p.turned.insert(label.to_string());
                }
                cx.notify();
            }));
        Some(
            div()
                .flex()
                .flex_col()
                .child(look::sect("", "", &c).ml(-tokens::SPACE_6).gap_0().child(head))
                .children(rows.into_iter().take(shown))
                .children(more.map(|m| div().flex().child(m))),
        )
    }

    fn question_el(&self, i: usize, q: &Question, cx: &mut Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        let (id, m) = (format!("question-{i}"), q.meeting.clone());
        let row = look::tall(SharedString::from(id.clone()), &c)
            .cursor_pointer()
            .child(kit::icon("question", tokens::ICON_ROW, c.fg_strong))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(c.fg_strong)
                    .child(q.text.clone()),
            )
            .on_click(cx.listener(move |p, _, window, cx| p.open_meeting(&m, window, cx)));
        let k = question_key(q);
        let mut entries = vec![self.entry(
            "It is answered",
            "check",
            move |p, _, cx| p.answer_question(k.clone(), cx),
            cx,
        )];
        let to = self.raise_to(&q.meeting, None, cx);
        entries.extend(self.said_menu(&q.text, &q.meeting, &to, cx).iter().cloned());
        menu::on_right_click(&id, row, Rc::new(entries))
    }

    pub(super) fn decided_line(&self, g: usize, j: usize, cx: &mut Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        let log = self.log(cx);
        let Some(g) = log.groups.get(g) else {
            return div().into_any_element();
        };
        let (id, s) = (format!("line-{}", super::decisions::said_key(g, j)), &g.said[j]);
        let (k, words, changed) = (g.key.clone(), s.text.clone(), s.newer.is_some());
        let row = look::tall(SharedString::from(id.clone()), &c)
            .cursor_pointer()
            .child(kit::icon("check", tokens::ICON_ROW, c.fg))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if s.replaced { c.fg_muted } else { c.fg_strong })
                    .child(s.text.clone()),
            )
            .children(changed.then(|| super::tabs::flag("Maybe changed", c.err, &c)))
            .child(look::fact(said_on(g.at, now_ms()), c.fg_muted))
            .on_click(cx.listener(move |p, _, window, cx| {
                if changed {
                    p.changed = Some((k.clone(), words.clone()));
                    cx.notify();
                } else {
                    p.open_decision(k.clone(), words.clone(), window, cx);
                }
            }));
        menu::on_right_click(&id, row, self.log_menu(g, &s.text, cx))
    }

    fn met_el(&self, m: &Row, title: String, cx: &mut Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        let (id, open) = (format!("met-{}", key(m)), m.clone());
        let row = look::tall(SharedString::from(id.clone()), &c)
            .cursor_pointer()
            .child(kit::icon("calendar", tokens::ICON_ROW, c.fg))
            .child(look::name(title, &c))
            .child(look::fact(held_at(m, now_ms()), c.fg_muted))
            .on_click(cx.listener(move |p, _, window, cx| p.open_meeting(&open, window, cx)));
        menu::on_right_click(&id, row, self.meeting_menu(m, cx))
    }

    fn todo_el(&self, i: usize, t: &Todo, cx: &mut Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        let lead = match &t.task {
            Some(r) => self
                .done_check(&format!("series-{}", key(r)), r, &c, cx)
                .into_any_element(),
            None => look::ring(false, &c).into_any_element(),
        };
        let (task, of) = (t.task.clone(), t.meeting.clone());
        look::tall(("series-todo", i), &c)
            .cursor_pointer()
            .child(lead)
            .child(look::name(t.text.clone(), &c))
            .child(look::fact(t.who.clone(), c.fg_muted))
            .on_click(cx.listener(move |p, _, window, cx| match &task {
                Some(r) => cx.emit(OpenTask(r.clone())),
                None => p.open_meeting(&of, window, cx),
            }))
            .into_any_element()
    }

    fn claim_el(&self, i: usize, f: &Row, cx: &mut Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        let to = f.clone();
        look::tall(("topic-claim", i), &c)
            .cursor_pointer()
            .child(kit::icon("book", tokens::ICON_ROW, c.fg))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_color(c.fg_strong)
                    .child(text(f, "text").to_string()),
            )
            .on_click(cx.listener(move |p, _, window, cx| {
                p.follow_line(&super::modes::To::Claim(to.clone()), window, cx);
            }))
            .into_any_element()
    }

    fn detail_el(&self, pick: &Pick, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let d = self.detail(pick, cx);
        let both = self.both(cx);
        let entries = match pick {
            Pick::Topic(id) => both
                .topics
                .iter()
                .find(|(t, _)| text(&t.row, "id") == id)
                .map(|(t, _)| self.topic_menu(t, cx))
                .unwrap_or_default(),
            Pick::Series(..) => vec![self.copy_topic_entry(pick.clone(), cx)],
        };
        let head = look::page_head(&c)
            .child(kit::cut(d.title.clone()).min_w_0())
            .child(menu::more("topic-more", entries));
        let questions = d
            .questions
            .iter()
            .enumerate()
            .map(|(i, q)| self.question_el(i, q, cx))
            .collect();
        let to_do = d
            .todos
            .iter()
            .enumerate()
            .map(|(i, t)| self.todo_el(i, t, cx))
            .collect();
        let decided = d.decided.iter().map(|(g, j)| self.decided_line(*g, *j, cx)).collect();
        let next = d.next.iter().map(|m| (m, "Next one".to_string()));
        let met = next.chain(d.meetings.iter().map(|m| (m, meeting_title(m))));
        let met = met.map(|(m, title)| self.met_el(m, title, cx)).collect();
        let claims = d
            .claims
            .iter()
            .enumerate()
            .map(|(i, f)| self.claim_el(i, f, cx))
            .collect();
        let page = div()
            .flex()
            .flex_col()
            .px(tokens::SPACE_48)
            .pt(tokens::SPACE_12)
            .pb(tokens::SPACE_48)
            .child(look::title(d.title.clone(), &c))
            .child(
                div()
                    .pt(tokens::SPACE_4)
                    .text_size(tokens::TEXT_SMALL)
                    .text_color(c.fg_muted)
                    .child(d.under.clone()),
            )
            .children(self.sect_el("Not answered yet", questions, cx))
            .children(self.sect_el("Still to do", to_do, cx))
            .children(self.sect_el("Decided", decided, cx))
            .children(self.sect_el("Meetings", met, cx))
            .children(self.sect_el("In the Library", claims, cx));
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .h_full()
            .child(head)
            .child(div().flex_1().min_h_0().child(kit::page("topic-page", page)))
    }

    pub(super) fn topics_page(&self, cx: &mut Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        let both = self.both(cx);
        // Without topics the page explains them, until a meeting that repeats is chosen.
        let explains = both.topics.is_empty() && self.topics.picked.is_none();
        let picked = self.picked_topic(cx).filter(|_| !explains);
        let list = div()
            .flex()
            .flex_col()
            .flex_none()
            .w(LIST_W)
            .max_w(relative(0.5))
            .h_full()
            .border_r_1()
            .border_color(c.border)
            .children(self.tabs_el(cx));
        let empty = both.topics.is_empty() && both.repeats.is_empty();
        let list = if empty {
            list
        } else {
            let rows = self.topic_list(picked.as_ref(), cx);
            list.child(div().flex_1().min_h_0().child(kit::page("topic-list", rows)))
        };
        let explain = explains.then(|| {
            let start = press("topic-first", "Follow a topic", filled, false, cx, |p, window, cx| {
                p.start_following(window, cx);
            });
            look::nothing(
                "search",
                "No topics yet",
                "Follow a word such as rye flour, and see every meeting and decision about it.",
                [start],
                &c,
            )
        });
        let right = match &picked {
            Some(pick) => self.detail_el(pick, cx),
            None => div().flex().flex_1().h_full().children(explain),
        };
        div().flex().size_full().child(list).child(right).into_any_element()
    }

    pub(super) fn topic_state(&self, cx: &App) -> Vec<(String, Vec<String>)> {
        let both = self.both(cx);
        let mut out = vec![
            (
                "You follow".to_string(),
                both.topics.iter().map(|(t, n)| format!("{} | {n}", t.name)).collect(),
            ),
            (
                "Meetings that repeat".to_string(),
                both.repeats
                    .iter()
                    .map(|r| format!("{} | {}", r.title, r.often))
                    .collect(),
            ),
        ];
        if let Some(pick) = self.picked_topic(cx) {
            out.push((self.detail(&pick, cx).title.clone(), vec![self.topic_text(&pick, cx)]));
        }
        out
    }
}
