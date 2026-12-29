// Folds the steps of a turn to one line in words. An older turn is its prompt, one fold and its reply; the newest turn
// keeps its text in place and folds each run of steps between. The phone's `WorkFold.kt` runs the same cases
// (`shared/fixtures/work-fold.json`, the words in `timeline-rows.json`).
use std::collections::HashSet;
use std::hash::{DefaultHasher, Hash, Hasher};

use super::rows::{EXPLAIN_TOOL, Kind, LOOK_TOOL, OPEN_TOOL, Row};
use crate::chat::running::rules::time;
use crate::protocol::{ChatEvent, Sending};

// One fold's line. `open` lists its rows under it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fold {
    pub words: String,
    pub failed: usize,
    // How long an older turn took; the newest turn has none.
    pub ms: i64,
    // The tasks the turn finished, on its last fold.
    pub done: Vec<String>,
    pub open: bool,
    // The keys of the rows it stands for.
    pub hidden: Vec<String>,
}

// Tools whose steps have a card on the phone: one after the reply does not make it a note.
const CARD_TOOLS: [&str; 5] = [
    EXPLAIN_TOOL,
    LOOK_TOOL,
    "mcp__mekk__phone_alarm",
    "mcp__mekk__start_build",
    OPEN_TOOL,
];

const FINISHED: usize = 4;

const DENIED: [&str; 6] = [
    "The user doesn't want to proceed",
    "User denied this action",
    // With the reason after it.
    "The user declined",
    "aborted",
    "Session closed",
    "The user sent a new message instead",
];

