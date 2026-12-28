// What All sessions lists and asks. The same as `sessions/all/AllChatsLogic.kt` on the phone, with the cases in
// `shared/fixtures/all-chats.json`.
use std::ops::Range;

use crate::format::plural;
use crate::net::MessageHit;
use crate::sidebar::projects::{self, ago};
use crate::sidebar::{RowState, is_ask};
use crate::time::{day, day_start, local};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    All,
    Needs,
    Working,
    Failed,
    Archived,
}

impl Filter {
    pub const ALL: [Filter; 5] = [
        Filter::All,
        Filter::Needs,
        Filter::Working,
        Filter::Failed,
        Filter::Archived,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Filter::All => "All",
            Filter::Needs => "Needs you",
            Filter::Working => "Working",
            Filter::Failed => "Failed",
            Filter::Archived => "Archived",
        }
    }

    // What stands there without a chat.
    pub fn nothing(self) -> &'static str {
        match self {
            Filter::All => "No sessions yet",
            Filter::Needs => "Nothing needs you",
            Filter::Working => "No session is working",
            Filter::Failed => "No session failed",
            Filter::Archived => "No archived sessions",
        }
    }

    // Archived chats show in Archived, and in what a search in All finds.
    fn takes(self, chat: &Chat, searching: bool) -> bool {
        match self {
            Filter::All => searching || !chat.archived,
            Filter::Needs => chat.state == Some(RowState::Needs),
            Filter::Working => chat.state == Some(RowState::Running),
            Filter::Failed => chat.state == Some(RowState::Failed),
            Filter::Archived => chat.archived,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Chat<'a> {
    pub id: &'a str,
    pub title: &'a str,
    // The folder of its project.
    pub project: &'a str,
    // When it was last used.
    pub at: f64,
    pub state: Option<RowState>,
    pub archived: bool,
    // It neither works nor waits for you, so it can be deleted.
    pub rests: bool,
    // The line a search found in it.
    pub line: Option<&'a str>,
}

// The words of a search, in lower case.
pub fn words(query: &str) -> Vec<String> {
    query.to_lowercase().split_whitespace().map(str::to_owned).collect()
}

// The hit is in the chat, or in what it went on in after a /clear.
pub fn is_of(hit: &MessageHit, chat: &str) -> bool {
    hit.session_id == chat || hit.parent_id.as_deref() == Some(chat)
}

// The chats that show, the last used first: by the filter, and in a search those with every word in their name or a hit.
pub fn found<'a>(chats: Vec<Chat<'a>>, hits: &'a [MessageHit], query: &str, filter: Filter) -> Vec<Chat<'a>> {
    let words = words(query);
    let mut out: Vec<Chat> = chats
        .into_iter()
        .filter(|c| filter.takes(c, !words.is_empty()))
        .filter_map(|mut c| {
            if words.is_empty() {
                return Some(c);
            }
            c.line = hits.iter().find(|h| is_of(h, c.id)).map(|h| h.text.as_str());
            let title = c.title.to_lowercase();
            (c.line.is_some() || words.iter().all(|w| title.contains(w))).then_some(c)
        })
        .collect();
    out.sort_by(|a, b| b.at.total_cmp(&a.at));
    out
}

#[derive(Debug)]
pub struct Group<T> {
    pub label: String,
    // Until you fold it yourself.
    pub open: bool,
    pub rows: Vec<T>,
}

fn label(at: i64, now: i64) -> String {
    let (then, today) = (local(at), local(now));
    let days = (day_start(now) - day_start(at) + 43_200_000).div_euclid(86_400_000);
    if days <= 0 {
        return "Today".to_owned();
    }
    if days <= 7 {
        return "Last 7 days".to_owned();
    }
    if then.year() != today.year() {
        return then.year().to_string();
    }
    if then.month() == today.month() {
        return then.strftime("%B").to_string();
    }
    let first = format!("{}, January", today.year());
    if today.month() == 2 {
        return first;
    }
    let last = today.date().first_of_month().yesterday();
    last.map_or(first.clone(), |d| format!("{first} to {}", d.strftime("%B")))
}

// By time, from the last used on. Today and the last 7 days are open, and so is the newest group; older ones are closed.
pub fn groups<T>(rows: Vec<T>, at: impl Fn(&T) -> f64, now: i64) -> Vec<Group<T>> {
    let mut out: Vec<Group<T>> = Vec::new();
    for row in rows {
        let label = label(at(&row) as i64, now);
        match out.last_mut().filter(|g| g.label == label) {
            Some(g) => g.rows.push(row),
            None => out.push(Group {
                open: out.is_empty() || label == "Last 7 days",
                label,
                rows: vec![row],
            }),
        }
    }
    out
}

// By project, the one used last first. All are open.
pub fn by_project<'a>(rows: Vec<Chat<'a>>) -> Vec<Group<Chat<'a>>> {
    let mut out: Vec<Group<Chat>> = Vec::new();
    for row in rows {
        let label = project_name(row.project);
        match out.iter_mut().find(|g| g.label == label) {
            Some(g) => g.rows.push(row),
            None => out.push(Group {
                open: true,
                label: label.to_owned(),
                rows: vec![row],
            }),
        }
    }
    out
}

