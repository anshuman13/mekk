// Port of `shared/board/board.ts` and the reading of cards from hub rows: columns, projects, card order
// and drops. What the list shows and the search finds is here and in `BoardLogic.kt`.
use std::collections::HashMap;

use hubstore::sync::{Row, num, parse_times, text};
use serde_json::{Value, json};

use crate::time::month;

// The stored values, in order. A new card lands in the first.
pub const COLUMNS: [&str; 4] = ["ideas", "planned", "building", "done"];
pub const FIRST_COLUMN: &str = COLUMNS[0];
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
        _ => "Unrefined",
    }
}

// None for a card dropped before Delete replaced that column: the Board does not show it.
pub fn column_of(board: Option<&str>) -> Option<&'static str> {
    match board {
        Some("dropped") => None,
        Some("check") => Some("building"),
        _ => Some(COLUMNS.into_iter().find(|c| Some(*c) == board).unwrap_or(FIRST_COLUMN)),
    }
}

pub fn project_of(group: Option<&str>) -> Option<String> {
    group.map(str::trim).filter(|g| !g.is_empty()).map(str::to_string)
}

// The names that cards on the Board have, and those of the projects' own rows.
pub fn projects(cards: &[Card], rows: &[Row]) -> Vec<String> {
    let used = cards.iter().filter_map(|c| c.project.clone());
    let mut names: Vec<String> = used.chain(rows.iter().filter_map(name_of)).collect();
    names.sort_by_cached_key(|n| (n.to_lowercase(), n.clone()));
    names.dedup();
    names
}

// The name of a project's row.
pub fn name_of(row: &Row) -> Option<String> {
    project_of(row.get("title").and_then(Value::as_str))
}

// Keeps the parents that count. There is one level: a card under a subtask, or whose parent is not on the Board, stands
// by itself. A subtask is in the project of its task.
pub fn link_parents(mut cards: Vec<Card>) -> Vec<Card> {
    let known: HashMap<String, (Option<String>, Option<String>)> = cards
        .iter()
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
    // How far a project is by its tasks, or a task by its subtasks.
    pub fn of<'a>(cards: impl IntoIterator<Item = &'a Card>) -> Self {
        let columns: Vec<&str> = cards.into_iter().map(|c| c.column).collect();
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

    // What stands at the end of a project under the heading of its status.
    pub fn count(&self) -> String {
        match (self.state, self.total) {
            (_, 0) => "No tasks".to_owned(),
            (State::Going, total) => format!("{} of {total}", self.done),
            (_, 1) => "1 task".to_owned(),
            (_, total) => format!("{total} tasks"),
        }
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

// The Projects page, by the places in `project_list`: what is worked on first, the finished ones last.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ProjectLine {
    Head(State, usize),
    Project(usize),
}

// More projects than this with one status give each status a heading. With fewer the status stands on the row.
const FEW: usize = 2;

pub fn project_lines(list: &[Project], done: bool) -> Vec<ProjectLine> {
    let groups = [State::Going, State::Todo, State::Done].map(|state| {
        let of = list.iter().enumerate().filter(|(_, p)| p.progress.state == state);
        (state, of.map(|(at, _)| at).collect::<Vec<_>>())
    });
    let heads = groups.iter().any(|(_, of)| of.len() > FEW);
    let mut lines = Vec::new();
    for (state, of) in groups.into_iter().filter(|(_, of)| !of.is_empty()) {
        if heads {
            lines.push(ProjectLine::Head(state, of.len()));
        }
        if !heads || state != State::Done || done {
            lines.extend(of.into_iter().map(ProjectLine::Project));
        }
    }
    lines
}

// The projects on the first page of the Board: its open tasks without one come after the open projects.
pub fn first_projects(list: &[Project], cards: &[Card]) -> Vec<Project> {
    let mut all = list.to_vec();
    let loose = |c: &&Card| c.parent.is_none() && c.project.is_none() && c.column != "done";
    let progress = Progress::of(cards.iter().filter(loose));
    if progress.total > 0 {
        let at = list.iter().position(Project::is_done).unwrap_or(list.len());
        all.insert(
            at,
            Project {
                name: String::new(),
                row: None,
                progress,
            },
        );
    }
    all
}

// The idea that waits longest: a task that a build put in Unrefined and nobody opened yet.
pub fn first_idea(cards: &[Card]) -> Option<&Card> {
    let new = cards.iter().filter(|c| c.idea && c.column == FIRST_COLUMN);
    new.min_by_key(|c| c.made)
}

// What the search finds: the open tasks, and the done ones under the month they were done, the last first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    pub open: Vec<Card>,
    pub done: Vec<(String, Vec<Card>)>,
}

