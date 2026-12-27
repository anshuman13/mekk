// What the Board shows, as this Mac remembers it: its view, its filters and its display options, and the groups of tasks
// that come of them.
use hubstore::sync::{num, parse_times};
use serde::{Deserialize, Serialize};

use super::rules::{CANCELED, COLUMNS, Card, Project, State, sort_cards};

const DAY: i64 = 86_400_000;
// The list has what is worked on first.
const LIST: [&str; 5] = ["building", "planned", "ideas", "done", CANCELED];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tab {
    Active,
    Backlog,
    #[default]
    All,
}

impl Tab {
    pub const EACH: [Self; 3] = [Self::Active, Self::Backlog, Self::All];

    pub fn label(self) -> &'static str {
        match self {
            Self::Active => "Active",
            Self::Backlog => "Backlog",
            Self::All => "All tasks",
        }
    }

    pub fn has(self, column: &str) -> bool {
        match self {
            Self::Active => column == "building",
            Self::Backlog => matches!(column, "ideas" | "planned"),
            Self::All => true,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Grouping {
    #[default]
    Status,
    Project,
    None,
}

impl Grouping {
    pub const EACH: [Self; 3] = [Self::Status, Self::Project, Self::None];

    pub fn label(self) -> &'static str {
        match self {
            Self::Status => "Status",
            Self::Project => "Project",
            Self::None => "No grouping",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Ordering {
    #[default]
    Manual,
    Title,
    Created,
}

impl Ordering {
    pub const EACH: [Self; 3] = [Self::Manual, Self::Title, Self::Created];

    pub fn label(self) -> &'static str {
        match self {
            Self::Manual => "Manual",
            Self::Title => "Title",
            Self::Created => "Created",
        }
    }
}

// Which done and cancelled tasks show, by when they became so.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Completed {
    #[default]
    All,
    Day,
    Week,
    Month,
    None,
}

impl Completed {
    pub const EACH: [Self; 5] = [Self::All, Self::Day, Self::Week, Self::Month, Self::None];

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Day => "Past day",
            Self::Week => "Past week",
            Self::Month => "Past month",
            Self::None => "None",
        }
    }

    fn has(self, card: &Card, now: i64) -> bool {
        let days = match self {
            Self::All => return true,
            Self::None => return false,
            Self::Day => 1,
            Self::Week => 7,
            Self::Month => 30,
        };
        moved_at(card) >= now - days * DAY
    }
}

// When it was moved to the column it is in.
pub fn moved_at(c: &Card) -> i64 {
    let moved = parse_times(c.row.get("field_times")).get("board").copied();
    moved.unwrap_or_else(|| num(&c.row, "updated_at"))
}

// The values a task may have, or may not have. Without values it lets every task through.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pass {
    pub not: bool,
    pub values: Vec<String>,
}

impl Pass {
    pub fn on(&self) -> bool {
        !self.values.is_empty()
    }

    fn has(&self, value: &str) -> bool {
        !self.on() || self.values.iter().any(|v| v == value) != self.not
    }

    pub fn toggle(&mut self, value: &str) {
        match self.values.iter().position(|v| v == value) {
            Some(at) => {
                self.values.remove(at);
            }
            None => self.values.push(value.to_owned()),
        }
        if !self.on() {
            self.not = false;
        }
    }

    pub fn how(&self) -> &'static str {
        match (self.not, self.values.len()) {
            (false, ..=1) => "is",
            (false, _) => "is any of",
            (true, _) => "is not",
        }
    }
}

// What a row or card says beside its title.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Fact {
    Status,
    Project,
    Subtasks,
    Created,
}

impl Fact {
    pub const EACH: [Self; 4] = [Self::Status, Self::Project, Self::Subtasks, Self::Created];

    pub fn label(self) -> &'static str {
        match self {
            Self::Status => "Status",
            Self::Project => "Project",
            Self::Subtasks => "Sub-tasks",
            Self::Created => "Created",
        }
    }
}

// How the Projects page lists them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Listing {
    pub grouped: bool,
    pub by_name: bool,
    pub completed: bool,
    pub tasks: bool,
    pub status: bool,
}

