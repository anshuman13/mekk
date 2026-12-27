use serde_json::Value;

use crate::chat::{account, later, names_task, plain_name};
use crate::net::SavedSession;
use crate::protocol::{LiveChat, PendingRequest};
use crate::time::now_ms;

// What a chat says in every list, in the order of what needs you, as `needsState` in `shared/chat/needsYou.ts`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RowState {
    Needs,
    // It only has requests you put off.
    Later,
    Failed,
    Finished,
    Running,
}

impl RowState {
    pub fn name(self) -> &'static str {
        match self {
            RowState::Needs => "needs",
            RowState::Later => "later",
            RowState::Failed => "failed",
            RowState::Finished => "finished",
            RowState::Running => "running",
        }
    }

    // Its name for you.
    pub fn says(self) -> &'static str {
        match self {
            RowState::Needs => "Needs you",
            RowState::Later => "Later",
            RowState::Failed => "Stopped",
            RowState::Finished => "New reply",
            RowState::Running => "Working",
        }
    }
}

pub fn row_state(c: &LiveChat) -> Option<RowState> {
    let run = c.rest.get("run").filter(|r| r.is_object());
    let building = run.is_some_and(|r| r["kind"] == "build" && r["state"] == "running");
    if c.pending > 0 || run.is_some_and(|r| r["needsYou"] == true) {
        Some(RowState::Needs)
    } else if c.later.is_some() {
        Some(RowState::Later)
    } else if c.failed {
        Some(RowState::Failed)
    } else if c.running || c.agents > 0 || c.commands > 0 || building {
        (!c.stalled).then_some(RowState::Running)
    } else {
        // A paused build that does not need you goes on by itself, so it has not finished.
        let paused = run.is_some_and(|r| r["kind"] == "build" && r["state"] == "paused");
        (c.unseen && !paused).then_some(RowState::Finished)
    }
}

// It runs, also when it stalled, or waits on you.
pub fn busy(c: &LiveChat) -> bool {
    c.running
        || matches!(
            row_state(c),
            Some(RowState::Needs | RowState::Later | RowState::Running)
        )
}

// A row's state and whether it is news to you.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Mark {
    pub state: Option<RowState>,
    pub unseen: bool,
}

impl Mark {
    // An open chat's own marks win over the saved ones.
    pub fn of(saved: Option<&SavedSession>, live: Option<&LiveChat>) -> Self {
        if let Some(c) = live {
            return Self {
                state: row_state(c),
                unseen: c.unseen,
            };
        }
        let failed = saved.filter(|s| s.failed).map(|_| RowState::Failed);
        let unseen = saved.is_some_and(|s| s.unseen);
        Self {
            state: failed.or(unseen.then_some(RowState::Finished)),
            unseen,
        }
    }

    // The state while it asks for attention: a failure you have seen keeps its label but does not.
    pub fn calls(self) -> Option<RowState> {
        self.state.filter(|s| *s != RowState::Failed || self.unseen)
    }

    // A turn ended since you looked.
    pub fn news(self) -> bool {
        self.unseen && matches!(self.state, Some(RowState::Failed | RowState::Finished))
    }
}

// What can be done with a chat from its row. The words, their order and when one is off are the same on the phone
// (`sessions/ChatAct.kt`) and in `shared/fixtures/chat-menu.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatAct {
    Rename,
    Pin,
    Unpin,
    Mute,
    Unmute,
    Archive,
}

impl ChatAct {
    pub fn label(self) -> &'static str {
        match self {
            ChatAct::Rename => "Rename",
            ChatAct::Pin => "Pin",
            ChatAct::Unpin => "Unpin",
            ChatAct::Mute => "Mute",
            ChatAct::Unmute => "Unmute",
            ChatAct::Archive => "Archive",
        }
    }

    pub fn works(self, busy: bool, build: bool) -> bool {
        match self {
            ChatAct::Archive => !busy,
            ChatAct::Pin | ChatAct::Unpin => !build,
            _ => true,
        }
    }
}

pub fn chat_menu(pinned: bool, muted: bool) -> [ChatAct; 4] {
    [
        ChatAct::Rename,
        if pinned { ChatAct::Unpin } else { ChatAct::Pin },
        if muted { ChatAct::Unmute } else { ChatAct::Mute },
        ChatAct::Archive,
    ]
}

// One row for the list of what needs you.
#[derive(Debug, Clone, PartialEq)]
pub struct NeedsRow<'a> {
    // The live chat's id, or the session of a closed one.
    pub id: &'a str,
    // The listed session it belongs to, which stays the same when the chat opens or closes.
    pub row: &'a str,
    pub title: &'a str,
    pub cwd: &'a str,
    pub last_active: f64,
    pub mark: Mark,
    pub live: Option<&'a LiveChat>,
}

impl<'a> NeedsRow<'a> {
    pub fn saved(s: &'a SavedSession, live: Option<&'a LiveChat>) -> Self {
        Self {
            id: live.map_or(&s.session_id, |c| &c.id),
            row: &s.session_id,
            title: &s.title,
            cwd: &s.cwd,
            last_active: live.map_or(s.last_modified, |c| c.last_active as f64),
            mark: Mark::of(Some(s), live),
            live,
        }
    }

    // An open chat that is not saved yet.
    pub fn new(row: &'a str, c: &'a LiveChat) -> Self {
        Self {
            id: &c.id,
            row,
            title: &c.title,
            cwd: &c.cwd,
            last_active: c.last_active as f64,
            mark: Mark::of(None, Some(c)),
            live: Some(c),
        }
    }
}

