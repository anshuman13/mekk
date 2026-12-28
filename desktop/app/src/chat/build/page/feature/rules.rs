// How far each feature of a build and each of its tasks is, and whether it can be paused. The phone has the same in
// FeatureLogic.kt.
use crate::chat::build::plain_name;
use crate::protocol::{
    BuildPart, BuildScreen, BuildState, BuildStep, BuildTask, BuildView, FeatureState, NotBuilt, TaskState,
};

pub const PLANNED: &str = "Plan";
const BUILD: &str = "Build";
const REVIEW: &str = "Review";
const FIX_WAITING: &str = "Fix waiting";
// The kind of a search for more work.
pub const LOOK: &str = "look";
pub const LOOKING: &str = "Looking for more work";
// The kind of the plan of a feature.
const PLAN: &str = "plan";
// The checks and reviews have the places over it.
pub const STEP_FROM: u32 = 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    Waiting,
    Working,
    // A plan the build found is made ready.
    Planning,
    NeedsYou,
    NotBuilt,
    Done,
}

// A row of the feature's list. word: only for what goes on, is paused, left out, waits for its fix or needs you.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkRow {
    pub n: u32,
    pub name: String,
    pub mark: Mark,
    pub word: Option<&'static str>,
}

// A row of the build's list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeatureRow {
    pub id: String,
    pub name: String,
    pub mark: Mark,
    pub word: Option<&'static str>,
}

// The mark of a row in words, where it has no word of its own.
pub fn status(mark: Mark, word: Option<&'static str>) -> &'static str {
    word.unwrap_or(match mark {
        Mark::Waiting => "Waiting",
        Mark::Working => "Building",
        Mark::Planning => "Planning",
        Mark::NeedsYou => "Needs you",
        Mark::NotBuilt => "Not built",
        Mark::Done => "Done",
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hold {
    Pause,
    Resume,
}

pub fn over(view: &BuildView) -> bool {
    super::super::rules::over(view.sum.state)
}

// A build with one feature opens on it.
pub fn only_feature(view: &BuildView) -> Option<&BuildPart> {
    match view.parts.as_slice() {
        [one] => Some(one),
        _ => None,
    }
}

// The only feature has the name of the build.
pub fn feature_name<'a>(view: &'a BuildView, part: &'a BuildPart) -> &'a str {
    if view.parts.len() == 1 || part.name.is_empty() {
        &view.sum.title
    } else {
        &part.name
    }
}

// asks: something of it waits for you.
fn row(n: u32, name: &str, state: TaskState, asks: bool, word: Option<&'static str>) -> WorkRow {
    let (mark, word) = match state {
        _ if asks => (Mark::NeedsYou, Some("Needs you")),
        TaskState::Blocked => (Mark::NeedsYou, Some("Needs you")),
        TaskState::Done => (Mark::Done, None),
        TaskState::Aside => (Mark::NotBuilt, word),
        TaskState::Paused | TaskState::Waiting => (Mark::Waiting, word),
        _ if word.is_some() => (Mark::Working, word),
        _ => (Mark::Waiting, None),
    };
    let name = name.to_owned();
    WorkRow { n, name, mark, word }
}

// None for a task that has not started.
fn task_word(state: TaskState) -> Option<&'static str> {
    match state {
        TaskState::Waiting | TaskState::Unknown => None,
        TaskState::Building => Some("Building"),
        TaskState::Paused => Some("Paused"),
        TaskState::Ready => Some("Waits for its merge"),
        TaskState::Merging => Some("Merging"),
        TaskState::Checking => Some("Testing"),
        TaskState::Blocked => Some("Needs you"),
        TaskState::Aside => Some("Left out"),
        TaskState::Done => Some("Done"),
    }
}

fn missing_word(it: &NotBuilt) -> &'static str {
    if it.removed {
        "Removed"
    } else if it.out {
        "Left out"
    } else {
        "Not built"
    }
}

fn mends(t: &BuildTask) -> Option<u32> {
    t.fix.as_ref()?.task
}

// The fix a task waits for.
fn open_fix(view: &BuildView, n: u32) -> Option<&BuildTask> {
    let mut fixes = view.tasks.iter().rev();
    fixes.find(|t| mends(t) == Some(n) && t.state != TaskState::Done)
}

// The task whose row and page a fix has, else the place itself.
pub fn home_of(view: &BuildView, n: u32) -> u32 {
    let task = view.tasks.iter().find(|t| t.n == n);
    task.and_then(mends).unwrap_or(n)
}

// The feature a step is of.
fn stepped_at(view: &BuildView, n: u32) -> Option<(&BuildPart, &BuildStep)> {
    let step = view.steps.iter().find(|s| s.n == n)?;
    let part = view.parts.iter().find(|p| step.feature.as_ref() == Some(&p.id))?;
    Some((part, step))
}

// The feature a check or review is of. They have one page.
pub fn reviewed_at(view: &BuildView, n: u32) -> Option<&BuildPart> {
    let (part, step) = stepped_at(view, n)?;
    (step.kind != PLAN).then_some(part)
}

// The feature whose plan this is.
pub fn planned_at(view: &BuildView, n: u32) -> Option<&BuildPart> {
    let (part, step) = stepped_at(view, n)?;
    (step.kind == PLAN).then_some(part)
}

// The feature whose Build page this task has: the one that builds it whole, or its first group.
pub fn whole_at(view: &BuildView, n: u32) -> Option<&BuildPart> {
    let part = view.parts.iter().find(|p| p.tasks.contains(&n))?;
    (part.whole && first_of(view, part).is_some_and(|t| t.n == n)).then_some(part)
}

fn first_of<'a>(view: &'a BuildView, part: &BuildPart) -> Option<&'a BuildTask> {
    tasks_of(view, part).into_iter().find(|t| t.fix.is_none())
}

