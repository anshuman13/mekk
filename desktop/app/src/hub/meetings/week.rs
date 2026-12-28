// The Week tab of the Meetings page: a report of one week to read or send. What is still open, each task once with why it
// stands there, what its meetings decided and what got done.
use std::collections::HashMap;
use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::*;
use hubstore::sync::{Row, num, text};

use super::Meetings;
use super::inbox::{Mail, Waiting, is_open, made_at, nudge_text, unanswered, waiting};
use super::load::monday;
use super::rules::{DAY, first_name, starts};
use super::tabs::{Group, Line, Mark};
use crate::format::{capital, plural};
use crate::hub::home::OpenTask;
use crate::hub::look;
use crate::hub::memo::Memo;
use crate::hub::rows::{key, live, meeting_title, status_time};
use crate::hub::tasks::parts::task_title;
use crate::theme::menu::{self, Entry};
use crate::theme::{Theme, kit, tokens};
use crate::time::{at_time, day_long, day_start, day_word, local, now_ms};

const STUCK_ROLLS: i64 = 3;
const STUCK_DAYS: i64 = 30;

const DONE: &str = "Done";
const DECIDED: &str = "Decided";
const OPEN: &str = "Still open";

// Why something is still open, in the order of the list. The first that fits is the one that shows.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Why {
    // How long a person has not answered, counted down so that the longest comes first, and who.
    Waits(std::cmp::Reverse<i64>, String),
    // When it was due.
    Slipped(i64),
    // The meeting it comes from.
    From(String),
    // How often it was moved.
    Moved(std::cmp::Reverse<i64>),
    // How many days ago it was made.
    Old(std::cmp::Reverse<i64>),
}

fn days(n: i64) -> String {
    plural(usize::try_from(n).unwrap_or(0), "day")
}

impl Why {
    pub fn text(&self) -> String {
        match self {
            Self::Waits(n, who) if n.0 == 0 => format!("You wait for {}", first_name(who)),
            Self::Waits(n, who) => {
                let since = crate::time::day(now_ms() - n.0 * DAY, now_ms());
                format!("You wait for {} since {since}", first_name(who))
            }
            Self::Slipped(due) => format!("Late since {}", day_word(*due, now_ms())),
            Self::From(meeting) => format!("From {meeting}"),
            Self::Moved(n) => format!("Moved {} times", n.0),
            Self::Old(n) => format!("Open for {}", days(n.0)),
        }
    }
}

pub struct Left {
    pub key: String,
    pub title: String,
    pub why: Why,
    // None is sent mail without an answer.
    pub task: Option<Row>,
    url: String,
    nudge: Option<String>,
    // Mail of work.
    work: bool,
}

pub struct Week {
    pub start: i64,
    end: i64,
    pub done: Vec<Row>,
    pub open: Vec<Rc<Left>>,
}

fn left(w: Waiting) -> Left {
    Left {
        key: w
            .task
            .as_ref()
            .map_or_else(|| format!("mail:{}:{}", w.name, w.title), key),
        title: capital(&w.title),
        nudge: Some(nudge_text(&w)),
        why: Why::Waits(std::cmp::Reverse(w.days), w.name),
        work: w.work,
        task: w.task,
        url: w.url,
    }
}

