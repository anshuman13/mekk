// The words of one thing that needs you: its row in the list and the head of its page.
use gpui_kit::*;
use hubstore::sync::{Row, num, text};

use super::super::Home;
use super::super::after::after;
use super::super::first::{FULL, focus_of, made_at, sentence};
use super::super::same::same_rows;
use super::super::send::draft_of;
use super::super::today::{Today, span_of};
use super::super::trouble::CALENDAR;
use super::needs::{BRIEF, fault_words, full_head, is_ask, unsure};
use crate::format::{capital, count_word, plural};
use crate::hub::meetings::rules::list_of;
use crate::hub::rows::{asked, key, meeting_title, person, who};
use crate::hub::setup::rules::SetupRow;
use crate::hub::tasks::from::read_note;
use crate::hub::tasks::moves::date;
use crate::hub::tasks::old;
use crate::hub::tasks::parts::{note_of, task_title};
use crate::hub::tasks::rules::task_origin;
use crate::needs::Call;
use crate::sidebar::ago;
use crate::time::{clock, now_ms, stamp};

pub use crate::hub::pebble::MORDIN;
pub const READY: &str = ", a reply is ready";
// The same as in shared/chat/waitingWords.ts.
const READ_IT: &str = "Read it before it starts.";

#[derive(Debug, Clone, Default)]
pub struct Card {
    pub key: String,
    // Of what kind it is, at the head of its page, on the face in the list and at the end of its row.
    pub icon: &'static str,
    pub mark: Option<&'static str>,
    // It is broken, which its icon says in colour.
    pub bad: bool,
    // Where it comes from, at the head of its page.
    pub path: String,
    // Whose face it has, and what stands after the name.
    pub who: String,
    pub by: Vec<String>,
    pub title: String,
    // The second line of its row.
    pub line: String,
    // What it says, and why it matters now.
    pub said: String,
    pub why: String,
    // The end of its row.
    pub when: String,
}

// "4m", "3h" or "2d".
fn age(at: i64) -> String {
    if at <= 0 {
        return String::new();
    }
    ago((now_ms() - at) as f64)
}

// Where they wrote: "#shop", "Direct message" or "Mail".
fn place_of(r: &Row) -> String {
    match text(r, "people").split_once(" · ").map_or("", |p| p.1).trim() {
        "DM" => "Direct message".into(),
        "" if text(r, "source") == "slack" => "Slack".into(),
        "" => "Mail".into(),
        place => place.to_owned(),
    }
}

fn app_of(r: &Row) -> &'static str {
    if text(r, "source") == "slack" {
        "Slack"
    } else {
        "a mail"
    }
}

// What the task says without its steps and with its links by name.
fn said_of(r: &Row) -> String {
    read_note(&note_of(text(r, "text"))).0.trim().to_owned()
}

fn chat_card(c: &Call) -> Card {
    let does = if c.question {
        "asks a question"
    } else if c.plan {
        "has a plan"
    } else {
        "waits for you"
    };
    Card {
        icon: "comment",
        mark: Some("mark-question"),
        path: c.project.clone(),
        who: c.project.clone(),
        by: vec![age(c.at)],
        title: c.title.clone(),
        line: format!("{} {does}", c.project),
        said: if c.plan { READ_IT.into() } else { c.text.clone() },
        when: age(c.at),
        ..Card::default()
    }
}

fn setup_card(r: &SetupRow, checked: Option<i64>) -> Card {
    let (title, said) = fault_words(r, checked);
    let calendar = r.id.starts_with(CALENDAR);
    let signed_out = if title.contains("sign in") {
        "Signed out".to_owned()
    } else {
        String::new()
    };
    let name = if calendar { "Calendar".to_owned() } else { title.clone() };
    Card {
        icon: if calendar { "calendar" } else { "plug" },
        bad: true,
        path: name.clone(),
        who: name,
        line: if said.is_empty() { signed_out } else { said.clone() },
        title,
        said,
        ..Card::default()
    }
}