// The longest wait first and what you put off last, the soonest first, then the newest failed and finished ones, then
// running by title, so its rows do not move.
// The same order as `needsYou` in `shared/chat/needsYou.ts`.
pub fn needs_you<'a>(rows: impl Iterator<Item = NeedsRow<'a>>) -> Vec<(NeedsRow<'a>, RowState)> {
    let mut out: Vec<_> = rows.filter_map(|r| r.mark.calls().map(|state| (r, state))).collect();
    out.sort_by(|(a, state), (b, other)| {
        let within = match state {
            RowState::Needs => a.last_active.total_cmp(&b.last_active),
            RowState::Later => a.live.and_then(|c| c.later).cmp(&b.live.and_then(|c| c.later)),
            RowState::Running => a.title.cmp(b.title),
            _ => b.last_active.total_cmp(&a.last_active),
        };
        state.cmp(other).then(within).then_with(|| a.id.cmp(b.id))
    });
    out
}

// How many of them stand on top of the chat list. The rest is behind "All that need you".
pub const NEEDS_ROWS: usize = 3;

// The first rows, and whether there are more behind the link under them.
pub fn short<T>(rows: &[T], limit: usize) -> (&[T], bool) {
    (&rows[..rows.len().min(limit)], rows.len() > limit)
}

// The chat the line above the box names after the last answer in `here`: the first other one that waits. None while
// `here` itself still waits. As `nextWaiting` in `shared/chat/needsYou.ts`.
pub fn next_waiting<'a>(chats: &'a [LiveChat], here: &str) -> Option<&'a LiveChat> {
    let rows = needs_you(chats.iter().map(|c| NeedsRow::new(&c.id, c)));
    let mut waits = rows.into_iter().filter(|(_, state)| *state == RowState::Needs);
    let first = waits.next()?.0;
    let here_waits = first.id == here || waits.any(|(r, _)| r.id == here);
    first.live.filter(|_| !here_waits)
}

// The chat to open next: the first in `order` that this walk, `seen`, has not opened. After the last one it starts again,
// with another chat than the one just opened when there is one.
pub fn next_need<'a>(order: &[&'a str], seen: &mut Vec<String>) -> Option<&'a str> {
    let fresh = order.iter().find(|id| !seen.iter().any(|s| s == *id));
    let next = fresh.or_else(|| {
        let last = seen.pop();
        seen.clear();
        let other = order.iter().find(|id| Some(**id) != last.as_deref());
        other.or(order.first())
    })?;
    seen.push((*next).to_owned());
    Some(next)
}

// The second line of a chat's row, which only one that runs or waits on you has: what it is on, what it asks or when it
// asks again.
pub fn doing(c: &LiveChat, state: Option<RowState>) -> Option<String> {
    let line = match state? {
        RowState::Running => work_lines(c).join(" · "),
        RowState::Needs => {
            let question = match &c.request {
                Some(PendingRequest::Question { questions, .. }) => questions.first().map(|q| q.question.as_str()),
                _ => None,
            };
            let why = c.rest.get("run").and_then(|r| r["why"].as_str());
            let said = [question, c.ask.as_deref(), why].into_iter().flatten();
            let mut lines = said.filter_map(|t| t.lines().map(str::trim).find(|l| !l.is_empty()));
            lines.next().unwrap_or("Needs you").to_owned()
        }
        RowState::Later => later::row(c.later?, now_ms()),
        RowState::Failed | RowState::Finished => return None,
    };
    (!line.is_empty()).then_some(line)
}

// What a chat that rests waits for with its account.
pub fn waits(c: &LiveChat) -> Option<String> {
    let rests = !matches!(
        row_state(c),
        Some(RowState::Needs | RowState::Later | RowState::Running)
    );
    c.waits.as_ref().filter(|_| rests).map(|w| account::listed(w, now_ms()))
}

// What a busy chat is on: a build's "7 of 18 done", then its running agents, or its status without any.
fn work_lines(c: &LiveChat) -> Vec<String> {
    const SHOWN: usize = 5;
    let agents = c.rest.get("agentList").and_then(Value::as_array);
    let mut names: Vec<String> = agents
        .into_iter()
        .flatten()
        .filter_map(|a| a["description"].as_str())
        .filter(|d| !d.is_empty())
        .map(|d| if names_task(d, None) { plain_name(d) } else { d })
        .map(str::to_owned)
        .collect();
    let more = names.len().saturating_sub(SHOWN);
    names.truncate(SHOWN);
    if more > 0 {
        names.push(format!("{more} more"));
    }
    if names.is_empty() && !c.status.is_empty() {
        names.push(c.status.clone());
    }
    let progress = c.rest.get("run").and_then(|r| r["progress"].as_str());
    progress.map(|p| format!("{p} done")).into_iter().chain(names).collect()
}

// The chat Up (-1) or Down (1) from `current`; from none Down takes the first and Up the last, the ends stay put.
pub fn step<'a>(ids: &[&'a str], current: Option<&str>, delta: i32) -> Option<&'a str> {
    let last = ids.len().checked_sub(1)?;
    let i = match current.and_then(|c| ids.iter().position(|id| *id == c)) {
        Some(i) if delta < 0 => i.saturating_sub(1),
        Some(i) => (i + 1).min(last),
        None if delta < 0 => last,
        None => 0,
    };
    Some(ids[i])
}