fn done_at(c: &Card) -> i64 {
    let moved = parse_times(c.row.get("field_times")).get("board").copied();
    moved.unwrap_or_else(|| num(&c.row, "updated_at"))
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
    let (mut done, open): (Vec<_>, Vec<_>) = hits.into_iter().partition(|(_, c)| c.column == "done");
    let (named, rest): (Vec<_>, Vec<_>) = open.into_iter().partition(|(named, _)| *named);
    let by_status = |hits: Vec<(bool, Card)>| {
        let mut cards: Vec<Card> = hits.into_iter().map(|(_, c)| c).collect();
        sort_cards(&mut cards);
        cards.sort_by_key(|c| std::cmp::Reverse(COLUMNS.iter().position(|col| *col == c.column)));
        cards
    };
    done.sort_by_cached_key(|(_, c)| std::cmp::Reverse(done_at(c)));
    let mut found = Found {
        open: by_status(named).into_iter().chain(by_status(rest)).collect(),
        done: Vec::new(),
    };
    for (_, c) in done {
        let month = month(done_at(&c), now);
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

// What this Mac remembers of the Board: the project its columns are filtered by, and whether it shows them in place of
// the list. A view saved before the projects has other fields, which are left out.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct View {
    pub project: Option<String>,
    pub columns: bool,
}

pub fn read_view(t: Option<&str>) -> View {
    let view: Value = t.and_then(|t| serde_json::from_str(t).ok()).unwrap_or_default();
    View {
        project: project_of(view.get("project").and_then(Value::as_str)),
        columns: view.get("columns") == Some(&json!(true)),
    }
}

pub fn view_json(view: &View) -> Value {
    json!({ "project": view.project, "columns": view.columns })
}

// The project to filter by: a remembered one that is gone shows all.
pub fn shown_project(projects: &[String], saved: Option<String>) -> Option<String> {
    saved.filter(|p| projects.contains(p))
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

pub fn to_card(r: &Row) -> Option<Card> {
    let board = opt_text(r, "board");
    Some(Card {
        id: text(r, "id").to_string(),
        row: r.clone(),
        title: text(r, "title").to_string(),
        column: column_of(board.as_deref())?,
        board,
        board_order: float(r, "board_order"),
        project: project_of(r.get("group_name").and_then(Value::as_str)),
        parent: opt_text(r, "parent"),
        made: made(r),
        idea: num(r, "idea") == 1,
    })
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

// Each column's shown cards in order. Subtasks are on the page of their task. The project "" has the tasks without one.
pub fn view_cards(cards: &[Card], project: Option<&str>) -> Vec<(&'static str, Vec<Card>)> {
    let shown = |c: &&Card| project.is_none_or(|p| c.project.as_deref().unwrap_or_default() == p);
    let column = |col: &'static str| {
        let mut cards: Vec<Card> = cards
            .iter()
            .filter(|c| c.column == col && c.parent.is_none())
            .filter(shown)
            .cloned()
            .collect();
        sort_cards(&mut cards);
        (col, cards)
    };
    COLUMNS.into_iter().map(column).collect()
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