// The step whose page has the row of this one: a fix is on that of the review, and the other groups and what you added
// later on the build's.
pub fn step_over(view: &BuildView, n: u32) -> Option<(u32, &'static str)> {
    let task = view.tasks.iter().find(|t| t.n == n)?;
    let part = view.parts.iter().find(|p| p.whole && p.tasks.contains(&n))?;
    if whole_at(view, n).is_some() {
        return None;
    }
    if task.fix.is_some() {
        return feature_steps(view, part).next_back().map(|s| (s.n, REVIEW));
    }
    first_of(view, part).map(|t| (t.n, BUILD))
}

// The feature a task or step is of. The recap is of none.
pub fn feature_of(view: &BuildView, n: u32) -> Option<&BuildPart> {
    let own = view.parts.iter().find(|p| p.tasks.contains(&n));
    own.or_else(|| Some(stepped_at(view, n)?.0))
}

// Whose agent works on it: that of its fix while there is one, and the review's for its check.
pub fn agent_at(view: &BuildView, n: u32) -> u32 {
    if let Some(part) = reviewed_at(view, n) {
        let review = feature_steps(view, part).rev().find(|s| s.kind == "review");
        return review.map_or(n, |s| s.n);
    }
    // The one that built the feature goes on with its fixes.
    if let Some(part) = whole_at(view, n) {
        let open = tasks_of(view, part).into_iter().rev();
        let mut open = open.filter(|t| !t.tries.is_empty() && t.state != TaskState::Done);
        return open.next().map_or(n, |t| t.n);
    }
    open_fix(view, home_of(view, n)).map_or(n, |t| t.n)
}

// The screens of a task that are built again.
pub fn sent_back(view: &BuildView, n: u32) -> Vec<&BuildScreen> {
    let fixes = |n: &u32| view.tasks.iter().any(|t| t.n == *n && t.fix.is_some());
    let own = |s: &&BuildScreen| s.back.is_some() && s.tasks.iter().rfind(|n| !fixes(n)) == Some(&n);
    view.screens.iter().filter(own).collect()
}

fn fix_word(state: TaskState) -> Option<&'static str> {
    match state {
        TaskState::Paused | TaskState::Aside => task_word(state),
        TaskState::Waiting => Some(FIX_WAITING),
        _ => Some("Fixing"),
    }
}

fn task_row(view: &BuildView, t: &BuildTask, asks: &[u32]) -> WorkRow {
    let name = t.group.as_deref().unwrap_or_else(|| plain_name(&t.text));
    let fix = open_fix(view, t.n);
    let asked = asks.contains(&t.n) || fix.is_some_and(|f| asks.contains(&f.n));
    if let Some(missing) = fix.unwrap_or(t).not_built.as_ref().filter(|_| !asked) {
        let word = if fix.is_some() && !missing.out {
            "Not fixed"
        } else {
            missing_word(missing)
        };
        return WorkRow {
            n: t.n,
            name: name.to_owned(),
            mark: Mark::NotBuilt,
            word: Some(word),
        };
    }
    // Only a finished task waits for a fix of a screen that was sent back.
    if fix.is_none() && (t.state != TaskState::Done || sent_back(view, t.n).is_empty()) {
        return row(t.n, name, t.state, asked, task_word(t.state));
    }
    let state = fix.map_or(TaskState::Waiting, |f| f.state);
    row(t.n, name, state, asked, fix_word(state))
}

