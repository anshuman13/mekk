// The tabs of the Meetings page: what comes, what was held, what was decided, the week with the time in meetings, and the
// topics. All but Topics are one list of groups that fold; the search takes the place of the list.
use std::collections::HashSet;
use std::rc::Rc;

use gpui_kit::component::input::Input;
use gpui_kit::prelude::*;
use gpui_kit::*;
use hubstore::sync::{Row, text};
use tilework_gpui::{Choices, GroupHeader, IconButton, SearchMenu};

use super::after::rules::to_approve_of;
use super::dates::{Dated as Picked, DatesDialog};
use super::decisions::said_key;
use super::find::{Hit, MONTHS, Show, Why, find, held, keep, months, no_summary, short_day};
use super::load::Load;
use super::rules::{self, Entry as Folded, display_name, is_all_day, is_event, is_live_now, people_of, starts};
use super::week::Left;
use super::{Meetings, groups};
use crate::format::{capital, plural};
use crate::hub::heard::Heard;
use crate::hub::look;
use crate::hub::rows::{key, meeting_title};
use crate::hub::tasks::search::{match_hits, parse_query};
use crate::ops::mcp::CONNECTORS_URL;
use crate::theme::menu::{self, Entry};
use crate::theme::press::{filled, on, pill, press};
use crate::theme::{Colors, Theme, kit, tokens};
use crate::time::{clock, day_start, now_ms, when};
use crate::workspace::files::char_ranges;

// Faces in a row; the others are counted.
const FACES: usize = 3;
const LOADING: usize = 6;
const DOT: Pixels = px(8.);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mode {
    List,
    Earlier,
    Decisions,
    Week,
    // The other side of the week.
    Load,
    Topics,
}

impl Mode {
    pub const ALL: [Self; 6] = [
        Self::List,
        Self::Earlier,
        Self::Decisions,
        Self::Week,
        Self::Load,
        Self::Topics,
    ];
    const TABS: [Self; 5] = [Self::List, Self::Earlier, Self::Decisions, Self::Week, Self::Topics];

    pub fn label(self) -> &'static str {
        match self {
            Self::List => "Coming up",
            Self::Earlier => "Earlier",
            Self::Decisions => "Decisions",
            Self::Week => "Week",
            Self::Load => "Time in meetings",
            Self::Topics => "Topics",
        }
    }

    fn filters(self) -> bool {
        matches!(self, Self::Earlier | Self::Decisions)
    }

    fn finds(self) -> bool {
        matches!(self, Self::List | Self::Earlier | Self::Decisions)
    }
}

// What stands before a group's name.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    Going,
    Day,
    Check,
    Done,
    Said,
    Time,
}

#[derive(Clone)]
pub enum Line {
    // A meeting to come, and whether its Join is the filled one.
    Coming(Row, bool),
    // Routine meetings under one row, by the key of the first.
    Fold(String, Vec<Row>),
    Held(Row),
    // A decision by its place in the log.
    Said(usize, usize),
    Hit(Hit),
    Left(Rc<Left>),
    Done(Row),
    // A series by its place among those the time went to.
    Series(usize),
}

pub struct Group {
    pub label: String,
    pub mark: Mark,
    // Starts folded.
    shut: bool,
    pub lines: Vec<Line>,
}

impl Group {
    pub fn new(label: impl Into<String>, mark: Mark, lines: Vec<Line>) -> Self {
        Self {
            label: label.into(),
            mark,
            shut: false,
            lines,
        }
    }
}

impl Line {
    pub fn key(&self, p: &Meetings, cx: &App) -> String {
        match self {
            Self::Coming(m, _) | Self::Held(m) => key(m),
            Self::Fold(k, _) => format!("fold:{k}"),
            Self::Said(g, j) => p.log(cx).groups.get(*g).map(|g| said_key(g, *j)).unwrap_or_default(),
            Self::Hit(h) => format!("hit:{}", key(&h.meeting)),
            Self::Left(o) => format!("open:{}", o.key),
            Self::Done(r) => format!("done:{}", key(r)),
            Self::Series(i) => format!("series:{i}"),
        }
    }

