// What needs you now, in its order, and what was put off.
use std::collections::HashSet;

use gpui_kit::*;
use hubstore::sync::{Row, text};

use super::super::Home;
use super::super::after::{After, after};
use super::super::first::{Kind, Need, Waiting, focus_of, made_at, order, row_comes_up};
use super::super::others;
use super::super::same::{SameRows, same_rows};
use super::super::send::draft_of;
use super::super::today::Today;
use super::super::trouble::CALENDAR;
use crate::hub::Full;
use crate::hub::rows::{asked, deleted, key};
use crate::hub::setup::rules::{Kind as Does, SetupRow};
use crate::hub::tasks::old;
use crate::hub::tasks::rules::maybe_done;
use crate::time::{at_time, clock, day_start, now_ms};

// The morning brief, until you start the day.
pub const BRIEF: &str = "brief";

// Something a person asked for in Slack or mail. A date moves it to its day, as with any other task.
pub fn is_ask(r: &Row) -> bool {
    matches!(text(r, "status"), "open" | "suggested") && at_time(r.get("at")).is_none() && asked(r)
}

pub(in crate::hub::home) fn need_of(r: &Row) -> Option<Need> {
    // One that kept sliding has its own question.
    if deleted(r) || old::waits(r) {
        return None;
    }
    let kind = if is_ask(r) {
        // Someone else does it.
        if text(r, "status") == "open" && !text(r, "assignee").is_empty() {
            return None;
        }
        if draft_of(r).is_some() {
            Kind::Drafted
        } else {
            Kind::Ask
        }
    } else if text(r, "status") == "suggested" {
        Kind::Confirm
    } else {
        return None;
    };
    Some(Need {
        key: format!("task:{}", key(r)),
        kind,
        at: made_at(r),
        by: focus_of(r).and_then(|f| f.by),
        brief: None,
        follows: None,
    })
}

pub fn plain(key: String, kind: Kind, at: i64) -> Need {
    Need {
        key,
        kind,
        at,
        by: None,
        brief: None,
        follows: None,
    }
}

// It waits in Needs you and came from Slack.
pub fn is_slack_ask(r: &Row) -> bool {
    text(r, "source") == "slack" && need_of(r).is_some() && row_comes_up(r, now_ms()).is_none()
}

// Why a task that is open may be done.
pub(in crate::hub::home) fn unsure(r: &Row) -> Option<String> {
    let open = !deleted(r) && matches!(text(r, "status"), "open" | "suggested");
    let proof = open.then(|| maybe_done(text(r, "tags"), text(r, "text")))??;
    Some(proof.reason)
}

// What needs you among the tasks. The people of `same` are one card, and who asks for more comes right after it.
fn task_needs(items: &[Row], gone: &HashSet<String>, same: &[SameRows], listed: &HashSet<String>) -> Vec<Need> {
    let ours = |list: &[Row], r: &Row| list.iter().any(|x| key(x) == key(r));
    let mut out: Vec<Need> = Vec::new();
    for r in items {
        let k = key(r);
        if old::waits(r) || gone.contains(&k) || listed.contains(&k) || same.iter().any(|g| ours(&g.send, r)) {
            continue;
        }
        let maybe = || unsure(r).map(|_| plain(format!("task:{k}"), Kind::Unsure, made_at(r)));
        let Some(mut need) = need_of(r).or_else(maybe) else {
            continue;
        };
        need.follows = same.iter().find(|g| ours(&g.more, r)).map(|g| g.group.key());
        out.push(need);
    }
    out.extend(same.iter().map(|g| Need {
        by: g.by(),
        ..plain(g.group.key(), Kind::Drafted, g.at())
    }));
    let slid = old::waiting(items);
    out.extend(
        slid.iter()
            .map(|r| plain(format!("task:{}", key(r)), Kind::Old, made_at(r))),
    );
    out
}

// A part that broke, or the sign-in no chat starts without. One that was never set up can wait.
pub fn is_fault(r: &SetupRow) -> bool {
    r.state != "missing" || r.action.as_ref().is_some_and(|a| a.kind == Does::SignIn)
}

pub(super) fn full_head(f: &Full) -> String {
    let who = match f.accounts {
        1 => "Your account is",
        2 => "Both accounts are",
        _ => "All accounts are",
    };
    format!("{who} full until {}", clock(f.until))
}