fn tasks_of<'a>(view: &'a BuildView, part: &BuildPart) -> Vec<&'a BuildTask> {
    let task = |n: &u32| view.tasks.iter().find(|t| t.n == *n);
    part.tasks.iter().filter_map(task).collect()
}

// The checks and reviews of a feature.
pub fn feature_steps<'a>(view: &'a BuildView, part: &'a BuildPart) -> impl DoubleEndedIterator<Item = &'a BuildStep> {
    let own =
        move |s: &&BuildStep| s.feature.as_ref() == Some(&part.id) && matches!(s.kind.as_str(), "check" | "review");
    view.steps.iter().filter(own)
}

fn step_row(view: &BuildView, s: &BuildStep, asks: bool, name: &str) -> WorkRow {
    let (state, word) = match s.state.as_str() {
        "done" => (TaskState::Done, "Done"),
        "blocked" => (TaskState::Blocked, "Needs you"),
        _ if view.sum.state == BuildState::Paused => (TaskState::Paused, "Paused"),
        _ => (TaskState::Building, step_word(&s.kind)),
    };
    row(s.n, name, state, asks, Some(word))
}

fn step_word(kind: &str) -> &'static str {
    match kind {
        PLAN => "Planning",
        "check" => "Testing",
        "review" => "Reviewing",
        LOOK => "Looking",
        _ => "Running",
    }
}

// The check and the review of a feature are one row. It waits while something is fixed, and looks again after that.
fn review_row(view: &BuildView, part: &BuildPart, asks: &[u32]) -> Option<WorkRow> {
    let step = feature_steps(view, part).next_back()?;
    let ended = |t: &BuildTask| matches!(t.state, TaskState::Done | TaskState::Aside);
    let fixing = || tasks_of(view, part).iter().any(|t| t.fix.is_some() && !ended(t));
    if step.state == "done" && !over(view) && fixing() {
        return Some(row(step.n, REVIEW, TaskState::Waiting, false, None));
    }
    Some(step_row(view, step, asks.contains(&step.n), REVIEW))
}

// A step of a feature on its page. under: how much of it there is, such as "2 of 3 tasks". Its row has no place before
// it starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepRow {
    pub row: WorkRow,
    pub under: String,
}

fn counted(n: usize, one: &str, more: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { more })
}

// One that has not run. After the end of the build it does not come anymore.
fn unstarted(view: &BuildView, part: &BuildPart, name: &str) -> WorkRow {
    let gone = part.not_built.as_ref().filter(|m| m.out).map(missing_word);
    let gone = gone.or_else(|| over(view).then_some("Not run"));
    let mark = if gone.is_some() { Mark::NotBuilt } else { Mark::Waiting };
    WorkRow {
        n: 0,
        name: name.to_owned(),
        mark,
        word: gone,
    }
}

fn plan_row(view: &BuildView, part: &BuildPart, asks: &[u32]) -> StepRow {
    let own = |s: &&BuildStep| s.kind == PLAN && s.feature.as_ref() == Some(&part.id);
    let step = view.steps.iter().rfind(own);
    let drawn = |s: &&BuildScreen| part.screens.contains(&s.id) && s.drawing.is_some();
    let sketches = view.screens.iter().filter(drawn).count();
    StepRow {
        row: step.map_or_else(
            || unstarted(view, part, PLANNED),
            |s| step_row(view, s, asks.contains(&s.n), PLANNED),
        ),
        under: match sketches {
            0 => String::new(),
            n => counted(n, "sketch", "sketches"),
        },
    }
}