    pub fn says(&self, p: &Meetings, cx: &App) -> String {
        match self {
            Self::Coming(m, _) | Self::Held(m) => meeting_title(m),
            Self::Fold(_, rows) => rules::fold_label(rows.len()),
            Self::Said(g, j) => p
                .log(cx)
                .groups
                .get(*g)
                .map(|g| format!("{} | {}", g.said[*j].text, g.title))
                .unwrap_or_default(),
            Self::Hit(h) => format!("{} | {}", meeting_title(&h.meeting), h.why.line()),
            Self::Left(o) => format!("{} | {}", o.title, o.why.text()),
            Self::Done(r) => crate::hub::tasks::parts::task_title(r),
            Self::Series(i) => p.load_of(cx).series.get(*i).map(super::load::says).unwrap_or_default(),
        }
    }
}

// What the groups of the shown tab are made of.
#[derive(Clone, PartialEq)]
pub struct Shown {
    stamp: (u64, i64),
    mode: Mode,
    query: String,
    show: Show,
    heard: usize,
    folds: HashSet<String>,
    back: i64,
}

// The search and the filter of the lists.
#[derive(Default)]
pub struct Narrow {
    pub finding: bool,
    pub show: Show,
    filtering: bool,
    // The calendar of Choose dates while it is open.
    pub dating: Option<(Entity<DatesDialog>, Subscription)>,
}

#[derive(Clone, Copy)]
enum Item {
    // What stands over the groups: the steps of the week, or the hours.
    Top,
    Head(usize),
    Line(usize, usize),
    Asking,
    Failed,
    End,
}

// A small pill with a dot, for what a row wants you to see.
pub(super) fn flag(says: impl Into<SharedString>, tone: Hsla, c: &Colors) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(tokens::SPACE_6)
        .h(tokens::H_PILL)
        .px(tokens::SPACE_8)
        .rounded_full()
        .border_1()
        .border_color(c.border)
        .text_size(tokens::TEXT_META)
        .text_color(c.fg_muted)
        .child(div().size(DOT).rounded_full().bg(tone))
        .child(says.into())
}

pub(super) fn faces(m: &Row, c: &Colors) -> Vec<AnyElement> {
    let people: Vec<String> = people_of(m).iter().map(|p| display_name(p)).collect();
    let more = people.len().saturating_sub(FACES);
    let shown = people.iter().take(FACES).map(|p| look::face(p).into_any_element());
    let more = (more > 0).then(|| look::fact(format!("+{more}"), c.fg_muted).into_any_element());
    shown.chain(more).collect()
}

// "Today 08:30", else its day.
pub(super) fn held_at(m: &Row, now: i64) -> String {
    match starts(m) {
        Some(s) if day_start(s) == day_start(now) => format!("Today {}", clock(s)),
        Some(s) if s > now => capital(&when(s, now)),
        Some(s) => short_day(s, now),
        None => String::new(),
    }
}

pub(super) fn said_on(at: i64, now: i64) -> String {
    if day_start(at) == day_start(now) {
        "Today".into()
    } else {
        short_day(at, now)
    }
}

fn found(t: &str, query: &str, c: &Colors) -> StyledText {
    StyledText::new(t.to_string()).with_highlights(char_ranges(t, &match_hits(t, query), c.accent))
}

impl Meetings {
    pub(super) fn query(&self, cx: &App) -> String {
        if self.narrow.finding {
            self.search.read(cx).value().trim().to_string()
        } else {
            String::new()
        }
    }

    // The search's words, without its @people.
    pub(super) fn words(&self, cx: &App) -> String {
        parse_query(&self.query(cx)).words.join(" ")
    }

    pub(super) fn narrowed(&mut self, cx: &mut Context<Self>) {
        self.cursor = None;
        self.list.top();
        let (words, span) = (self.words(cx), self.narrow.show.span(now_ms()));
        self.heard.update(cx, |h, cx| h.ask(words, span, cx));
        cx.notify();
    }

    pub(super) fn set_mode(&mut self, mode: Mode, cx: &mut Context<Self>) {
        self.mode = mode;
        self.week.back = 0;
        self.cursor = None;
        self.opened.clear();
        self.note.clear();
        self.narrow.finding &= mode.finds();
        if !mode.filters() {
            self.narrow.show = Show::All;
        }
        self.list.top();
        cx.notify();
    }

    pub(super) fn start_finding(&mut self, typed: &str, window: &mut Window, cx: &mut Context<Self>) {
        if !self.mode.finds() {
            self.set_mode(Mode::List, cx);
        }
        self.narrow.finding = true;
        self.search.update(cx, |i, cx| {
            i.set_value(typed.to_string(), window, cx);
            i.focus(window, cx);
        });
        self.narrowed(cx);
    }

