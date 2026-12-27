// What Source Control's box says comes next, and what its buttons send to the chat.
// shared: commit-step.json, Android's `CommitLogic.kt`.
use super::rules::{self, Stopped};
use crate::net::{GitNext, GitPush, UnpushedCommit};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Does {
    Init,
    Push,
    PullThenPush,
    Stop,
    // These four ask the chat.
    Fix,
    Solve,
    OpenPr,
    Publish,
    Finish,
    Abort,
    // Shows the open pull request.
    Pr,
    Chat,
}

// What stands under the box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shows {
    Nothing,
    // The line the push printed last.
    Line,
    Tail,
    Commits,
    Torn,
}

pub type Press = (&'static str, Does);

#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub title: String,
    pub under: Option<String>,
    pub main: Option<Press>,
    pub second: Option<Press>,
    pub shows: Shows,
}

fn step(title: impl Into<String>) -> Step {
    Step {
        title: title.into(),
        under: None,
        main: None,
        second: None,
        shows: Shows::Nothing,
    }
}

impl Step {
    fn under(mut self, line: impl Into<String>) -> Self {
        self.under = Some(line.into());
        self
    }
    fn main(mut self, label: &'static str, does: Does) -> Self {
        self.main = Some((label, does));
        self
    }
    fn second(mut self, label: &'static str, does: Does) -> Self {
        self.second = Some((label, does));
        self
    }
    fn shows(mut self, what: Shows) -> Self {
        self.shows = what;
        self
    }
}

fn commits(n: usize) -> String {
    rules::commits(n as i64)
}

fn not_pushed(n: usize) -> String {
    format!("{} {} not pushed", commits(n), if n == 1 { "is" } else { "are" })
}

fn yours(n: usize) -> String {
    match n {
        1 => "Your commit is still".into(),
        n => format!("Your {n} commits are still"),
    }
}

fn others(push: &GitPush) -> &str {
    push.by.as_deref().unwrap_or("others")
}

// The box, or none when there is only something to commit or nothing at all. `files` is how many are listed and `torn`
// how many of them are in conflict.
pub fn next_step(next: &GitNext, files: usize, torn: usize, mac: &str) -> Option<Step> {
    if !next.git {
        return Some(
            step("This folder is not in git")
                .under("With git you can read what changed, undo it and send it to GitHub.")
                .main("Start using git", Does::Init),
        );
    }
    let stopped = next.operation.as_deref().and_then(rules::stopped);
    if stopped.is_some() || torn > 0 {
        return Some(clash(next, stopped, torn));
    }
    if let Some(s) = next.push.as_ref().and_then(|p| pushing(p, mac)) {
        return Some(s);
    }
    if files > 0 {
        return None;
    }
    if next.unpushed > 0 {
        return Some(unsent(next, mac));
    }
    let push = next.push.as_ref().filter(|p| p.state == "done")?;
    let (label, does) = match push.leads.as_deref() {
        Some("pr") => ("Open the pull request", Does::Pr),
        Some("open-pr") => ("Open a pull request", Does::OpenPr),
        _ => ("Back to the chat", Does::Chat),
    };
    let n = push.commits;
    Some(
        step(format!(
            "{} {} on GitHub",
            commits(n),
            if n == 1 { "is" } else { "are" }
        ))
        .under(format!("On the branch {}.", push.branch))
        .main(label, does),
    )
}

fn unsent(next: &GitNext, mac: &str) -> Step {
    let n = next.unpushed;
    if next.remote {
        return step(not_pushed(n)).main("Push", Does::Push).shows(Shows::Commits);
    }
    let title = match n {
        1 => "The first commit is made".into(),
        n => format!("{} are only on {mac}", commits(n)),
    };
    step(title)
        .under("This folder is not on GitHub yet.")
        .main("Ask the chat to put it there", Does::Publish)
}

// Git waits for conflicts to be solved, in the pull before a push, in an operation started elsewhere, or in none.
fn clash(next: &GitNext, stopped: Option<Stopped>, torn: usize) -> Step {
    let pull = next.push.as_ref().filter(|p| p.state == "conflict");
    let solve = if torn == 1 {
        "Ask the chat to solve it"
    } else {
        "Ask the chat to solve them"
    };
    let back = |s: Step| match (stopped, pull) {
        (None, _) => s,
        (Some(_), Some(_)) => s.second("Take the pull back", Does::Abort),
        (Some(_), None) => s.second("Abort", Does::Abort),
    };
    if let Some(s) = stopped.filter(|_| torn == 0) {
        return back(step(rules::stopped_text(s, 0)).main(s.finish, Does::Finish));
    }
    let files = if torn == 1 {
        "1 file".into()
    } else {
        format!("{torn} files")
    };
    let said = match (pull, stopped) {
        (Some(p), _) => {
            let why = match (&p.kept, &p.by, torn) {
                (Some(_), ..) => "Your own text is also in the stash.",
                (None, Some(_), 1) => "Both of you changed it.",
                (None, Some(_), _) => "Both of you changed them.",
                (None, None, 1) => "Both sides changed it.",
                (None, None, _) => "Both sides changed them.",
            };
            let verb = if torn == 1 { "clashes" } else { "clash" };
            step(format!("{files} {verb} with what {} pushed", others(p))).under(format!("{why} Nothing was pushed."))
        }
        (None, Some(s)) => step(rules::stopped_text(s, torn)),
        (None, None) if torn == 1 => step("1 file has a conflict"),
        (None, None) => step(format!("{files} have a conflict")),
    };
    back(said.main(solve, Does::Solve).shows(Shows::Torn))
}