// The first task that is not done says how the build of a feature is.
fn built_row(view: &BuildView, part: &BuildPart, asks: &[u32]) -> StepRow {
    let tasks = tasks_of(view, part);
    let own = tasks.iter().filter(|t| mends(t).is_none());
    let mut rows = own.clone().map(|t| {
        let row = task_row(view, t, asks);
        let going = matches!(row.mark, Mark::Working | Mark::Waiting) && t.fix.is_some() && t.not_built.is_none();
        let word = if going { fix_word(t.state) } else { row.word };
        WorkRow { word, ..row }
    });
    let first = first_of(view, part).map(|t| t.n);
    let row = rows.clone().find(|r| r.mark != Mark::Done).or_else(|| rows.next());
    let pieces = own
        .filter(|t| t.fix.is_none())
        .flat_map(|t| match t.subtasks.as_slice() {
            [] => vec![t.state == TaskState::Done],
            all => all.iter().map(|s| s.done).collect(),
        });
    let pieces: Vec<bool> = pieces.collect();
    let done = pieces.iter().filter(|done| **done).count();
    StepRow {
        row: row.zip(first).map_or_else(
            || unstarted(view, part, BUILD),
            |(row, n)| WorkRow {
                n,
                name: BUILD.into(),
                ..row
            },
        ),
        under: match pieces.len() {
            0 | 1 => String::new(),
            n if n == done => counted(n, "task", "tasks"),
            n => format!("{done} of {n} tasks"),
        },
    }
}

// The plan, build and review of a feature that has its own file.
pub fn step_rows(view: &BuildView, part: &BuildPart, asks: &[u32]) -> Vec<StepRow> {
    let plan = part.design.then(|| plan_row(view, part, asks));
    let review = StepRow {
        row: review_row(view, part, asks).unwrap_or_else(|| unstarted(view, part, REVIEW)),
        under: String::new(),
    };
    plan.into_iter().chain([built_row(view, part, asks), review]).collect()
}

// The groups of a feature's tasks, each with how far it is. None when one agent builds them all.
pub fn group_rows<'a>(view: &'a BuildView, part: &BuildPart, asks: &[u32]) -> Vec<(&'a BuildTask, WorkRow)> {
    let own = tasks_of(view, part).into_iter().filter(|t| t.group.is_some());
    own.map(|t| (t, task_row(view, t, asks))).collect()
}

// What the review sent back to the build, and what you added to it later.
pub fn later_rows(view: &BuildView, part: &BuildPart, asks: &[u32], fixes: bool) -> Vec<WorkRow> {
    let first = first_of(view, part).map(|t| t.n);
    let tasks = tasks_of(view, part).into_iter();
    let own =
        tasks.filter(|t| mends(t).is_none() && t.fix.is_some() == fixes && t.group.is_none() && Some(t.n) != first);
    own.map(|t| task_row(view, t, asks)).collect()
}

// What the reviews of a feature fixed themselves.
pub fn fixed_in(view: &BuildView, part: &BuildPart) -> Vec<String> {
    feature_steps(view, part)
        .flat_map(|s| s.fixed.iter().cloned())
        .collect()
}

// Its steps, or its tasks and then its review while that goes on or asks. asks: the places of what waits for you.
pub fn work_rows(view: &BuildView, part: &BuildPart, asks: &[u32]) -> Vec<WorkRow> {
    if part.whole {
        return step_rows(view, part, asks).into_iter().map(|s| s.row).collect();
    }
    let tasks = tasks_of(view, part).into_iter().filter(|t| mends(t).is_none());
    let review = if over(view) { None } else { review_row(view, part, asks) };
    let review = review.filter(|r| r.mark != Mark::Done);
    tasks.map(|t| task_row(view, t, asks)).chain(review).collect()
}

// One of them, on its own page.
pub fn work_row(view: &BuildView, n: u32, asks: &[u32]) -> Option<WorkRow> {
    if let Some(part) = whole_at(view, n) {
        return Some(built_row(view, part, asks).row);
    }
    if let Some(t) = view.tasks.iter().find(|t| t.n == n) {
        return Some(task_row(view, t, asks));
    }
    if let Some(part) = reviewed_at(view, n) {
        return review_row(view, part, asks);
    }
    if let Some(part) = planned_at(view, n) {
        return Some(plan_row(view, part, asks).row);
    }
    let step = view.steps.iter().find(|s| s.n == n)?;
    let name = if step.kind == LOOK { LOOKING } else { &step.name };
    Some(step_row(view, step, asks.contains(&n), name))
}

// The tasks a task comes after.
pub fn rows_before(view: &BuildView, n: u32, asks: &[u32]) -> Vec<WorkRow> {
    let Some(task) = view.tasks.iter().find(|t| t.n == n) else {
        return Vec::new();
    };
    let before = view.tasks.iter().filter(|t| task.after.contains(&t.n));
    before.map(|t| task_row(view, t, asks)).collect()
}