// "The work calendar does not sync: no answer" is what is wrong and why.
pub fn fault_words(r: &SetupRow, checked: Option<i64>) -> (String, String) {
    let (head, why) = r.text.split_once(": ").unwrap_or((&r.text, ""));
    let at = checked.filter(|_| r.id.starts_with(CALENDAR));
    let line = at.map(|at| {
        format!(
            "Meetings are as they were at {}. New ones are missing until then.",
            clock(at)
        )
    });
    (head.to_owned(), line.unwrap_or_else(|| crate::format::capital(why)))
}

// The keys of what waits, and of what was put off with the time it comes back.
pub type Listed = (Vec<String>, Vec<(String, i64)>);

impl Home {
    // What waits, and until when each that was put off stays away. None until it is known.
    pub(in crate::hub::home) fn waiting(&self, t: &Today, cx: &App) -> Option<(Waiting, Vec<(String, i64)>)> {
        let (hub, now) = (self.hub.read(cx), now_ms());
        let setup = self.setup.read(cx);
        let brief = Self::brief_lines(t);
        let known = !hub.reading()
            && setup.known
            && self.needs.read(cx).calls().is_some()
            && !(self.others.unread() && brief.iter().any(others::asks_for));
        if hub.unsynced.is_none() && !known {
            return None;
        }
        let (faults, missing): (Vec<_>, Vec<_>) = setup.rows().iter().partition(|r| is_fault(r));
        let items = hub.rows("items");
        let over = after(hub.rows("meetings"), items, now);
        let mut away = self.kept.away.clone();
        away.extend(self.kept.over.clone());
        // An action of a meeting is on the meeting's card, until you are done with that.
        let shown = over.iter().filter(|a| away.get(&a.key()).is_none_or(|t| *t <= now));
        let listed = shown.flat_map(After::to_add).map(|r| key(&r)).collect();
        let (gone, same) = (self.leaving(), same_rows(items, &self.leaving(), now));
        let mut needs = task_needs(items, &gone, &same, &listed);
        needs.extend(over.iter().map(|a| plain(a.key(), Kind::After, a.ended())));
        let mut later: Vec<(String, i64)> = Vec::new();
        for r in items {
            let k = format!("task:{}", key(r));
            let off = at_time(r.get("snoozed_until")).filter(|t| *t > now);
            let held = if need_of(r).is_some() {
                row_comes_up(r, now)
            } else {
                off
            };
            away.extend(held.map(|at| (k.clone(), at)));
            later.extend(off.map(|at| (k, at)));
        }
        // A group comes up with the first of its requests.
        away.extend(same.iter().filter_map(|g| {
            let until = g.send.iter().map(|r| row_comes_up(r, now).unwrap_or(0)).min()?;
            Some((g.group.key(), until))
        }));
        let calls = self.needs.read(cx).calls().into_iter().flatten();
        needs.extend(calls.map(|c| plain(format!("chat:{}", c.row), Kind::Chat, c.at)));
        needs.extend(missing.iter().map(|r| plain(r.id.clone(), Kind::Setup, 0)));
        self.by_brief(&mut needs, t, cx);
        let connections: Vec<String> = faults.iter().map(|r| r.id.clone()).collect();
        later.extend(self.kept.away.iter().map(|(k, at)| (k.clone(), *at)));
        later.retain(|(k, at)| *at > now && (needs.iter().any(|n| n.key == *k) || connections.contains(k)));
        later.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
        let waiting = Waiting {
            full: hub.full(now).is_some(),
            connections,
            needs,
            away,
        };
        Some((waiting, later))
    }

    // The keys of what needs you, the first one on top, and of what comes back later. None until it is known.
    pub(in crate::hub::home) fn listed(&self, t: &Today, cx: &App) -> Option<Listed> {
        let now = now_ms();
        let (waiting, mut later) = self.waiting(t, cx)?;
        let mut keys = order(&waiting, now);
        // What goes out now is over, unless it fails.
        keys.retain(|k| !self.is_going(k));
        if self.kept.started != day_start(now) && self.has_brief(t) {
            keys.insert(0, BRIEF.into());
        }
        let shows = |k: &String| Self::side_of(k).is_none_or(|p| self.inbox.side.takes(&p));
        keys.retain(&shows);
        later.retain(|(k, _)| shows(k));
        Some((keys, later))
    }

    // How many things wait, beside Needs you in the list of the window.
    pub fn count(&self, cx: &App) -> usize {
        self.listed(&self.now(cx), cx).map_or(0, |(keys, _)| keys.len())
    }

    // Work or personal. A session and a sign-in belong to neither.
    fn side_of(k: &str) -> Option<String> {
        let k = k.strip_prefix("task:").or_else(|| k.strip_prefix("after:"))?;
        k.split_once(':').map(|(profile, _)| profile.to_owned())
    }
}
