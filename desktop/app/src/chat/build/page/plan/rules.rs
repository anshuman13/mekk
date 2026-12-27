// What stands on the page of a plan, and where you are on it. The phone has the same in PlanLogic.kt.
use crate::protocol::{BuildPlan, DesignVersion, NightQuestion, PlanPart, PlanScreen, PlanTask};

// What you opened over the page, the last one on top.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Opened {
    // By the id of its part.
    Feature(String),
    // By its place.
    Task(u32),
    // By the id of its screen.
    Picture(String),
}

// A feature is a part of the plan.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum At<'a> {
    // The list of a plan with several.
    Features,
    Feature(&'a PlanPart),
    Task(&'a PlanPart, &'a PlanTask),
    Picture(&'a PlanPart, &'a PlanScreen),
}

fn find<'a>(plan: &'a BuildPlan, opened: &Opened) -> Option<At<'a>> {
    plan.parts.iter().find_map(|part| match opened {
        Opened::Feature(id) => (part.id == *id).then_some(At::Feature(part)),
        Opened::Task(n) => part.tasks.iter().find(|t| t.n == *n).map(|t| At::Task(part, t)),
        Opened::Picture(id) => part.screens.iter().find(|s| s.id == *id).map(|s| At::Picture(part, s)),
    })
}

// What is opened as far as the plan still has it, since the chat can write the plan again.
pub fn there<'a>(plan: &BuildPlan, opened: &'a [Opened]) -> &'a [Opened] {
    let n = opened.iter().take_while(|o| find(plan, o).is_some()).count();
    &opened[..n]
}

// A plan with one feature opens on it.
pub fn at<'a>(plan: &'a BuildPlan, opened: &[Opened]) -> At<'a> {
    let top = || match plan.parts.as_slice() {
        [one] => At::Feature(one),
        _ => At::Features,
    };
    let last = there(plan, opened).last().and_then(|o| find(plan, o));
    last.unwrap_or_else(top)
}

// The only feature has the name of the plan.
pub fn feature_name<'a>(plan: &'a BuildPlan, part: &'a PlanPart) -> &'a str {
    if plan.parts.len() == 1 { &plan.title } else { &part.name }
}

// The way from the plan to the page on show, which is the last. Each has what is open on it.
pub fn way_to<'a>(plan: &'a BuildPlan, opened: &[Opened]) -> Vec<(&'a str, Vec<Opened>)> {
    let mut way = vec![(plan.title.as_str(), Vec::new())];
    let mut under = Vec::new();
    for o in there(plan, opened) {
        let (name, part) = match find(plan, o) {
            Some(At::Feature(part)) => (part.name.as_str(), None),
            Some(At::Task(part, task)) => (task.name.as_str(), Some(part)),
            Some(At::Picture(part, screen)) => (screen.name.as_str(), Some(part)),
            _ => continue,
        };
        // One that was opened from the plan itself still belongs to its feature.
        if let Some(part) = part.filter(|_| under.is_empty() && plan.parts.len() > 1) {
            under.push(Opened::Feature(part.id.clone()));
            way.push((part.name.as_str(), under.clone()));
        }
        under.push(o.clone());
        way.push((name, under.clone()));
    }
    way
}

// In the order they are built.
pub fn tasks_of(parts: &[PlanPart]) -> Vec<&PlanTask> {
    let mut tasks: Vec<_> = parts.iter().flat_map(|p| &p.tasks).collect();
    tasks.sort_by_key(|t| t.n);
    tasks
}

// The drawing of a screen in the plan. One that cannot be shown does not count.
pub fn version_of(s: &PlanScreen) -> Option<&DesignVersion> {
    s.versions
        .iter()
        .find(|v| Some(v.version) == s.version && v.problem.is_none())
}

// What a question before the night is about: a question names its feature where there are several, the rest its task.
pub fn asked_by<'a>(plan: &'a BuildPlan, q: &NightQuestion) -> &'a str {
    let part = plan.parts.iter().find(|p| Some(&p.id) == q.part.as_ref());
    let part = part.filter(|_| q.kind == "question" && plan.parts.len() > 1);
    let task = || plan.parts.iter().flat_map(|p| &p.tasks).find(|t| Some(t.n) == q.task);
    let name = part.map(|p| p.name.as_str());
    name.or_else(|| Some(task()?.name.as_str())).unwrap_or_default()
}

// A line under How it behaves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Behaviour {
    pub label: Option<&'static str>,
    pub text: String,
    // What the agent decided by itself, so you may want another.
    pub decision: Option<String>,
}

pub fn sentence(text: &str) -> String {
    let text = text.trim();
    if text.is_empty() || text.ends_with(['.', '!', '?']) {
        text.to_owned()
    } else {
        format!("{text}.")
    }
}

pub fn behaviours(plan: &BuildPlan) -> Vec<Behaviour> {
    let line = |label, text| Behaviour {
        label,
        text,
        decision: None,
    };
    // Each of several features says it on its own page, and so does one with the text you agreed on.
    let notice = match plan.parts.as_slice() {
        [one] if one.spec.is_none() => sentence(&one.notice),
        _ => String::new(),
    };
    let decisions = plan.decisions.iter().map(|d| {
        let words = [sentence(&d.what), sentence(&d.why)];
        Behaviour {
            label: None,
            text: words.join(" ").trim().to_owned(),
            decision: Some(d.what.clone()),
        }
    });
    let note = plan.note.clone().map(|n| line(Some("Good to know"), n));
    let rest = (!plan.untouched.is_empty()).then(|| line(Some("Not touched"), plan.untouched.join(", ")));
    let first = (!notice.is_empty()).then(|| line(None, notice));
    first.into_iter().chain(decisions).chain(note).chain(rest).collect()
}
