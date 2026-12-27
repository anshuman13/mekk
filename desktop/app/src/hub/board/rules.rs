// Port of `shared/board/board.ts` and the reading of cards from hub rows: columns, projects, card order
// and drops. What the list shows and the search finds is here and in `BoardLogic.kt`.
use std::collections::HashMap;

use hubstore::sync::{Row, num, parse_times, text};
use serde_json::Value;

use super::looks::moved_at;
use crate::time::month;

// The stored values, in order. A new card lands in the first.
pub const COLUMNS: [&str; 5] = ["ideas", "planned", "building", "done", CANCELED];
pub const FIRST_COLUMN: &str = COLUMNS[0];
pub const CANCELED: &str = "dropped";
pub const CARD: &str = "card";
// The row of a project: title is its name, text its summary, board_order its place in the list.
pub const PROJECT: &str = "project";
// The tasks without a project stand together under this name, as a project named "".
pub const NO_PROJECT: &str = "No project";

pub fn column_label(col: &str) -> &'static str {
    match col {
        "planned" => "Backlog",
        "building" => "In progress",
        "done" => "Done",
        CANCELED => "Canceled",
        _ => "Unrefined",
    }
}

pub fn column_of(board: Option<&str>) -> &'static str {
    match board {
        Some("check") => "building",
        _ => COLUMNS.into_iter().find(|c| Some(*c) == board).unwrap_or(FIRST_COLUMN),
    }
}

// Whether a row of the hub is a cancelled task of the Board.
pub fn is_canceled(r: &Row) -> bool {
    text(r, "status") == CARD && text(r, "board") == CANCELED
}

pub fn project_of(group: Option<&str>) -> Option<String> {
    group.map(str::trim).filter(|g| !g.is_empty()).map(str::to_string)
}

// The names that cards have, and those of the projects' own rows. A cancelled card alone makes no project.
pub fn projects(cards: &[Card], rows: &[Row]) -> Vec<String> {
    let used = cards.iter().filter(|c| c.column != CANCELED);
    let used = used.filter_map(|c| c.project.clone());
    let mut names: Vec<String> = used.chain(rows.iter().filter_map(name_of)).collect();
    names.sort_by_cached_key(|n| (n.to_lowercase(), n.clone()));
    names.dedup();
    names
}

// The name of a project's row.
pub fn name_of(row: &Row) -> Option<String> {
    project_of(row.get("title").and_then(Value::as_str))
}