// A push that runs or did not go through.
fn pushing(p: &GitPush, mac: &str) -> Option<Step> {
    let yours = yours(p.commits);
    Some(match p.state.as_str() {
        "running" => step(format!("Pushing {}", commits(p.commits)))
            .under("You can leave this page.")
            .second("Stop", Does::Stop)
            .shows(Shows::Line),
        "check" => step("Nothing was pushed")
            .under(format!("A check failed. {yours} here."))
            .main("Ask for a fix", Does::Fix)
            .second("Push again", Does::Push)
            .shows(Shows::Tail),
        "refused" => step("The push was refused")
            .under(format!("{yours} here."))
            .main("Ask for a fix", Does::Fix)
            .second("Push again", Does::Push)
            .shows(Shows::Tail),
        "behind" => {
            let who = p.by.as_deref().unwrap_or("Others");
            let what = match p.theirs {
                Some(1) => "Their commit comes".to_owned(),
                Some(n) if n > 1 => format!("Their {n} commits come"),
                _ => "Their commits come".to_owned(),
            };
            step(format!("{who} pushed first"))
                .under(format!("{what} in before yours can go out."))
                .main("Pull, then push", Does::PullThenPush)
        }
        "offline" => step("GitHub does not answer")
            .under(format!("{yours} on {mac}."))
            .main("Retry", Does::Push),
        "signin" => step("Not signed in to GitHub")
            .under(format!("{yours} on {mac}. Sign in to GitHub there, then try again."))
            .main("Retry", Does::Push)
            .shows(Shows::Tail),
        _ => return None,
    })
}

// Whether the commit field shows, and whether its button is the filled one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CommitBox {
    Hidden,
    Main,
    // Under another box.
    Plain,
}

pub fn commit_box(next: &GitNext, files: usize, torn: usize, above: bool) -> CommitBox {
    if !next.git || next.operation.is_some() || torn > 0 || files == 0 {
        CommitBox::Hidden
    } else if above {
        CommitBox::Plain
    } else {
        CommitBox::Main
    }
}

// The quiet line with Push, while the filled button is Commit.
pub fn also_push(next: &GitNext, commit: CommitBox) -> Option<String> {
    (commit == CommitBox::Main && next.remote && next.unpushed > 0).then(|| not_pushed(next.unpushed))
}

// The line under a commit that is not pushed.
pub fn commit_line(c: &UnpushedCommit, now: i64) -> String {
    let at = c.at as i64;
    let who = if c.mine {
        "you"
    } else {
        c.author.split(' ').next().unwrap_or_default()
    };
    let when = if crate::time::day_start(at) == crate::time::day_start(now) {
        format!("at {}", crate::time::clock(at))
    } else {
        format!("on {}", crate::time::day(at, now))
    };
    match c.files {
        0 => format!("{who} {when}"),
        1 => format!("1 file, {who} {when}"),
        n => format!("{n} files, {who} {when}"),
    }
}