// The week that began so many weeks ago. What is stuck or waits on someone is of today, so only the running week has it.
pub fn week(meetings: &[Row], items: &[Row], mail: &[Mail], now: i64, back: i64) -> Week {
    let (start, end) = (monday(now, back), monday(now, back - 1));
    let inside = |t: i64| t >= start && t < end;
    let held: HashMap<String, String> = live(meetings)
        .filter(|m| starts(m).is_some_and(|s| inside(s) && s <= now))
        .map(|m| (key(m), meeting_title(m)))
        .collect();
    let mut done: Vec<Row> = items
        .iter()
        .filter(|r| num(r, "deleted") == 0 && text(r, "status") == "done" && inside(status_time(r)))
        .cloned()
        .collect();
    done.sort_by_key(|r| std::cmp::Reverse(status_time(r)));

    // Tasks that wait are met again below, so they are looked up there; mail is no task.
    let mut asked: HashMap<String, Waiting> = HashMap::new();
    let mut open: Vec<Left> = Vec::new();
    for w in waiting(items, mail, now) {
        match w.task.as_ref().map(key) {
            Some(k) => {
                asked.insert(k, w);
            }
            None if back == 0 => open.push(left(w)),
            None => {}
        }
    }
    let slipped = |r: &Row| {
        let (at, from) = (at_time(r.get("at")), at_time(r.get("rolled_from")));
        let due = from.or(at).filter(|due| inside(*due))?;
        (from.is_some() || due < day_start(now)).then_some(due)
    };
    for r in items.iter().filter(|r| is_open(r)) {
        let of = held.get(&format!("{}:{}", text(r, "profile"), text(r, "meeting_id")));
        let (rolls, age) = (num(r, "rolls"), (now - made_at(r)) / DAY);
        let of_week = slipped(r)
            .map(Why::Slipped)
            .or_else(|| of.map(|title| Why::From(title.clone())));
        let k = key(r);
        if (of_week.is_some() || back == 0)
            && let Some(w) = asked.remove(&k)
        {
            open.push(left(w));
            continue;
        }
        let today = if back > 0 {
            None
        } else if rolls >= STUCK_ROLLS {
            Some(Why::Moved(std::cmp::Reverse(rolls)))
        } else {
            (age > STUCK_DAYS).then_some(Why::Old(std::cmp::Reverse(age)))
        };
        if let Some(why) = of_week.or(today) {
            open.push(Left {
                key: k,
                title: task_title(r),
                why,
                task: Some(r.clone()),
                url: String::new(),
                nudge: None,
                work: false,
            });
        }
    }
    open.sort_by(|a, b| a.why.cmp(&b.why).then_with(|| a.title.cmp(&b.title)));
    Week {
        start,
        end,
        done,
        open: open.into_iter().map(Rc::new).collect(),
    }
}

fn of_work(r: &Row) -> bool {
    text(r, "profile") == "work"
}

// The report as it stands on the page, with the tasks of work only. `decided` has the decisions by meeting title.
fn markdown(label: &str, w: &Week, decided: &[(String, Vec<String>)]) -> String {
    let mut out = vec![format!("# {label}")];
    let list = |rows: Vec<String>| rows.iter().map(|r| format!("- {r}")).collect::<Vec<_>>().join("\n");
    let done: Vec<String> = w.done.iter().filter(|r| of_work(r)).map(task_title).collect();
    if !done.is_empty() {
        out.push(format!("## {DONE}"));
        out.push(list(done));
    }
    if !decided.is_empty() {
        out.push(format!("## {DECIDED}"));
        for (meeting, said) in decided {
            out.push(format!("### {meeting}"));
            out.push(list(said.clone()));
        }
    }
    let open = w.open.iter().filter(|o| o.task.as_ref().map_or(o.work, of_work));
    let open: Vec<String> = open.map(|o| format!("{} ({})", o.title, o.why.text())).collect();
    if !open.is_empty() {
        out.push(format!("## {OPEN}"));
        out.push(list(open));
    }
    out.join("\n\n") + "\n"
}

#[derive(Default)]
pub struct WeekView {
    // How many weeks before the running one.
    pub back: i64,
    memo: Memo<((u64, i64), i64), Week>,
}

// "21 to 27 December", or "28 December to 3 January".
fn week_dates(w: &Week, now: i64) -> String {
    let last = w.end - 1;
    let from = if local(w.start).month() == local(last).month() {
        local(w.start).day().to_string()
    } else {
        day_long(w.start, now)
    };
    format!("{from} to {}", day_long(last, now))
}

impl Meetings {
    fn week_of(&self, cx: &App) -> Rc<Week> {
        let hub = self.hub.read(cx);
        let back = self.week.back;
        self.week.memo.get((hub.stamp(), back), || {
            let mail = unanswered(hub.rows("briefs"));
            week(hub.rows("meetings"), hub.rows("items"), &mail, now_ms(), back)
        })
    }

    pub(super) fn week_groups(&self, cx: &App) -> Vec<Group> {
        let (w, log) = (self.week_of(cx), self.log(cx));
        let decided = log.within(w.start, w.end.min(now_ms())).into_iter();
        let decided = decided.flat_map(|i| (0..log.groups[i].said.len()).map(move |j| Line::Said(i, j)));
        let label = if self.week.back == 0 {
            OPEN
        } else {
            "Open when the week ended"
        };
        [
            Group::new(label, Mark::Going, w.open.iter().cloned().map(Line::Left).collect()),
            Group::new(DECIDED, Mark::Check, decided.collect()),
            Group::new(DONE, Mark::Done, w.done.iter().cloned().map(Line::Done).collect()),
        ]
        .into_iter()
        .filter(|g| !g.lines.is_empty())
        .collect()
    }