    pub(super) fn stop_finding(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.narrow.finding = false;
        self.search.update(cx, |i, cx| i.set_value("", window, cx));
        self.focus.focus(window, cx);
        self.narrowed(cx);
    }

    fn set_show(&mut self, show: Show, cx: &mut Context<Self>) {
        self.narrow.show = show;
        self.narrow.filtering = false;
        self.narrowed(cx);
    }

    fn choose_dates(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let dialog = cx.new(|cx| DatesDialog::new(window, cx));
        let sub = cx.subscribe(&dialog, |p, _, picked: &Picked, cx| {
            p.narrow.dating = None;
            if let Some((from, to)) = picked.0 {
                p.set_show(Show::Dates(from, to), cx);
            }
            cx.notify();
        });
        self.narrow.dating = Some((dialog, sub));
        cx.notify();
    }

    // The groups of the shown tab.
    pub fn groups(&self, cx: &App) -> Rc<Vec<Group>> {
        let query = self.query(cx);
        let heard = if query.is_empty() {
            0
        } else {
            self.heard.read(cx).hits(&self.words(cx)).len()
        };
        let k = Shown {
            stamp: self.hub.read(cx).stamp(),
            mode: self.mode,
            query,
            show: self.narrow.show,
            heard,
            folds: self.folds.clone(),
            back: self.week.back,
        };
        self.shown.get(k, || {
            if !self.query(cx).is_empty() {
                return self.hits(cx);
            }
            match self.mode {
                Mode::List => self.coming(cx),
                Mode::Earlier => self.earlier(cx),
                Mode::Decisions => self.decided(cx),
                Mode::Week => self.week_groups(cx),
                Mode::Load => self.load_groups(cx),
                Mode::Topics => Vec::new(),
            }
        })
    }

    fn coming(&self, cx: &App) -> Vec<Group> {
        let now = now_ms();
        let (series, counts) = (self.series_keys(cx), self.counts(cx));
        let facts = |m: &Row| rules::fold_facts(m, &counts, &series, now);
        let days = groups::coming(self.meetings(cx), now);
        let filled = groups::next_call(&days, now);
        let one = |m: Row| {
            let main = filled.as_deref() == Some(key(&m).as_str());
            Line::Coming(m, main)
        };
        days.into_iter()
            .map(|(label, rows)| {
                // All of today is what the page is opened for, so it never folds.
                let today = label == groups::TODAY;
                let lines = if today {
                    rows.into_iter().map(one).collect()
                } else {
                    self.routine(rules::fold_meetings(&rows, facts))
                };
                Group::new(label, if today { Mark::Going } else { Mark::Day }, lines)
            })
            .collect()
    }

    fn routine(&self, entries: Vec<Folded<Row>>) -> Vec<Line> {
        let mut out = Vec::new();
        for e in entries {
            match e {
                Folded::One(m) => out.push(Line::Coming(m, false)),
                Folded::Fold(rows) => {
                    let k = key(&rows[0]);
                    out.push(Line::Fold(k.clone(), rows.clone()));
                    if self.folds.contains(&k) {
                        out.extend(rows.into_iter().map(|m| Line::Coming(m, false)));
                    }
                }
            }
        }
        out
    }

    // The months, or all in one group under the name of the filter.
    fn by_month(&self, rows: Vec<(i64, Line)>, mark: Mark) -> Vec<Group> {
        let now = now_ms();
        if self.narrow.show != Show::All {
            let lines: Vec<Line> = rows.into_iter().map(|r| r.1).collect();
            let one = Group::new(self.narrow.show.label(now), mark, lines);
            return Some(one).filter(|g| !g.lines.is_empty()).into_iter().collect();
        }
        let months = months(rows, |r| r.0, now).into_iter().enumerate();
        months
            .map(|(i, m)| Group {
                shut: i >= MONTHS,
                ..Group::new(m.label, mark, m.rows.into_iter().map(|r| r.1).collect())
            })
            .collect()
    }

    fn earlier(&self, cx: &App) -> Vec<Group> {
        let now = now_ms();
        let rows = keep(held(self.meetings(cx), now), self.items(cx), self.narrow.show, now);
        // What still runs stands under Coming up.
        let over = rows.into_iter().filter(|m| !is_live_now(m, now) || is_all_day(m));
        let rows = over.map(|m| (starts(&m).unwrap_or(0), Line::Held(m)));
        self.by_month(rows.collect(), Mark::Day)
    }