// Keeps the parents that count. There is one level: a card under a subtask, or whose parent is gone or cancelled, stands
// by itself. A subtask is in the project of its task.
pub fn link_parents(mut cards: Vec<Card>) -> Vec<Card> {
    let known: HashMap<String, (Option<String>, Option<String>)> = cards
        .iter()
        .filter(|c| c.column != CANCELED)
        .map(|c| (c.id.clone(), (c.parent.clone(), c.project.clone())))
        .collect();
    let on = |id: &str, parent: &Option<String>| parent.clone().filter(|p| p != id && known.contains_key(p));
    for c in &mut cards {
        let parent = on(&c.id, &c.parent).filter(|p| on(p, &known[p].0).is_none());
        if let Some(p) = &parent {
            c.project.clone_from(&known[p].1);
        }
        c.parent = parent;
    }
    cards
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State {
    Todo,
    Going,
    Done,
}

impl State {
    // The status of a project in words.
    pub fn label(self) -> &'static str {
        match self {
            State::Todo => "Not started",
            State::Going => "In progress",
            State::Done => "Done",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Progress {
    pub done: usize,
    pub total: usize,
    pub state: State,
}

impl Progress {
    // How far a project is by its tasks, or a task by its subtasks. Cancelled ones do not count.
    pub fn of<'a>(cards: impl IntoIterator<Item = &'a Card>) -> Self {
        let columns = cards.into_iter().map(|c| c.column);
        let columns: Vec<&str> = columns.filter(|c| *c != CANCELED).collect();
        let (done, total) = (columns.iter().filter(|c| **c == "done").count(), columns.len());
        let state = if total > 0 && done == total {
            State::Done
        } else if done > 0 || columns.contains(&"building") {
            State::Going
        } else {
            State::Todo
        };
        Self { done, total, state }
    }

    // Rounded down, so that 100 means all of them.
    pub fn percent(&self) -> usize {
        (100 * self.done).checked_div(self.total).unwrap_or(0)
    }
}

#[derive(Clone, Debug)]
pub struct Project {
    pub name: String,
    // None for one that only its cards name.
    pub row: Option<Row>,
    pub progress: Progress,
}

impl Project {
    pub fn is_done(&self) -> bool {
        self.progress.state == State::Done
    }

    pub fn label(&self) -> &str {
        project_label(&self.name)
    }
}

pub fn project_label(name: &str) -> &str {
    if name.is_empty() { NO_PROJECT } else { name }
}

// When a row was made, or was last changed when nothing says so.
fn made(r: &Row) -> i64 {
    let made = parse_times(r.get("field_times")).get("source").copied();
    made.unwrap_or_else(|| num(r, "updated_at"))
}

// The list of projects: those with a row in their order, then the others by name, and the finished ones last. Subtasks
// do not count.
pub fn project_list(rows: &[Row], cards: &[Card]) -> Vec<Project> {
    let mut rows: Vec<&Row> = rows.iter().collect();
    rows.sort_by(|a, b| {
        let at = |r: &Row| float(r, "board_order").unwrap_or(0.0);
        at(a).total_cmp(&at(b)).then(made(a).cmp(&made(b)))
    });
    let mut own: Vec<(String, Option<Row>)> = Vec::new();
    for r in rows {
        if let Some(name) = name_of(r).filter(|n| own.iter().all(|(o, _)| o != n)) {
            own.push((name, Some(r.clone())));
        }
    }
    let others = projects(cards, &[])
        .into_iter()
        .filter(|n| own.iter().all(|(o, _)| o != n));
    let others: Vec<(String, Option<Row>)> = others.map(|n| (n, None)).collect();
    let tasks = |name: &str| {
        let own = |c: &&Card| c.parent.is_none() && c.project.as_deref() == Some(name);
        Progress::of(cards.iter().filter(own))
    };
    let all = own.into_iter().chain(others);
    let mut all: Vec<Project> = all
        .map(|(name, row)| Project {
            progress: tasks(&name),
            name,
            row,
        })
        .collect();
    all.sort_by_key(Project::is_done);
    all
}

// What the search finds: the open tasks, the done ones under the month they were done, the last first, and the cancelled
// ones, the last first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    pub open: Vec<Card>,
    pub done: Vec<(String, Vec<Card>)>,
    pub canceled: Vec<Card>,
}

// Every word has to be in the title or the text. Those with all words in the title come first, then by status.
pub fn find(cards: &[Card], query: &str, now: i64) -> Found {
    let query = query.to_lowercase();
    let words: Vec<&str> = query.split_whitespace().collect();
    if words.is_empty() {
        return Found::default();
    }
    let mut hits: Vec<(bool, Card)> = Vec::new();
    for c in cards {
        let (title, body) = (c.title.to_lowercase(), text(&c.row, "text").to_lowercase());
        if words.iter().all(|w| title.contains(w) || body.contains(w)) {
            hits.push((words.iter().all(|w| title.contains(w)), c.clone()));
        }
    }
    let (mut canceled, hits): (Vec<_>, Vec<_>) = hits.into_iter().partition(|(_, c)| c.column == CANCELED);
    let (mut done, open): (Vec<_>, Vec<_>) = hits.into_iter().partition(|(_, c)| c.column == "done");
    let (named, rest): (Vec<_>, Vec<_>) = open.into_iter().partition(|(named, _)| *named);
    let by_status = |hits: Vec<(bool, Card)>| {
        let mut cards: Vec<Card> = hits.into_iter().map(|(_, c)| c).collect();
        sort_cards(&mut cards);
        cards.sort_by_key(|c| std::cmp::Reverse(COLUMNS.iter().position(|col| *col == c.column)));
        cards
    };
    for hits in [&mut done, &mut canceled] {
        hits.sort_by_cached_key(|(_, c)| std::cmp::Reverse(moved_at(c)));
    }
    let mut found = Found {
        open: by_status(named).into_iter().chain(by_status(rest)).collect(),
        done: Vec::new(),
        canceled: canceled.into_iter().map(|(_, c)| c).collect(),
    };
    for (_, c) in done {
        let month = month(moved_at(&c), now);
        match found.done.last_mut() {
            Some((last, cards)) if *last == month => cards.push(c),
            _ => found.done.push((month, vec![c])),
        }
    }
    found
}

// Under a found task: its project, and the task it is in.
pub fn place_of(card: &Card, parent: Option<&str>) -> String {
    match (&card.project, parent) {
        (Some(project), Some(parent)) => format!("{project}, in {parent}"),
        (None, Some(parent)) => format!("In {parent}"),
        (project, None) => project.clone().unwrap_or_default(),
    }
}

// A card as the board reads it.
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub id: String,
    pub row: Row,
    pub title: String,
    pub board: Option<String>,
    pub column: &'static str,
    pub board_order: Option<f64>,
    pub project: Option<String>,
    // The task it is a subtask of.
    pub parent: Option<String>,
    pub made: i64,
    // A build made it and nobody opened it yet.
    pub idea: bool,
}