// The questions to Mordin have folders of their own.
pub fn project_name(home: &str) -> &str {
    if is_ask(home) { "Mordin" } else { projects::name(home) }
}

// The projects of these sessions, the one used last first: the folder and the name.
pub fn projects_of<'a>(chats: &[Chat<'a>]) -> Vec<(&'a str, &'a str)> {
    let mut last: Vec<(&str, f64)> = Vec::new();
    for c in chats {
        match last
            .iter_mut()
            .find(|(home, _)| project_name(home) == project_name(c.project))
        {
            Some((_, at)) => *at = at.max(c.at),
            None => last.push((c.project, c.at)),
        }
    }
    last.sort_by(|a, b| b.1.total_cmp(&a.1));
    last.into_iter().map(|(home, _)| (home, project_name(home))).collect()
}

// "5m" today, else "14 Dec", with the year when it is not this one.
pub fn used(at: i64, now: i64) -> String {
    if day_start(at) == day_start(now) {
        ago((now - at) as f64)
    } else {
        day(at, now)
    }
}

const NAMED: usize = 3;

// What Delete for good asks: the title and the text. Without a count it is about every archived chat, and `unmerged` are
// the names of those with work that is not merged.
pub fn question(count: Option<usize>, unmerged: &[String]) -> (String, String) {
    let one = count == Some(1);
    let title = match count {
        None => "Delete all archived sessions for good?".to_owned(),
        Some(1) => "Delete this session for good?".to_owned(),
        Some(n) => format!("Delete {} for good?", plural(n, "session")),
    };
    let rest = if one {
        "It can’t be restored after this. The files it changed in your project stay."
    } else {
        "They can’t be restored after this. The files they changed in your project stay."
    };
    if unmerged.is_empty() {
        return (title, rest.to_owned());
    }
    let mut names: Vec<String> = unmerged.iter().take(NAMED).map(|t| format!("“{}”", named(t))).collect();
    if unmerged.len() > NAMED {
        names.push(format!("{} more", unmerged.len() - NAMED));
    }
    let last = names.pop().unwrap_or_default();
    let who = if names.is_empty() {
        last
    } else {
        format!("{} and {last}", names.join(", "))
    };
    let have = if unmerged.len() == 1 { "has" } else { "have" };
    let text = format!("{who} {have} changes that are not merged, and they are deleted too. {rest}");
    (title, text)
}

pub fn named(title: &str) -> &str {
    if title.is_empty() { "New session" } else { title }
}

// Where the words of a search stand in a text, in bytes, without one inside another.
pub fn marks(text: &str, words: &[String]) -> Vec<Range<usize>> {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let low: Vec<char> = chars
        .iter()
        .map(|(_, c)| c.to_lowercase().next().unwrap_or(*c))
        .collect();
    let mut on = vec![false; low.len()];
    for word in words {
        let word: Vec<char> = word.chars().collect();
        for i in 0..low.len() {
            if low[i..].starts_with(&word) {
                on[i..i + word.len()].fill(true);
            }
        }
    }
    let mut out: Vec<Range<usize>> = Vec::new();
    for ((at, c), _) in chars.iter().zip(on).filter(|(_, on)| *on) {
        let end = at + c.len_utf8();
        match out.last_mut().filter(|r| r.end == *at) {
            Some(r) => r.end = end,
            None => out.push(*at..end),
        }
    }
    out
}