// What a button sends to the chat. `torn` are the files in conflict.
pub fn chat_text(does: Does, next: &GitNext, torn: &[String]) -> Option<String> {
    let push = next.push.clone().unwrap_or_default();
    Some(match does {
        Does::Fix => {
            let tail = push.tail.unwrap_or_default();
            let (said, then) = if push.state == "check" {
                (
                    "A check failed when I pushed, so nothing was pushed. It ended with:",
                    "Find out why, fix it and commit the fix. Do not push.",
                )
            } else {
                (
                    "My push was refused. Git said:",
                    "Find out why and fix what you can. Do not push.",
                )
            };
            format!("{said}\n\n```\n{tail}\n```\n\n{then}")
        }
        Does::Solve => {
            let pull = push.state == "conflict";
            let (said, then) = match next.operation.as_deref() {
                Some("merge") if pull => (
                    format!("Pulling what {} pushed stopped on conflicts in:", others(&push)),
                    "stage the files and finish the merge. Do not push.".to_owned(),
                ),
                Some(op) => (
                    format!("Git stopped in a {op}, with conflicts in:"),
                    format!("stage the files and continue the {op}. Do not push."),
                ),
                None if pull => (
                    format!("My uncommitted changes clash with what {} pushed in:", others(&push)),
                    "and stage the files. Do not commit or push, and leave the stash as it is.".to_owned(),
                ),
                None => (
                    "There are conflicts in:".to_owned(),
                    "and stage the files. Do not commit or push.".to_owned(),
                ),
            };
            let list = torn.iter().map(|p| format!("- {p}")).collect::<Vec<_>>().join("\n");
            format!("{said}\n\n{list}\n\nSolve them so that both changes are kept, {then}")
        }
        Does::OpenPr => format!(
            "Open a pull request for the branch {}. Its commits are pushed already.",
            push.branch
        ),
        Does::Publish => {
            "Put this folder on GitHub: make a private repository for it, add it as origin and push this branch."
                .to_owned()
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn cases() -> Value {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../shared/fixtures/commit-step.json");
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    }

    fn word(does: Does) -> &'static str {
        match does {
            Does::Init => "init",
            Does::Push => "push",
            Does::PullThenPush => "pull-push",
            Does::Stop => "stop",
            Does::Fix => "fix",
            Does::Solve => "solve",
            Does::OpenPr => "open-pr",
            Does::Publish => "publish",
            Does::Finish => "finish",
            Does::Abort => "abort",
            Does::Pr => "pr",
            Does::Chat => "chat",
        }
    }

    fn names(v: &Value) -> Vec<String> {
        serde_json::from_value(v.clone()).unwrap()
    }

    #[test]
    fn the_box_says_what_comes_next() {
        let all = cases();
        for case in all["cases"].as_array().unwrap() {
            let next: GitNext = serde_json::from_value(case["next"].clone()).unwrap();
            let (files, torn) = (case["files"].as_u64().unwrap() as usize, names(&case["torn"]).len());
            let step = next_step(&next, files, torn, all["mac"].as_str().unwrap());
            let commit = commit_box(&next, files, torn, step.is_some());
            let press = |p: Option<Press>| p.map(|(label, does)| json!({ "label": label, "does": word(does) }));
            let said = step.map(|s| {
                let mut out = json!({ "title": s.title });
                let shows = match s.shows {
                    Shows::Nothing => None,
                    Shows::Line => Some("line"),
                    Shows::Tail => Some("tail"),
                    Shows::Commits => Some("commits"),
                    Shows::Torn => Some("torn"),
                };
                let more = [
                    ("under", s.under.map(Value::from)),
                    ("main", press(s.main)),
                    ("second", press(s.second)),
                    ("shows", shows.map(Value::from)),
                ];
                for (k, v) in more {
                    if let Some(v) = v {
                        out[k] = v;
                    }
                }
                out
            });
            assert_eq!(json!(said), case["box"], "{}", case["name"]);
            let how = match commit {
                CommitBox::Hidden => None,
                CommitBox::Main => Some("main"),
                CommitBox::Plain => Some("plain"),
            };
            assert_eq!(json!(how), case["commit"], "{}", case["name"]);
            assert_eq!(json!(also_push(&next, commit)), case["also"], "{}", case["name"]);
        }
    }

    #[test]
    fn a_button_tells_the_chat_what_to_do() {
        for case in cases()["texts"].as_array().unwrap() {
            let next: GitNext = serde_json::from_value(case["next"].clone()).unwrap();
            let does = [Does::Fix, Does::Solve, Does::OpenPr, Does::Publish]
                .into_iter()
                .find(|d| word(*d) == case["does"])
                .unwrap();
            let text = chat_text(does, &next, &names(&case["torn"]));
            assert_eq!(json!(text), case["text"], "{}", case["name"]);
        }
    }

    #[test]
    fn a_commit_says_whose_it_is_and_when() {
        let all = cases();
        let ms = |v: &Value| {
            let at: jiff::civil::DateTime = v.as_str().unwrap().parse().unwrap();
            at.to_zoned(jiff::tz::TimeZone::system())
                .unwrap()
                .timestamp()
                .as_millisecond()
        };
        for case in all["commits"].as_array().unwrap() {
            let c = UnpushedCommit {
                author: case["author"].as_str().unwrap().into(),
                mine: case["mine"].as_bool().unwrap(),
                files: case["files"].as_u64().unwrap() as usize,
                at: ms(&case["at"]) as f64,
                ..UnpushedCommit::default()
            };
            assert_eq!(
                json!(commit_line(&c, ms(&all["now"]))),
                case["line"],
                "{}",
                case["name"]
            );
        }
    }
}