// Why nothing goes on with a feature that is not all built.
fn stuck_on<'a>(part: &'a BuildPart, rows: &[WorkRow]) -> Option<&'a NotBuilt> {
    let works = rows.iter().any(|r| r.mark == Mark::Working);
    part.not_built.as_ref().filter(|_| !works)
}

// What goes on in a feature that runs. Its check or review stands last, once its tasks are over.
fn doing(rows: &[WorkRow], whole: bool) -> (Mark, &'static str) {
    let step = rows.iter().find(|r| whole && r.mark == Mark::Working);
    if let Some(word) = step.and_then(|r| r.word) {
        return (Mark::Working, word);
    }
    let review = rows.iter().rfind(|r| r.n > STEP_FROM);
    if let Some(word) = review.filter(|r| r.mark == Mark::Working).and_then(|r| r.word) {
        return (Mark::Working, word);
    }
    if rows.iter().any(|r| r.word == Some("Fixing")) {
        return (Mark::Working, "Fixing");
    }
    // Its fix comes after what another feature builds now.
    if review.is_some() && !rows.iter().any(|r| r.mark == Mark::Working) {
        return (Mark::Waiting, FIX_WAITING);
    }
    (Mark::Working, "Building")
}

fn feature_row(view: &BuildView, part: &BuildPart, asks: &[u32]) -> FeatureRow {
    let rows = work_rows(view, part, asks);
    let (mark, word) = if rows.iter().any(|r| r.mark == Mark::NeedsYou) {
        (Mark::NeedsYou, Some("Needs you"))
    } else {
        match (part.state, stuck_on(part, &rows)) {
            (FeatureState::Done, _) => (Mark::Done, None),
            (FeatureState::Paused, _) => (Mark::Waiting, Some("Paused")),
            (_, Some(missing)) => (Mark::NotBuilt, Some(missing_word(missing))),
            (FeatureState::Running, None) => {
                let (mark, word) = doing(&rows, part.whole);
                (mark, Some(word))
            }
            _ => (Mark::Waiting, None),
        }
    };
    FeatureRow {
        id: part.id.clone(),
        name: feature_name(view, part).to_owned(),
        mark,
        word,
    }
}

// Every feature you asked for.
pub fn feature_rows(view: &BuildView, asks: &[u32]) -> Vec<FeatureRow> {
    let own = view.parts.iter().filter(|p| p.found.is_none());
    own.map(|p| feature_row(view, p, asks)).collect()
}

// What the build found by itself. planning: the slug of the chat's plan that is made ready now.
pub fn found_rows(view: &BuildView, asks: &[u32], planning: Option<&str>) -> Vec<FeatureRow> {
    let found = view.parts.iter().filter_map(|p| Some((p, p.found.as_ref()?)));
    let rows = found.map(|(part, found)| {
        let Some(plan) = found.plan.as_deref() else {
            return feature_row(view, part, asks);
        };
        let (mark, word) = match &part.not_built {
            Some(missing) => (Mark::NotBuilt, missing_word(missing)),
            None if planning == Some(plan) => (Mark::Planning, "Planning"),
            None => (Mark::Waiting, "Plan ready"),
        };
        FeatureRow {
            id: part.id.clone(),
            name: part.name.clone(),
            mark,
            word: Some(word),
        }
    });
    rows.collect()
}

// The search for more work, while it goes on.
pub fn look_row(view: &BuildView, asks: &[u32]) -> Option<WorkRow> {
    let step = view.steps.iter().rfind(|s| s.kind == LOOK && s.state != "done")?;
    (!over(view)).then(|| step_row(view, step, asks.contains(&step.n), LOOKING))
}

// The steps of no feature, such as the recap at the end.
pub fn build_rows(view: &BuildView, asks: &[u32]) -> Vec<WorkRow> {
    if over(view) {
        return Vec::new();
    }
    let open = |s: &&BuildStep| s.feature.is_none() && s.kind != LOOK && s.state != "done";
    let steps = view.steps.iter().filter(open);
    steps.map(|s| step_row(view, s, asks.contains(&s.n), &s.name)).collect()
}

// Pause or Resume on the feature's page. asks: a question stands there, and only its answer goes on with it.
pub fn hold(view: &BuildView, part: &BuildPart, asks: bool) -> Option<Hold> {
    let stuck = || stuck_on(part, &work_rows(view, part, &[])).is_some();
    match part.state {
        _ if over(view) => None,
        FeatureState::Done => None,
        FeatureState::Paused => Some(Hold::Resume),
        _ if asks || stuck() => None,
        _ => Some(Hold::Pause),
    }
}