fn old_card(r: &Row, now: i64) -> Card {
    let since = old::since(r);
    let first = date(since, old::read_on(since, now));
    let moves = usize::try_from(num(r, "rolls")).unwrap_or(0);
    let moved = format!(
        "moved {} times",
        if moves < 10 {
            count_word(moves)
        } else {
            moves.to_string()
        }
    );
    Card {
        icon: "pass",
        path: task_title(r),
        who: MORDIN.into(),
        by: vec![format!("First due {first}, {moved}")],
        title: task_title(r),
        line: format!("{}, first due {first}", capital(&moved)),
        said: format!("{}\n\nDo you still want to do it?", said_of(r))
            .trim()
            .to_owned(),
        when: age(made_at(r)),
        ..Card::default()
    }
}

fn ask_card(r: &Row) -> Card {
    let focus = focus_of(r).filter(|f| f.ask.is_some());
    let said = said_of(r);
    let title = focus
        .as_ref()
        .and_then(|f| f.ask.clone())
        .unwrap_or_else(|| task_title(r));
    let ready = draft_of(r).map_or("", |_| READY);
    let place = place_of(r);
    let app = app_of(r);
    Card {
        icon: if app == "Slack" { "comment" } else { "mail" },
        path: if place.starts_with('#') {
            format!("{} in {place}", person(r))
        } else {
            format!("{} in {app}", person(r))
        },
        who: person(r).to_owned(),
        by: vec![place, stamp(made_at(r), now_ms())],
        title,
        line: format!("{} asks in {app}{ready}", who(r)),
        why: focus.and_then(|f| f.why).map(|w| sentence(&w)).unwrap_or_default(),
        said,
        when: age(made_at(r)),
        ..Card::default()
    }
}

impl Home {
    fn meeting_of(&self, r: &Row, cx: &App) -> String {
        let meeting = Some(text(r, "meeting_id")).filter(|m| !m.is_empty());
        let meeting = meeting.map(|m| format!("{}:{m}", text(r, "profile")));
        let meetings = self.hub.read(cx).rows("meetings");
        let titles = |k: &str| meetings.iter().find(|m| key(m) == k).map(meeting_title);
        task_origin(
            meeting.as_deref(),
            text(r, "source"),
            text(r, "people"),
            &task_title(r),
            titles,
        )
    }

    fn found_card(&self, r: &Row, cx: &App) -> Card {
        if asked(r) {
            let card = ask_card(r);
            let place = place_of(r);
            let place = if place.starts_with('#') {
                place
            } else {
                app_of(r).into()
            };
            return Card {
                icon: "comment",
                mark: Some("pass"),
                title: task_title(r),
                line: format!("{} asked in {place}, is it yours?", who(r)),
                ..card
            };
        }
        let from = self.meeting_of(r, cx);
        let from = if from.is_empty() {
            "Mordin found it".into()
        } else {
            from
        };
        Card {
            icon: "pass",
            path: from.clone(),
            who: MORDIN.into(),
            by: vec![from.clone(), stamp(made_at(r), now_ms())],
            title: task_title(r),
            line: format!("{from}, is it yours?"),
            said: said_of(r),
            when: age(made_at(r)),
            ..Card::default()
        }
    }

    fn after_card(&self, k: &str, now: i64, cx: &App) -> Option<Card> {
        let hub = self.hub.read(cx);
        let a = after(hub.rows("meetings"), hub.rows("items"), now)
            .into_iter()
            .find(|a| a.key() == k)?;
        let decided = list_of(text(&a.meeting, "decisions"));
        let decided: Vec<String> = decided.iter().map(|d| sentence(d)).collect();
        let n = a.to_add().len();
        Some(Card {
            icon: "calendar",
            path: meeting_title(&a.meeting),
            who: meeting_title(&a.meeting),
            by: vec![stamp(span_of(&a.meeting).0, now)],
            title: meeting_title(&a.meeting),
            line: match n {
                0 => "See what was decided".into(),
                n => format!("{} from the meeting", plural(n, "task")),
            },
            said: decided.join(" "),
            when: age(a.ended()),
            ..Card::default()
        })
    }

    fn brief_card(&self, t: &Today, cx: &App) -> Card {
        let n = self.brief_left(t, cx).len();
        let at = t.briefs.iter().map(|b| num(b, "to_at")).max().unwrap_or(0);
        let at = if at > 0 { clock(at) } else { String::new() };
        Card {
            icon: "book",
            path: "Your morning".into(),
            who: MORDIN.into(),
            by: vec![at.clone()],
            title: "Your morning".into(),
            line: if n == 0 {
                "Nothing waits for you".into()
            } else {
                format!("{} for today", plural(n, "thing"))
            },
            said: self.brief_says(t, cx),
            when: at,
            ..Card::default()
        }
    }