    fn decided(&self, cx: &App) -> Vec<Group> {
        let (now, log) = (now_ms(), self.log(cx));
        let all = log.groups.iter().map(|g| g.meeting.clone()).collect();
        let kept: HashSet<String> = keep(all, self.items(cx), self.narrow.show, now)
            .iter()
            .map(key)
            .collect();
        let of = log.groups.iter().enumerate().filter(|(_, g)| kept.contains(&g.key));
        let rows = of.flat_map(|(i, g)| (0..g.said.len()).map(move |j| (g.at, Line::Said(i, j))));
        self.by_month(rows.collect(), Mark::Check)
    }

    fn hits(&self, cx: &App) -> Vec<Group> {
        let hub = self.hub.read(cx);
        let q = parse_query(&self.query(cx));
        let words: Vec<String> = q.words.into_iter().chain(q.tags).collect();
        let hits = self.heard.read(cx).hits(&self.words(cx));
        let at = hits.iter().filter_map(|h| Some((h.meeting.clone(), h.spot.clone()?)));
        let all = find(
            hub.rows("meetings"),
            hub.rows("items"),
            self.narrow.show,
            (&words, &q.people),
            &at.collect(),
            now_ms(),
        );
        let (said, named): (Vec<Hit>, Vec<Hit>) = all.into_iter().partition(|h| matches!(h.why, Why::Said(_)));
        [("Meetings", Mark::Day, named), ("What was said", Mark::Said, said)]
            .into_iter()
            .filter(|(_, _, hits)| !hits.is_empty())
            .map(|(label, mark, hits)| Group::new(label, mark, hits.into_iter().map(Line::Hit).collect()))
            .collect()
    }

    fn fold_key(&self, g: &Group) -> String {
        format!("{}:{}", self.mode.label(), g.label)
    }

    fn is_open(&self, g: &Group) -> bool {
        g.shut == self.turned.contains(&self.fold_key(g))
    }

    // The keys of the rows in screen order.
    pub(super) fn keys(&self, cx: &App) -> Vec<String> {
        if self.mode == Mode::Topics {
            return self.topic_keys(cx);
        }
        let groups = self.groups(cx);
        let open = groups.iter().filter(|g| self.is_open(g));
        open.flat_map(|g| g.lines.iter().map(|l| l.key(self, cx))).collect()
    }

    pub(super) fn open_key_row(&mut self, k: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.mode == Mode::Topics {
            return self.pick_topic_key(k, window, cx);
        }
        let groups = self.groups(cx);
        let line = groups
            .iter()
            .flat_map(|g| &g.lines)
            .find(|l| l.key(self, cx) == k)
            .cloned();
        if let Some(line) = line {
            self.cursor = Some(k.to_string());
            self.open_line(&line, window, cx);
        }
    }

    fn open_line(&mut self, line: &Line, window: &mut Window, cx: &mut Context<Self>) {
        match line {
            Line::Coming(m, _) | Line::Held(m) => self.open_meeting(m, window, cx),
            Line::Fold(k, _) => self.toggle_fold(k.clone(), cx),
            Line::Said(g, j) => {
                let log = self.log(cx);
                let Some(g) = log.groups.get(*g) else { return };
                let s = &g.said[*j];
                if s.newer.is_some() {
                    self.changed = Some((g.key.clone(), s.text.clone()));
                    cx.notify();
                } else {
                    self.open_decision(g.key.clone(), s.text.clone(), window, cx);
                }
            }
            Line::Hit(h) => {
                let said = matches!(h.why, Why::Said(_)).then(|| self.words(cx));
                self.open_at(key(&h.meeting), said, window, cx);
            }
            Line::Left(o) => self.open_left(o, cx),
            Line::Done(r) => cx.emit(crate::hub::home::OpenTask(r.clone())),
            Line::Series(i) => {
                let latest = self.load_of(cx).series.get(*i).map(|s| s.latest.clone());
                if let Some(m) = latest {
                    self.open_series(&m, window, cx);
                }
            }
        }
    }

