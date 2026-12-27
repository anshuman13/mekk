// Command ranking: word-start and subsequence matching. Before typing the last used rows and then the pages; a typed text
// lists pages, actions, chats and the hub's rows in the order of `Kind`.
use std::collections::HashMap;

// What a row is, in the order a typed text lists them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    Page,
    Action,
    Chat,
    Task,
    Meeting,
    Library,
    Routine,
    // The row that searches the hub, and the last one, which makes the text a task.
    Everything,
    Add,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Page => "Page",
            Kind::Action => "Action",
            Kind::Chat => "Chat",
            Kind::Task => "Task",
            Kind::Meeting => "Meeting",
            Kind::Library => "Library",
            Kind::Routine => "Routine",
            Kind::Everything | Kind::Add => "",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Command {
    pub id: String,
    pub label: String,
    pub key: Option<&'static str>,
    pub kind: Kind,
    // Shown after the kind: a chat's repo, a meeting's day or what was read from a new task.
    pub more: String,
}

impl Command {
    pub fn note(&self) -> String {
        let parts = [self.kind.name(), self.more.as_str()];
        let parts: Vec<&str> = parts.into_iter().filter(|p| !p.is_empty()).collect();
        parts.join(" · ")
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Match {
    pub score: f64,
    pub hits: Vec<usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub cmd: Command,
    pub hits: Vec<usize>,
}

pub const MAX_ROWS: usize = 12;
// Rows of one kind, so a name many meetings share leaves room for the rest.
pub const MAX_KIND: usize = 4;
// The last used rows shown before typing.
pub const RECENT: usize = 5;

fn boundary(lower: &[char], i: usize) -> bool {
    i == 0 || !lower[i - 1].is_ascii_lowercase() && !lower[i - 1].is_ascii_digit()
}

fn find_from(hay: &[char], w: &[char], from: usize) -> Option<usize> {
    (from..=hay.len().checked_sub(w.len())?).find(|&i| hay[i..i + w.len()] == *w)
}

// `loose` also takes the letters of a word one by one, in order.
fn match_word(lower: &[char], w: &[char], loose: bool) -> Option<Match> {
    let mut best: Option<Match> = None;
    let mut at = find_from(lower, w, 0);
    while let Some(i) = at {
        let score = 100.0 + if boundary(lower, i) { 50.0 } else { 0.0 } + if i == 0 { 20.0 } else { 0.0 };
        if best.as_ref().is_none_or(|b| score > b.score) {
            best = Some(Match {
                score,
                hits: (i..i + w.len()).collect(),
            });
        }
        at = find_from(lower, w, i + 1);
    }
    if best.is_some() || !loose {
        return best;
    }
    let mut hits: Vec<usize> = Vec::new();
    let mut score = 0.0;
    let mut from = 0;
    for ch in w {
        let i = (from..lower.len()).find(|&i| lower[i] == *ch)?;
        score += 1.0
            + if boundary(lower, i) { 3.0 } else { 0.0 }
            + if hits.last().is_some_and(|&h| h + 1 == i) {
                2.0
            } else {
                0.0
            };
        hits.push(i);
        from = i + 1;
    }
    Some(Match { score, hits })
}

pub fn match_command(label: &str, query: &str, loose: bool) -> Option<Match> {
    let q = query.to_lowercase();
    let words: Vec<Vec<char>> = q.split_whitespace().map(|w| w.chars().collect()).collect();
    if words.is_empty() {
        return Some(Match {
            score: 0.0,
            hits: vec![],
        });
    }
    let lower_s = label.to_lowercase();
    let lower: Vec<char> = lower_s.chars().collect();
    let mut hits = std::collections::BTreeSet::new();
    let mut score = 0.0;
    for w in &words {
        let m = match_word(&lower, w, loose)?;
        score += m.score;
        hits.extend(m.hits);
    }
    let joined = q.split_whitespace().collect::<Vec<_>>().join(" ");
    let phrase = if words.len() > 1 && lower_s.contains(&joined) {
        100.0
    } else {
        0.0
    };
    Some(Match {
        score: score + phrase - label.chars().count() as f64 / 100.0,
        hits: hits.into_iter().collect(),
    })
}

// The last used rows, then the pages.
fn untyped(commands: &[Command], recent: &[String]) -> Vec<Row> {
    let used = recent.iter().filter_map(|id| commands.iter().find(|c| c.id == *id));
    let used: Vec<&Command> = used.take(RECENT).collect();
    let pages = commands.iter().filter(|c| c.kind == Kind::Page && !used.contains(c));
    let rows = used.iter().copied().chain(pages);
    rows.map(|c| Row {
        cmd: c.clone(),
        hits: vec![],
    })
    .collect()
}

// By kind, and in a kind the full name first, then what was used last, then by score. A page or an action that has the
// letters only somewhere in its name comes after all that have the words.
pub fn rank_commands(commands: &[Command], query: &str, recent: &[String], max: usize) -> Vec<Row> {
    let query = query.trim();
    if query.is_empty() {
        return untyped(commands, recent);
    }
    let order = |c: &Command, loose: bool| {
        let named = c.label.to_lowercase() == query.to_lowercase();
        let used = recent.contains(&c.id);
        (loose, c.kind, !named, !used)
    };
    let mut rows: Vec<_> = commands
        .iter()
        .filter_map(|c| {
            if let Some(m) = match_command(&c.label, query, false) {
                return Some((order(c, false), c, m));
            }
            let own = matches!(c.kind, Kind::Page | Kind::Action);
            let m = own.then(|| match_command(&c.label, query, true)).flatten()?;
            Some((order(c, true), c, m))
        })
        .collect();
    rows.sort_by(|(a, _, ma), (b, _, mb)| a.cmp(b).then(mb.score.total_cmp(&ma.score)));
    let mut kinds: HashMap<Kind, usize> = HashMap::new();
    rows.into_iter()
        .filter(|(_, c, _)| {
            let n = kinds.entry(c.kind).or_default();
            *n += 1;
            *n <= MAX_KIND
        })
        .take(max)
        .map(|(_, c, m)| Row {
            cmd: c.clone(),
            hits: m.hits,
        })
        .collect()
}

pub fn remember(recent: &[String], id: &str, max: usize) -> Vec<String> {
    std::iter::once(id.to_string())
        .chain(recent.iter().filter(|x| *x != id).cloned())
        .take(max)
        .collect()
}