    pub(super) fn open_left(&mut self, o: &Left, cx: &mut Context<Self>) {
        match &o.task {
            Some(r) => cx.emit(OpenTask(r.clone())),
            None if o.url.starts_with("https://") => cx.open_url(&o.url),
            None => {}
        }
    }

    pub(super) fn step_week(&mut self, by: i64, cx: &mut Context<Self>) {
        self.week.back = (self.week.back + by).max(0);
        self.cursor = None;
        self.list.top();
        cx.notify();
    }

    // Only what is of work, as it goes to others.
    pub(super) fn copy_week(&mut self, cx: &mut Context<Self>) {
        let (w, log) = (self.week_of(cx), self.log(cx));
        let decided: Vec<(String, Vec<String>)> = log
            .within(w.start, w.end.min(now_ms()))
            .into_iter()
            .map(|i| &log.groups[i])
            .filter(|g| of_work(&g.meeting))
            .map(|g| (g.title.clone(), g.said.iter().map(|s| s.text.clone()).collect()))
            .collect();
        let label = format!("Week of {}", crate::time::day(w.start, now_ms()));
        self.copy(markdown(&label, &w, &decided), "Work part of the week", cx);
    }

    // The way to other weeks, and which one it is.
    pub(super) fn week_top(&self, cx: &mut Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        let before = look::quiet("week-earlier", "chevron-left", "The week before", cx, |p, _, cx| {
            p.step_week(1, cx);
        });
        let after = if self.week.back > 0 {
            look::quiet("week-later", "chevron-right", "The week after", cx, |p, _, cx| {
                p.step_week(-1, cx);
            })
        } else {
            kit::icon_button_off("week-later", "The week after", "chevron-right", &c).into_any_element()
        };
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(tokens::SPACE_2)
            .h(tokens::H_HEADER)
            .px(tokens::SPACE_12)
            .text_size(tokens::TEXT_SMALL)
            .child(before)
            .child(after)
            .child(
                div()
                    .pl(tokens::SPACE_6)
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(c.fg_strong)
                    .child(week_dates(&self.week_of(cx), now_ms())),
            )
            .into_any_element()
    }

    pub(super) fn done_el(&self, r: &Row, cx: &mut Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        let k = format!("done:{}", key(r));
        let row = self
            .row_of(&k, cx)
            .child(self.done_check(&k, r, &c, cx))
            .child(look::name(task_title(r), &c))
            .child(look::fact(crate::time::day(status_time(r), now_ms()), c.fg_muted));
        menu::on_right_click(&k, row, self.task_menu(r, cx))
    }

    pub(super) fn left_el(&self, o: &Left, cx: &mut Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        let k = format!("open:{}", o.key);
        let mut entries: Vec<Entry> = Vec::new();
        if let Some(nudge) = o.nudge.clone() {
            let copy = move |p: &mut Self, _: &mut Window, cx: &mut Context<Self>| {
                p.copy(nudge.clone(), "Reminder", cx);
            };
            entries.push(self.entry("Copy a friendly reminder", "copy", copy, cx));
        }
        if let Some(r) = &o.task {
            entries.extend(self.task_menu(r, cx).iter().cloned());
        }
        let lead = match &o.task {
            Some(r) => self.done_check(&k, r, &c, cx).into_any_element(),
            None => kit::icon("mail", tokens::ICON_ROW, c.fg_muted).into_any_element(),
        };
        let face = match &o.why {
            Why::Waits(_, who) => Some(look::face(who)),
            _ => None,
        };
        let tone = if matches!(o.why, Why::Slipped(_)) {
            c.err
        } else {
            c.fg_muted
        };
        let row = self
            .row_of(&k, cx)
            .child(lead)
            .child(look::name(o.title.clone(), &c))
            .child(look::fact(o.why.text(), tone))
            .children(face);
        menu::on_right_click(&k, row, Rc::new(entries))
    }
}