impl Default for Listing {
    fn default() -> Self {
        Self {
            grouped: false,
            by_name: false,
            completed: true,
            tasks: true,
            status: true,
        }
    }
}

// A line of that page, with the place of its project in the list.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ProjectLine {
    Head(State, usize),
    Project(usize),
}

pub fn state_key(state: State) -> String {
    format!("projects:{}", state.label())
}

impl Listing {
    pub fn lines(&self, list: &[Project], folded: &[String]) -> Vec<ProjectLine> {
        let mut at: Vec<usize> = (0..list.len())
            .filter(|i| self.completed || !list[*i].is_done())
            .collect();
        if self.by_name {
            at.sort_by_cached_key(|i| list[*i].name.to_lowercase());
        }
        if !self.grouped {
            return at.into_iter().map(ProjectLine::Project).collect();
        }
        let mut lines = Vec::new();
        for state in [State::Going, State::Todo, State::Done] {
            let of: Vec<usize> = at
                .iter()
                .copied()
                .filter(|i| list[*i].progress.state == state)
                .collect();
            if of.is_empty() {
                continue;
            }
            lines.push(ProjectLine::Head(state, of.len()));
            if !folded.contains(&state_key(state)) {
                lines.extend(of.into_iter().map(ProjectLine::Project));
            }
        }
        lines
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub tab: Tab,
    // Cards in columns in place of the list.
    pub columns: bool,
    pub grouping: Grouping,
    pub ordering: Ordering,
    pub completed: Completed,
    pub subtasks: bool,
    // Also the groups and columns without a task.
    pub empty: bool,
    pub facts: Vec<Fact>,
    pub status: Pass,
    // By name, "" for the tasks without a project.
    pub projects: Pass,
    // The groups that are closed, by their key.
    pub folded: Vec<String>,
    // The group of cancelled tasks is open. It starts closed.
    pub canceled: bool,
    pub listing: Listing,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            tab: Tab::default(),
            columns: false,
            grouping: Grouping::default(),
            ordering: Ordering::default(),
            completed: Completed::default(),
            subtasks: true,
            empty: false,
            facts: Fact::EACH.to_vec(),
            status: Pass::default(),
            projects: Pass::default(),
            folded: Vec::new(),
            canceled: false,
            listing: Listing::default(),
        }
    }
}

impl Look {
    // The tasks of one project, "" for those without.
    pub fn of_project(name: &str) -> Self {
        Self {
            facts: vec![Fact::Status, Fact::Subtasks, Fact::Created],
            projects: Pass {
                not: false,
                values: vec![name.to_owned()],
            },
            ..Self::default()
        }
    }

    // One that cannot be read, such as of a version before this, is the first one.
    pub fn read(text: Option<&str>) -> Self {
        text.and_then(|t| serde_json::from_str(t).ok()).unwrap_or_default()
    }

    pub fn shows(&self, fact: Fact) -> bool {
        self.facts.contains(&fact)
    }

    pub fn filtered(&self) -> bool {
        self.status.on() || self.projects.on()
    }

    pub fn clear(&mut self) {
        self.status = Pass::default();
        self.projects = Pass::default();
    }

    // The filter that stands last goes.
    pub fn drop_last(&mut self) {
        if self.projects.on() {
            self.projects = Pass::default();
        } else {
            self.status = Pass::default();
        }
    }

    // The display options are not those a Mac starts with.
    pub fn changed(&self) -> bool {
        let first = Self {
            tab: self.tab,
            status: self.status.clone(),
            projects: self.projects.clone(),
            folded: self.folded.clone(),
            canceled: self.canceled,
            listing: self.listing.clone(),
            ..Self::default()
        };
        *self != first
    }

    pub fn reset(&mut self) {
        *self = Self {
            tab: self.tab,
            status: std::mem::take(&mut self.status),
            projects: std::mem::take(&mut self.projects),
            folded: std::mem::take(&mut self.folded),
            canceled: self.canceled,
            listing: std::mem::take(&mut self.listing),
            ..Self::default()
        };
    }

    pub fn is_open(&self, group: &Group) -> bool {
        match group.by {
            By::Status(CANCELED) => self.canceled,
            _ => !self.folded.contains(&group.key()),
        }
    }

