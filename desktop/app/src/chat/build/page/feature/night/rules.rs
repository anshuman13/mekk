// What the page says of a build with a stop time, and of what was not built. The phone has the same in NightLogic.kt.
use super::super::rules::LOOK;
use crate::chat::build::page::plan::sentence;
use crate::chat::build::plain_name;
use crate::protocol::{BuildPart, BuildProblem, BuildState, BuildTask, BuildView, FeatureState, NotBuilt};
use crate::time::{clock, local};

const REST: &str = "build_rest";
const OUT: &str = "set_aside";
const DAY_MS: i64 = 86_400_000;

// It runs by itself until its stop time.
pub fn is_night(view: &BuildView, now: i64) -> bool {
    view.sum.state == BuildState::Running && view.why.is_none() && view.until.is_some_and(|at| at > now)
}

// How long it runs, or why it ended or does not go on.
pub fn night_line(view: &BuildView, now: i64) -> Option<String> {
    let runs = || view.until.filter(|_| is_night(view, now));
    let why = view.why.clone();
    why.or_else(|| runs().map(|at| format!("Runs until {}", clock(at))))
}

// The page of the search for more work, whichever search it was.
pub fn look_at(view: &BuildView) -> Option<u32> {
    view.steps.iter().rfind(|s| s.kind == LOOK).map(|s| s.n)
}

// What Leave it out takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Of {
    Feature(String),
    Task(u32),
}

// Something that was not built, with its card. out: you can leave it out. again: the button that goes on with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Missing {
    pub of: Of,
    pub name: String,
    pub title: &'static str,
    pub text: String,
    pub out: bool,
    pub again: Option<&'static str>,
}

// What waits for you after the questions, in the order of its cards.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Waiting<'a> {
    pub missing: Vec<Missing>,
    pub problems: Vec<&'a BuildProblem>,
}

fn goes_on(from: i64, now: i64) -> String {
    let at = if from - now < DAY_MS {
        clock(from)
    } else {
        local(from).strftime("%A %H:%M").to_string()
    };
    format!("It can go on from {at}.")
}

fn text_of(it: &NotBuilt, now: i64) -> String {
    let from = it.from.map(|at| at as i64).filter(|at| *at > now);
    let from = from.map(|at| goes_on(at, now)).unwrap_or_default();
    format!("{} {from}", sentence(&it.why)).trim().to_owned()
}

fn goes_again(it: &NotBuilt) -> bool {
    it.acts.iter().any(|a| a == REST)
}

// Build the rest takes everything that was not built, so it is only Retry when this is all of it.
fn again_label(view: &BuildView, it: &NotBuilt, tried: bool) -> Option<&'static str> {
    let open = view.parts.iter().filter_map(|p| p.not_built.as_ref());
    let alone = open.filter(|x| goes_again(x)).count() <= 1;
    goes_again(it).then_some(if tried && alone { "Retry" } else { "Build the rest" })
}

fn missing(it: Option<&NotBuilt>) -> Option<&NotBuilt> {
    it.filter(|x| !x.out)
}

pub fn missing_feature(view: &BuildView, part: &BuildPart, now: i64) -> Option<Missing> {
    let it = missing(part.not_built.as_ref())?;
    let own = view.tasks.iter().filter(|t| part.tasks.contains(&t.n));
    let left: Vec<&BuildTask> = own.filter(|t| missing(t.not_built.as_ref()).is_some()).collect();
    let fixes = !left.is_empty() && left.iter().all(|t| t.fix.is_some());
    Some(Missing {
        of: Of::Feature(part.id.clone()),
        name: part.name.clone(),
        title: if fixes {
            "This feature was not fixed"
        } else {
            "This feature was not built"
        },
        text: text_of(it, now),
        out: it.acts.iter().any(|a| a == OUT),
        again: again_label(view, it, left.iter().any(|t| !t.tries.is_empty())),
    })
}

pub fn missing_task(view: &BuildView, task: &BuildTask, now: i64) -> Option<Missing> {
    let it = missing(task.not_built.as_ref())?;
    Some(Missing {
        of: Of::Task(task.n),
        name: plain_name(&task.text).to_owned(),
        title: if task.fix.is_some() {
            "This was not fixed"
        } else {
            "This task was not built"
        },
        text: text_of(it, now),
        out: it.acts.iter().any(|a| a == OUT),
        again: again_label(view, it, !task.tries.is_empty()),
    })
}

// Those the page of the build leads you through: the ones that can go on now. The others say why on their own page.
// asked: the ids of the features whose question comes first.
pub fn missing_now(view: &BuildView, asked: &[&str], now: i64) -> Vec<Missing> {
    let free = view.parts.iter().filter(|p| !asked.contains(&p.id.as_str()));
    let all = free.filter_map(|p| missing_feature(view, p, now));
    all.filter(|m| m.again.is_some()).collect()
}

// What the search did with a thing it found.
pub fn did_with(part: &BuildPart) -> &'static str {
    if part.found.as_ref().is_some_and(|f| f.plan.is_some()) {
        "A new feature, so only the plan was written."
    } else if part.not_built.as_ref().is_some_and(|n| n.removed) {
        "A small change that you removed."
    } else if part.state == FeatureState::Done {
        "A small change, so it was built."
    } else if part.not_built.is_some() {
        "A small change, but it was not built."
    } else {
        "A small change, so it is being built."
    }
}