fn float(r: &Row, k: &str) -> Option<f64> {
    r.get(k).and_then(Value::as_f64)
}

fn opt_text(r: &Row, k: &str) -> Option<String> {
    r.get(k).and_then(Value::as_str).map(str::to_string)
}

pub fn to_card(r: &Row) -> Card {
    let board = opt_text(r, "board");
    Card {
        id: text(r, "id").to_string(),
        row: r.clone(),
        title: text(r, "title").to_string(),
        column: column_of(board.as_deref()),
        board,
        board_order: float(r, "board_order"),
        project: project_of(r.get("group_name").and_then(Value::as_str)),
        parent: opt_text(r, "parent"),
        made: made(r),
        idea: num(r, "idea") == 1,
    }
}

pub fn sort_cards(cards: &mut [Card]) {
    cards.sort_by(|a, b| {
        let (x, y) = (a.board_order.unwrap_or(0.0), b.board_order.unwrap_or(0.0));
        x.total_cmp(&y).then(a.made.cmp(&b.made))
    });
}

// The board_order of a card dropped at `index` among the others of its new column.
pub fn drop_order(others: &[Card], index: usize) -> f64 {
    let mut orders: Vec<f64> = others.iter().map(|c| c.board_order.unwrap_or(0.0)).collect();
    orders.sort_by(f64::total_cmp);
    let (Some(first), Some(last)) = (orders.first(), orders.last()) else {
        return 0.0;
    };
    match index {
        0 => first - 1.0,
        at if at >= orders.len() => last + 1.0,
        at => (orders[at - 1] + orders[at]) / 2.0,
    }
}

pub fn repo_name(repo: &str) -> String {
    let t = repo.trim_end_matches('/');
    t.rsplit('/')
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or(repo)
        .to_string()
}

pub fn moved_text(col: &str) -> String {
    format!("Moved to {}", column_label(col))
}

// How the arrows walk the shown cards.
pub struct Grid<'a> {
    columns: &'a [(&'static str, Vec<Card>)],
}

impl<'a> Grid<'a> {
    pub fn new(columns: &'a [(&'static str, Vec<Card>)]) -> Self {
        Self { columns }
    }

    // The card's column and its place there.
    pub fn find(&self, id: &str) -> Option<(usize, usize)> {
        let place = |cards: &[Card]| cards.iter().position(|c| c.id == id);
        self.columns
            .iter()
            .enumerate()
            .find_map(|(i, (_, cards))| place(cards).map(|at| (i, at)))
    }

    pub fn has(&self, id: &str) -> bool {
        self.find(id).is_some()
    }

    pub fn first(&self) -> Option<&'a str> {
        self.columns
            .iter()
            .find_map(|(_, cards)| cards.first())
            .map(|c| c.id.as_str())
    }

    pub fn next(&self, id: &str, dx: i32, dy: i32) -> Option<&'a str> {
        let (column, at) = self.find(id)?;
        if dy != 0 {
            let to = at.checked_add_signed(dy as isize)?;
            return self.columns[column].1.get(to).map(|c| c.id.as_str());
        }
        let mut to = column.checked_add_signed(dx as isize)?;
        while let Some((_, cards)) = self.columns.get(to) {
            if let Some(c) = cards.get(at).or(cards.last()) {
                return Some(&c.id);
            }
            to = to.checked_add_signed(dx as isize)?;
        }
        None
    }

    // Where the card goes: the column and its place among that column's other cards.
    pub fn drop_at(&self, id: &str, dx: i32, dy: i32) -> Option<(&'a Card, &'static str, usize)> {
        let (column, at) = self.find(id)?;
        let (name, cards) = self.columns.get(column.checked_add_signed(dx as isize)?)?;
        let others = cards.iter().filter(|c| c.id != id).count();
        let index = at.checked_add_signed(dy as isize)?;
        if dy > 0 && index > others {
            return None;
        }
        Some((&self.columns[column].1[at], *name, index.min(others)))
    }
}