pub fn denied(text: &str) -> bool {
    let text = text.trim();
    DENIED.iter().any(|d| text.starts_with(d))
        || text
            .split_once(' ')
            .is_some_and(|(_, rest)| rest.starts_with("exited before this was answered"))
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

fn kind_of(tool: &str) -> usize {
    match tool {
        "Edit" | "MultiEdit" | "Write" | "NotebookEdit" => 0,
        "Bash" => 1,
        "Agent" | "Task" => 2,
        "Read" => 3,
        "Grep" | "Glob" | "LS" => 4,
        "WebFetch" | "WebSearch" => 5,
        _ => 6,
    }
}

// Steps, each a tool and the file it works on or its own id, as "Edited 3 files, ran 2 commands": what changed or ran
// first, then what was read. More than three kinds show the first two and how many steps are left.
pub fn words(steps: &[(&str, &str)]) -> String {
    let of = |k: usize| steps.iter().filter(move |s| kind_of(s.0) == k);
    let kinds: Vec<usize> = (0..7).filter(|k| of(*k).count() > 0).collect();
    let shown = if kinds.len() > 3 { &kinds[..2] } else { &kinds[..] };
    let mut parts: Vec<String> = shown
        .iter()
        .map(|k| {
            let n = of(*k).count();
            let files = of(*k).map(|s| s.1).collect::<HashSet<_>>().len();
            match k {
                0 => format!("edited {}", plural(files, "file", "files")),
                1 => format!("ran {}", plural(n, "command", "commands")),
                2 => format!("started {}", plural(n, "agent", "agents")),
                3 => format!("read {}", plural(files, "file", "files")),
                4 => format!("ran {}", plural(n, "search", "searches")),
                5 => format!("opened {}", plural(n, "web page", "web pages")),
                _ => format!("used {}", plural(n, "tool", "tools")),
            }
        })
        .collect();
    let rest = steps.len() - shown.iter().map(|k| of(*k).count()).sum::<usize>();
    if rest > 0 {
        parts.push(plural(rest, "more step", "more steps"));
    }
    let text = parts.join(", ");
    match text.chars().next() {
        Some(c) => format!("{}{}", c.to_ascii_uppercase(), &text[c.len_utf8()..]),
        None => text,
    }
}

// "4s", "3m", "1h 29m"; empty under a second.
pub fn duration(ms: i64) -> String {
    if ms < 1000 { String::new() } else { time(ms) }
}

// Whether this prompt starts a turn. One sent while the agent works joins the turn that runs.
fn starts(event: &ChatEvent, live: bool) -> bool {
    matches!(event, ChatEvent::User { mid_turn: false, queued: false, sending, .. }
        if !live || *sending == Sending::Taken)
}

// What the events between two prompts say of their turn.
#[derive(Default)]
struct Turn {
    at: i64,
    end: i64,
    done: Vec<String>,
}

fn turn_of(events: &[ChatEvent]) -> Turn {
    let mut t = Turn {
        at: events.first().map_or(0, ChatEvent::at),
        ..Turn::default()
    };
    for e in events {
        match e {
            ChatEvent::Result { at, .. } => t.end = *at,
            ChatEvent::ToolUse {
                name,
                input,
                parent: None,
                ..
            } if name.ends_with("__set_status") => {
                let title = input.get("done").and_then(|d| d.as_str()).unwrap_or_default().trim();
                if !title.is_empty() && !t.done.iter().any(|d| d == title) {
                    t.done.push(title.to_owned());
                }
            }
            _ => {}
        }
    }
    t
}

// What the last turn finished, in words, for under its reply: the last four at most.
pub fn finished(events: &[ChatEvent]) -> Vec<String> {
    let from = events.iter().rposition(|e| starts(e, false)).unwrap_or(0);
    let mut out: Vec<String> = Vec::new();
    for title in turn_of(&events[from..]).done {
        let title = title.strip_suffix('.').unwrap_or(&title);
        if !out.iter().any(|t| t == title) {
            out.push(title.to_owned());
        }
    }
    out.split_off(out.len().saturating_sub(FINISHED))
}

// The rows of a chat with their steps folded. `live` says its last turn still runs, `open` holds the keys of open folds.
pub fn folded(rows: Vec<Row>, events: &[ChatEvent], live: bool, open: &HashSet<String>) -> Vec<Row> {
    let mut groups: Vec<Vec<Row>> = Vec::new();
    for r in rows {
        if groups.is_empty() || starts(&events[r.event], live) {
            groups.push(Vec::new());
        }
        if let Some(group) = groups.last_mut() {
            group.push(r);
        }
    }
    let ends: Vec<usize> = groups
        .iter()
        .skip(1)
        .map(|g| g[0].event)
        .chain([events.len()])
        .collect();
    let count = groups.len();
    let mut out = Vec::new();
    for (g, group) in groups.into_iter().enumerate() {
        let from = if g == 0 { 0 } else { group[0].event };
        let turn = turn_of(&events[from..ends[g]]);
        let last = g + 1 == count;
        out.extend(fold_turn(group, events, &turn, (last, last && live), open));
    }
    out
}

fn is_card(row: &Row, events: &[ChatEvent]) -> bool {
    matches!(
        events[row.event],
        ChatEvent::Blocked { .. }
            | ChatEvent::Review { .. }
            | ChatEvent::System { error: true, .. }
            | ChatEvent::System { starts: true, .. }
            | ChatEvent::Result { .. }
    ) || matches!(row.kind, Kind::File | Kind::Places | Kind::Plan | Kind::Denied | Kind::Answers)
        // "From here on Personal", "Went on at 12:10" and which account answered Mordin's question.
        || matches!(&events[row.event], ChatEvent::System { id, .. } if id.starts_with("account:"))
        // What a chat saw of your page stays in sight.
        || matches!(&events[row.event], ChatEvent::ToolUse { name, .. } if name == LOOK_TOOL)
}

fn fold_turn(
    group: Vec<Row>,
    events: &[ChatEvent],
    turn: &Turn,
    (last, live): (bool, bool),
    open: &HashSet<String>,
) -> Vec<Row> {
    let id = group[0].key.clone();
    let step =
        |r: &Row| matches!(&events[r.event], ChatEvent::ToolUse { name, .. } if !CARD_TOOLS.contains(&name.as_str()));
    let reply = group
        .iter()
        .rposition(|r| r.kind == Kind::Reply)
        .filter(|at| !group[at + 1..].iter().any(step));
    let shows = |i: usize, r: &Row| {
        matches!(events[r.event], ChatEvent::User { .. })
            || Some(i) == reply
            || (last && r.kind == Kind::Reply)
            || is_card(r, events)
    };
    // An older turn is one run, which stands before its reply and before the line that says you stopped it.
    let mut parts: Vec<Result<Row, Vec<Row>>> = Vec::new();
    let mut before = Vec::new();
    for (i, mut r) in group.into_iter().enumerate() {
        let shown = shows(i, &r);
        let stopped = matches!(events[r.event], ChatEvent::Result { stopped: true, .. });
        if r.kind == Kind::Reply && (live || Some(i) != reply) {
            r.kind = Kind::Note;
        }
        match (shown, last) {
            (true, false) if Some(i) == reply || stopped => {
                parts.push(Err(std::mem::take(&mut before)));
                parts.push(Ok(r));
            }
            (true, _) => parts.push(Ok(r)),
            (false, false) => before.push(r),
            (false, true) => match parts.last_mut() {
                Some(Err(run)) => run.push(r),
                _ => parts.push(Err(vec![r])),
            },
        }
    }
    parts.push(Err(before));
    let mut out = Vec::new();
    let mut at = None;
    for part in parts {
        match part {
            Ok(r) => out.push(r),
            Err(run) => {
                let key = if at.is_none() {
                    id.clone()
                } else {
                    run.first().map(|r| r.key.clone()).unwrap_or_default()
                };
                match fold_of(&key, &run, events, open) {
                    Some(fold) => {
                        at = Some(out.len());
                        let shown = fold.fold.as_ref().is_some_and(|f| f.open);
                        out.push(fold);
                        out.extend(run.into_iter().filter(|_| shown));
                    }
                    // Lines without a step have nothing to say in one.
                    None => out.extend(run),
                }
            }
        }
    }
    if let Some(row) = at.map(|at| &mut out[at])
        && let Some(fold) = &mut row.fold
    {
        fold.done.clone_from(&turn.done);
        if !last {
            fold.ms = (turn.end - turn.at).max(0);
        }
    }
    for r in out.iter_mut().filter(|r| r.fold.is_some()) {
        let mut h = DefaultHasher::new();
        if let Some(f) = &r.fold {
            (&f.words, f.failed, f.ms, &f.done, f.open).hash(&mut h);
        }
        r.ver = h.finish() >> 4;
    }
    out
}

fn fold_of(id: &str, run: &[Row], events: &[ChatEvent], open: &HashSet<String>) -> Option<Row> {
    let mut steps = Vec::new();
    let mut failed = 0;
    for r in run {
        let ChatEvent::ToolUse { id, name, input, .. } = &events[r.event] else {
            continue;
        };
        let path = input
            .get("file_path")
            .and_then(|p| p.as_str())
            .filter(|p| !p.is_empty());
        steps.push((name.as_str(), path.unwrap_or(id)));
        match r.result.map(|i| &events[i]) {
            Some(ChatEvent::ToolResult {
                is_error: true, text, ..
            }) if !denied(text) => failed += 1,
            _ => {}
        }
    }
    let first = run.first().filter(|_| !steps.is_empty())?;
    let key = fold_key(id);
    Some(Row {
        event: first.event,
        result: None,
        ver: 0,
        kind: Kind::Fold,
        first: false,
        last: false,
        sending: false,
        newest: false,
        fold: Some(Box::new(Fold {
            words: words(&steps),
            failed,
            ms: 0,
            done: Vec::new(),
            // The runs of the newest turn become one fold once it is older, which one opened run keeps open.
            open: open.contains(&key) || run.iter().any(|r| open.contains(&fold_key(&r.key))),
            hidden: run.iter().map(|r| r.key.clone()).collect(),
        })),
        key,
    })
}

pub fn fold_key(id: &str) -> String {
    format!("work:{id}")
}