    // When a calendar or another source was last read.
    pub(in crate::hub::home) fn checked(&self, r: &SetupRow, cx: &App) -> Option<i64> {
        let scan = r.id.strip_prefix("scan:")?;
        let scans = &self.hub.read(cx).scans;
        scans.iter().find(|s| s["scan"] == scan)?["ok"].as_i64()
    }

    pub(super) fn call(&self, k: &str, cx: &App) -> Option<Call> {
        let row = k.strip_prefix("chat:")?;
        let mut calls = self.needs.read(cx).calls().into_iter().flatten();
        calls.find(|c| c.row == row).cloned()
    }

    pub(in crate::hub::home) fn item(&self, k: &str, cx: &App) -> Option<Row> {
        let k = k.strip_prefix("task:")?;
        self.hub.read(cx).rows("items").iter().find(|r| key(r) == k).cloned()
    }

    pub(in crate::hub::home) fn card(&self, k: &str, t: &Today, cx: &App) -> Option<Card> {
        let now = now_ms();
        let card = if k == BRIEF {
            self.brief_card(t, cx)
        } else if k == FULL {
            let line = "Slack, meetings and routines wait. They go on by themselves then.";
            Card {
                icon: "history",
                path: "Accounts".into(),
                who: MORDIN.into(),
                title: full_head(self.hub.read(cx).full(now)?),
                line: "Slack, meetings and routines wait".into(),
                said: line.into(),
                ..Card::default()
            }
        } else if let Some(c) = self.call(k, cx) {
            chat_card(&c)
        } else if let Some(r) = self.setup.read(cx).rows().iter().find(|r| r.id == k) {
            setup_card(r, self.checked(r, cx))
        } else if let Some(card) = self.other_card(k, cx) {
            card
        } else if let Some(b) = self.batch_of(k) {
            Card {
                icon: "comment",
                path: b.same.name.clone(),
                who: MORDIN.into(),
                title: b.same.ask.clone(),
                line: "Not everybody got the reply".into(),
                ..Card::default()
            }
        } else if k.starts_with("same:") {
            let all = same_rows(self.hub.read(cx).rows("items"), &self.leaving(), now);
            let g = all.into_iter().find(|g| g.group.key() == k)?;
            let count = format!("{} people ask the same", g.group.count());
            Card {
                icon: "comment",
                path: g.group.same.name.clone(),
                who: g.send.first().map(|r| person(r).to_owned()).unwrap_or_default(),
                by: vec![g.group.people()],
                title: g.group.same.ask.clone(),
                line: count,
                why: g.why().map(|w| sentence(&w)).unwrap_or_default(),
                when: age(g.at()),
                ..Card::default()
            }
        } else if k.starts_with("after:") {
            self.after_card(k, now, cx)?
        } else {
            let r = self.item(k, cx)?;
            if old::waits(&r) {
                old_card(&r, now)
            } else if let Some(why) = unsure(&r) {
                let why = if why.is_empty() { why } else { sentence(&why) };
                Card {
                    icon: "pass",
                    path: task_title(&r),
                    who: MORDIN.into(),
                    title: task_title(&r),
                    line: "Is this done?".into(),
                    said: format!("Is this done? {why}").trim().to_owned(),
                    when: age(made_at(&r)),
                    ..Card::default()
                }
            } else if is_ask(&r) && text(&r, "status") != "suggested" || draft_of(&r).is_some() {
                ask_card(&r)
            } else {
                self.found_card(&r, cx)
            }
        };
        Some(Card {
            key: k.to_owned(),
            ..card
        })
    }
}

pub(in crate::hub::home) fn chat_like(title: String, from: &str, line: String, said: String, at: i64) -> Card {
    Card {
        icon: "comment",
        mark: Some("mark-question"),
        path: from.to_owned(),
        who: from.to_owned(),
        title,
        line,
        said,
        when: age(at),
        ..Card::default()
    }
}