    fn filter_entries(&self, cx: &Context<Self>) -> Vec<Entry> {
        let now = self.narrow.show;
        let me = cx.weak_entity();
        let entry = |label: &'static str, on: bool, act: fn(&mut Self, &mut Window, &mut Context<Self>)| {
            let me = me.clone();
            Entry::toggle(label, on, move |window, cx| {
                let me = me.clone();
                // The menu gives the keys back first.
                window.defer(cx, move |window, cx| {
                    let _ = me.update(cx, |p, cx| {
                        p.narrow.filtering = false;
                        act(p, window, cx);
                    });
                });
            })
        };
        vec![
            entry("All", now == Show::All, |p, _, cx| p.set_show(Show::All, cx)),
            entry("With tasks to approve", now == Show::Approve, |p, _, cx| {
                p.set_show(Show::Approve, cx);
            }),
            entry("Without a summary", now == Show::NoSummary, |p, _, cx| {
                p.set_show(Show::NoSummary, cx);
            }),
            entry("This month", now == Show::Month, |p, _, cx| p.set_show(Show::Month, cx)).apart(),
            entry("This year", now == Show::Year, |p, _, cx| p.set_show(Show::Year, cx)),
            entry("Choose dates", matches!(now, Show::Dates(..)), Self::choose_dates),
            entry("A person", false, |p, window, cx| p.start_finding("@", window, cx)),
        ]
    }

    // The head of the page and its tabs.
    pub(super) fn tabs_el(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let c = Theme::of(cx).c;
        let ends: Vec<AnyElement> = match self.mode {
            Mode::Week => vec![
                look::quiet("week-copy", "copy", "Copy the week as text", cx, |p, _, cx| {
                    p.copy_week(cx)
                }),
                press(
                    "week-time",
                    "Time in meetings",
                    |b| pill(b).icon("history"),
                    false,
                    cx,
                    |p, _, cx| p.set_mode(Mode::Load, cx),
                ),
            ],
            Mode::Load => vec![press("week-back", "Back to the week", pill, false, cx, |p, _, cx| {
                p.set_mode(Mode::Week, cx);
            })],
            Mode::Topics => vec![look::quiet(
                "topic-new",
                "add",
                "Follow a topic",
                cx,
                |p, window, cx| {
                    p.start_following(window, cx);
                },
            )],
            _ => vec![press(
                "meetings-new",
                "New notes",
                |b| pill(b).icon("add"),
                false,
                cx,
                |p, window, cx| p.new_notes(window, cx),
            )],
        };
        let what = match self.mode {
            Mode::Week | Mode::Load => "The week",
            _ => "The calendar",
        };
        let at = match self.mode {
            Mode::Load => Mode::Week,
            mode => mode,
        };
        let at = Mode::TABS.iter().position(|m| *m == at);
        let me = cx.weak_entity();
        let tabs =
            Choices::pills("meetings-tabs", "Views", Mode::TABS.map(Mode::label), at).on_pick(move |i, _, cx| {
                let mode = Mode::TABS[*i];
                let _ = me.update(cx, |p, cx| p.set_mode(mode, cx));
            });
        let find = self.mode.finds().then(|| {
            look::round("meetings-find", "search", "Search meetings", cx, |p, window, cx| {
                p.start_finding("", window, cx);
            })
        });
        let filter = self.mode.filters().then(|| {
            let me = cx.weak_entity();
            SearchMenu::new(
                "meetings-filter",
                IconButton::new("meetings-filter-button", "Filter", "funnel-lines").round(),
                self.filter_entries(cx),
            )
            .placeholder("Filter...")
            .open(self.narrow.filtering)
            .on_open_change(move |open, _, cx| {
                let _ = me.update(cx, |p, cx| {
                    p.narrow.filtering = *open;
                    cx.notify();
                });
            })
        });
        let field = self.narrow.finding.then(|| {
            let close = look::quiet("meetings-find-close", "close", "Close search", cx, |p, window, cx| {
                p.stop_finding(window, cx);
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
        let bar = look::bar_row()
            .child(tabs)
            .child(div().flex_1())
            .children(find)
            .children(filter);
        std::iter::once(look::head("calendar", "Meetings", &c).children(ends).into_any_element())
            .chain(look::not_synced(&self.hub, what, &c, cx).map(IntoElement::into_any_element))
            .chain([bar.into_any_element()])
            .chain(field.map(IntoElement::into_any_element))
            .collect()
    }

    fn group_head(&self, g: &Group, cx: &Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let (icon, tone) = match g.mark {
            Mark::Going => ("mark-half", c.mark_going),
            Mark::Day => ("calendar", c.fg_muted),
            Mark::Check => ("check", c.fg_muted),
            Mark::Done => ("pass-filled", c.mark_done),
            Mark::Said => ("comment", c.fg_muted),
            Mark::Time => ("history", c.fg_muted),
        };
        let k = self.fold_key(g);
        let fold = on(cx, move |p: &mut Self, _, cx| {
            if !p.turned.remove(&k) {
                p.turned.insert(k.clone());
            }
            cx.notify();
        });
        let mut head = GroupHeader::new(format!("meetings-{}", g.label), g.label.clone())
            .mark(icon, tone)
            .on_fold(self.is_open(g), move |_, window, cx| fold(window, cx));
        if g.mark != Mark::Time {
            head = head.count(g.lines.len());
        }
        if matches!(g.mark, Mark::Going | Mark::Done) {
            head = head.tinted();
        }
        div().px(tokens::SPACE_8).child(head)
    }

    // A row with the cursor on it when the keys are there, that opens what it is.
    pub(super) fn row_of(&self, k: &str, cx: &Context<Self>) -> Stateful<Div> {
        let c = Theme::of(cx).c;
        let (here, at, name) = (self.cursor.as_deref() == Some(k), k.to_string(), k.to_string());
        look::line(SharedString::from(format!("row-{k}")), &c)
            .debug_selector(|| name)
            .cursor_pointer()
            .when(here, |d| d.bg(c.background_row_hover))
            .on_click(cx.listener(move |p, _, window, cx| {
                p.focus.focus(window, cx);
                p.open_key_row(&at, window, cx);
            }))
    }

    fn coming_el(&self, m: &Row, main: bool, cx: &mut Context<Self>) -> AnyElement {
        let (c, now, k) = (Theme::of(cx).c, now_ms(), key(m));
        // A flight or a day out of office is no meeting that runs.
        let live = is_live_now(m, now) && !is_all_day(m) && !is_event(m);
        let join = groups::join_url(m, now)
            .or_else(|| main.then(|| groups::call_url(m, now)).flatten())
            .map(|url| {
                let look = if main { filled } else { pill };
                press(format!("join-{k}"), "Join", look, false, cx, move |_, _, cx| {
                    cx.stop_propagation();
                    cx.open_url(&url);
                })
            });
        let time = if is_all_day(m) {
            "All day".to_string()
        } else {
            starts(m).map(clock).unwrap_or_default()
        };
        let row = self
            .row_of(&k, cx)
            .child(kit::icon("calendar", tokens::ICON_ROW, c.fg))
            .child(look::name(meeting_title(m), &c))
            .children(live.then(|| look::fact("On now", c.fg_muted)))
            .children(join)
            .children(faces(m, &c))
            .child(look::fact(time, c.fg_muted));
        menu::on_right_click(&k, row, self.meeting_menu(m, cx))
    }

    fn fold_el(&self, k: &str, rows: &[Row], cx: &mut Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        let icon = if self.folds.contains(k) {
            "chevron-down"
        } else {
            "chevron-right"
        };
        let label = rules::fold_label(rows.len());
        self.row_of(&format!("fold:{k}"), cx)
            .child(kit::icon(icon, tokens::ICON_ROW, c.fg_muted))
            .child(look::name(label, &c).text_color(c.fg_muted))
            .child(look::fact(starts(&rows[0]).map(clock).unwrap_or_default(), c.fg_muted))
            .into_any_element()
    }

    fn held_el(&self, m: &Row, cx: &mut Context<Self>) -> AnyElement {
        let (c, now, k) = (Theme::of(cx).c, now_ms(), key(m));
        let waits = to_approve_of(self.counts(cx).get(&k));
        let decided = rules::list_of(text(m, "decisions")).len();
        let none = no_summary(m) && !super::notes_page::is_notes(m) && !is_event(m) && !people_of(m).is_empty();
        let row = self
            .row_of(&k, cx)
            .child(kit::icon("calendar", tokens::ICON_ROW, c.fg))
            .child(look::name(meeting_title(m), &c))
            .children((waits > 0).then(|| flag(format!("{waits} to approve"), c.mark_going, &c)))
            .children((decided > 0).then(|| look::fact(plural(decided, "decision"), c.fg_muted)))
            .children(none.then(|| look::fact("No summary", c.err)))
            .child(look::fact(held_at(m, now), c.fg_muted));
        menu::on_right_click(&k, row, self.meeting_menu(m, cx))
    }

    pub(super) fn said_el(&self, g: usize, j: usize, cx: &mut Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        let log = self.log(cx);
        let Some(g) = log.groups.get(g) else {
            return div().into_any_element();
        };
        let (k, s) = (said_key(g, j), &g.said[j]);
        let name = look::name(s.text.clone(), &c).when(s.replaced, |d| d.text_color(c.fg_muted));
        let row = self
            .row_of(&k, cx)
            .child(kit::icon("check", tokens::ICON_ROW, c.fg))
            .child(name)
            .children(s.newer.is_some().then(|| flag("Maybe changed", c.err, &c)))
            .child(
                kit::cut(g.title.clone())
                    .max_w(relative(0.3))
                    .text_size(tokens::TEXT_META)
                    .text_color(c.fg_muted),
            )
            .child(look::fact(said_on(g.at, now_ms()), c.fg_muted));
        menu::on_right_click(&k, row, self.log_menu(g, &s.text, cx))
    }

    fn hit_el(&self, h: &Hit, cx: &mut Context<Self>) -> AnyElement {
        let (c, now, m) = (Theme::of(cx).c, now_ms(), &h.meeting);
        let (k, words) = (format!("hit:{}", key(m)), self.words(cx));
        let why = (h.why != Why::Name).then(|| {
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(tokens::TEXT_META)
                .text_color(c.fg_muted)
                .child(found(&h.why.line(), &words, &c))
        });
        let next = starts(m).is_some_and(|s| s > now);
        let icon = if matches!(h.why, Why::Said(_)) {
            "comment"
        } else {
            "calendar"
        };
        let title = meeting_title(m);
        let row = self
            .row_of(&k, cx)
            .child(kit::icon(icon, tokens::ICON_ROW, c.fg))
            .child(
                div()
                    .when(why.is_some(), |d| d.flex_none().max_w(relative(0.5)))
                    .when(why.is_none(), |d| d.flex_1())
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(c.fg_strong)
                    .child(found(&title, &words, &c)),
            )
            .children(why)
            .children(if next { faces(m, &c) } else { Vec::new() })
            .child(look::fact(held_at(m, now), c.fg_muted));
        menu::on_right_click(&k, row, self.meeting_menu(m, cx))
    }

    fn line_of(&self, line: &Line, load: Option<&Load>, cx: &mut Context<Self>) -> AnyElement {
        match line {
            Line::Coming(m, main) => self.coming_el(m, *main, cx),
            Line::Fold(k, rows) => self.fold_el(k, rows, cx),
            Line::Held(m) => self.held_el(m, cx),
            Line::Said(g, j) => self.said_el(*g, *j, cx),
            Line::Hit(h) => self.hit_el(h, cx),
            Line::Left(o) => self.left_el(o, cx),
            Line::Done(r) => self.done_el(r, cx),
            Line::Series(i) => match load.and_then(|l| l.series.get(*i)) {
                Some(s) => self.series_el(*i, s, cx),
                None => div().into_any_element(),
            },
        }
    }

    // Why the shown tab is empty, and the way on.
    fn nothing_el(&self, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let (query, show) = (self.query(cx), self.narrow.show);
        if !query.is_empty() || (show != Show::All && self.mode.filters()) {
            let words: Vec<String> = query.split_whitespace().map(str::to_string).collect();
            let clear = press("meetings-clear", "Clear", pill, false, cx, |p, window, cx| {
                p.narrow.show = Show::All;
                p.stop_finding(window, cx);
            });
            return look::nothing("calendar", show.nothing(&words, now_ms()), "", [clear], &c);
        }
        match self.mode {
            Mode::Week => {
                let last = (self.week.back == 0).then(|| {
                    press("week-last", "Show last week", pill, false, cx, |p, _, cx| {
                        p.step_week(1, cx)
                    })
                });
                let head = if self.week.back == 0 {
                    "Nothing this week yet"
                } else {
                    "Nothing in this week"
                };
                look::nothing("calendar", head, "What you finish and decide shows up here.", last, &c)
            }
            Mode::Decisions => look::nothing(
                "check",
                "No decisions yet",
                "Decisions from your meeting summaries appear here.",
                [],
                &c,
            ),
            _ if self.hub.read(cx).not_connected("calendar:") => {
                let connect = press(
                    "meetings-connect",
                    "Connect a calendar",
                    filled,
                    false,
                    cx,
                    |_, _, cx| {
                        cx.open_url(CONNECTORS_URL);
                    },
                );
                let line = "Meetings come in by themselves once Mordin may read your calendar.";
                look::nothing("calendar", "No meetings yet", line, [connect], &c)
            }
            _ => look::nothing("calendar", "No meetings", "", [], &c),
        }
    }

    fn asking(&self, cx: &App) -> (bool, bool) {
        let words = self.words(cx);
        let heard = self.heard.read(cx);
        let failed = heard.failed.is_some() && !words.is_empty();
        let span = self.narrow.show.span(now_ms());
        (!failed && !words.is_empty() && !heard.answered(&words, span), failed)
    }

    fn unheard_el(&self, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let why = self.heard.read(cx).failed.clone().unwrap_or_default();
        let retry = kit::button("heard-retry", "Retry", &c)
            .on_click(cx.listener(|p, _, _, cx| p.heard.update(cx, Heard::again)));
        crate::theme::failed(cx, format!("Could not search what was said: {why}"), Some(retry), &c)
    }

    fn body_el(&self, cx: &mut Context<Self>) -> AnyElement {
        let hub = self.hub.read(cx);
        if hub.reading() || !hub.tables.contains_key("meetings") {
            return div()
                .px(tokens::SPACE_16)
                .child(kit::loading_lines("meetings-loading", LOADING))
                .into_any_element();
        }
        let groups = self.groups(cx);
        let (asking, failed) = self.asking(cx);
        let mut items: Vec<(Item, String)> = Vec::new();
        let mut cursor = None;
        let topped = matches!(self.mode, Mode::Week | Mode::Load) && !(self.mode == Mode::Load && groups.is_empty());
        if topped {
            items.push((Item::Top, "top".into()));
        }
        if groups.is_empty() && !asking && !failed {
            let top = topped.then(|| self.top_el(cx));
            return div()
                .flex()
                .flex_col()
                .size_full()
                .children(top)
                .child(self.nothing_el(cx))
                .into_any_element();
        }
        if failed {
            items.push((Item::Failed, "failed".into()));
        }
        for (i, g) in groups.iter().enumerate() {
            items.push((Item::Head(i), format!("head:{}", g.label)));
            if !self.is_open(g) {
                continue;
            }
            for (j, l) in g.lines.iter().enumerate() {
                let k = l.key(self, cx);
                if self.cursor.as_ref() == Some(&k) {
                    cursor = Some(items.len());
                }
                items.push((Item::Line(i, j), k));
            }
        }
        if asking {
            items.push((Item::Asking, "asking".into()));
        }
        items.push((Item::End, "end".into()));
        let (items, keys): (Vec<Item>, Vec<String>) = items.into_iter().unzip();
        self.list.set(keys.into_iter().map(|k| (k, None)).collect(), cursor);
        let load = (self.mode == Mode::Load).then(|| self.load_of(cx));
        self.list
            .view(cx.processor(move |p: &mut Self, i: usize, _, cx| {
                let c = Theme::of(cx).c;
                match items[i] {
                    Item::Top => p.top_el(cx),
                    Item::Head(g) => p.group_head(&groups[g], cx).into_any_element(),
                    Item::Line(g, j) => {
                        let line = p.line_of(&groups[g].lines[j], load.as_deref(), cx);
                        div().w_full().child(line).into_any_element()
                    }
                    Item::Asking => div()
                        .px(tokens::SPACE_16)
                        .py(tokens::SPACE_8)
                        .text_size(tokens::TEXT_SMALL)
                        .text_color(c.fg_muted)
                        .child("Searching what was said\u{2026}")
                        .into_any_element(),
                    Item::Failed => div().px(tokens::SPACE_16).child(p.unheard_el(cx)).into_any_element(),
                    Item::End => div().h(tokens::SPACE_24).into_any_element(),
                }
            }))
            .into_any_element()
    }

    fn top_el(&self, cx: &mut Context<Self>) -> AnyElement {
        if self.mode == Mode::Load {
            self.hours_top(cx)
        } else {
            self.week_top(cx)
        }
    }

    pub(super) fn tab_page(&self, cx: &mut Context<Self>) -> AnyElement {
        if self.mode == Mode::Topics {
            return self.topics_page(cx);
        }
        look::page()
            .children(self.tabs_el(cx))
            .child(div().flex_1().min_h_0().child(self.body_el(cx)))
            .into_any_element()
    }

    // What the tab lists, for a chat that reads the page and the test bridge.
    pub(super) fn listed(&self, cx: &App) -> Vec<(String, Vec<String>)> {
        if self.mode == Mode::Topics {
            return self.topic_state(cx);
        }
        let groups = self.groups(cx);
        groups
            .iter()
            .map(|g| (g.label.clone(), g.lines.iter().map(|l| l.says(self, cx)).collect()))
            .collect()
    }
}