    pub fn fold(&mut self, group: &Group) {
        let key = group.key();
        if group.by == By::Status(CANCELED) {
            self.canceled = !self.canceled;
        } else if let Some(at) = self.folded.iter().position(|k| *k == key) {
            self.folded.remove(at);
        } else {
            self.folded.push(key);
        }
    }

    // In this view, before the filters.
    fn in_view(&self, c: &Card, now: i64) -> bool {
        self.tab.has(c.column)
            && (self.subtasks || c.parent.is_none())
            && (!matches!(c.column, "done" | CANCELED) || self.completed.has(c, now))
    }

    pub fn passes(&self, c: &Card) -> bool {
        self.status.has(c.column) && self.projects.has(c.project.as_deref().unwrap_or_default())
    }

    // How many tasks of this view the filters hide.
    pub fn hidden(&self, cards: &[Card], now: i64) -> usize {
        let hidden = |c: &&Card| self.in_view(c, now) && !self.passes(c);
        cards.iter().filter(hidden).count()
    }

    fn sort(&self, cards: &mut [Card]) {
        sort_cards(cards);
        match self.ordering {
            Ordering::Manual => {}
            Ordering::Title => cards.sort_by_cached_key(|c| c.title.to_lowercase()),
            Ordering::Created => cards.sort_by_key(|c| std::cmp::Reverse(c.made)),
        }
    }

    // The tasks of each column that show.
    pub fn cards(&self, cards: &[Card], now: i64) -> Vec<(&'static str, Vec<Card>)> {
        let column = |col: &'static str| {
            let of = cards.iter().filter(|c| c.column == col);
            let mut of: Vec<Card> = of.filter(|c| self.in_view(c, now) && self.passes(c)).cloned().collect();
            self.sort(&mut of);
            (col, of)
        };
        COLUMNS.into_iter().map(column).collect()
    }

    // Whether a column shows. While a card is dragged those without a task do too.
    pub fn lane(&self, col: &str, n: usize, dragging: bool) -> bool {
        n > 0 || (self.tab.has(col) && self.status.has(col) && (self.empty || dragging))
    }

    // The same tasks as the groups of the list.
    pub fn groups(&self, columns: &[(&'static str, Vec<Card>)], projects: &[String]) -> Vec<Group> {
        let of = |col: &'static str| {
            let of = columns.iter().filter(move |(c, _)| *c == col);
            of.flat_map(|(_, cards)| cards).cloned()
        };
        let mut groups: Vec<Group> = match self.grouping {
            Grouping::Status => LIST
                .iter()
                .filter(|col| self.tab.has(col) && self.status.has(col))
                .map(|col| Group {
                    by: By::Status(col),
                    cards: of(col).collect(),
                })
                .collect(),
            Grouping::Project => {
                let all: Vec<Card> = LIST.iter().flat_map(|col| of(col)).collect();
                let names = projects.iter().map(String::as_str).chain([""]);
                // A cancelled task can name a project that is gone.
                let place = |c: &Card| c.project.clone().filter(|p| projects.contains(p)).unwrap_or_default();
                names
                    .filter(|name| self.projects.has(name))
                    .map(|name| Group {
                        by: By::Project(name.to_owned()),
                        cards: all.iter().filter(|c| place(c) == name).cloned().collect(),
                    })
                    .collect()
            }
            Grouping::None => vec![Group {
                by: By::Nothing,
                cards: LIST.iter().flat_map(|col| of(col)).collect(),
            }],
        };
        if self.grouping != Grouping::Status && self.ordering != Ordering::Manual {
            groups.iter_mut().for_each(|g| self.sort(&mut g.cards));
        }
        groups.retain(|g| self.empty || !g.cards.is_empty());
        groups
    }
}

// What the tasks of a group have in common.
#[derive(Clone, Debug, PartialEq)]
pub enum By {
    Status(&'static str),
    Project(String),
    Nothing,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub by: By,
    pub cards: Vec<Card>,
}

impl Group {
    pub fn key(&self) -> String {
        match &self.by {
            By::Status(col) => format!("status:{col}"),
            By::Project(name) => format!("project:{name}"),
            By::Nothing => "all".to_owned(),
        }
    }
}
