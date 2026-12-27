// What Going live says of days, places and deploys. The titles and questions come from the server. The phone's
// `ops/DeployLogic.kt` says the same, and `going-live.json` holds both to it.
use crate::format::capital;
use crate::ops::data::{ChecksState, DeployChange, DeployEnv, DeployFailed, DeployRecord, DeployRunning, DeployStatus};
use crate::time::{clock, day_long, day_start, day_word, parse};

const JUST_NOW: i64 = 60_000;

// The day a version first went out there, also after it was put back.
fn first_out(env: &DeployEnv, d: &DeployRecord) -> Option<i64> {
    let ran = |h: &&DeployRecord| h.sha == d.sha && !matches!(h.state.as_str(), "failure" | "error");
    let before = env.history.iter().filter(ran).filter_map(|h| parse(&h.at));
    before.chain(parse(&d.at)).min()
}

// A branch other than main runs there.
fn branch<'a>(env: &DeployEnv, d: &'a DeployRecord, main: &str) -> Option<&'a str> {
    let named = !env.production && !d.branch.is_empty() && d.branch != main;
    named.then_some(d.branch.as_str())
}

// "version of 6 January", with the time where another version is of the same day.
fn version(env: &DeployEnv, d: &DeployRecord, all: &[DeployEnv], main: &str, now: i64) -> String {
    let Some(at) = first_out(env, d) else {
        return "version of an unknown day".into();
    };
    let elsewhere = all.iter().filter_map(|e| Some((e, e.deployed.as_ref()?)));
    let back = env.rollback_to.as_ref().map(|r| (env, r));
    let same_day = elsewhere
        .chain(back)
        .filter(|(e, o)| o.sha != d.sha && branch(e, o, main).is_none())
        .filter_map(|(e, o)| first_out(e, o))
        .any(|o| day_start(o) == day_start(at));
    let day = day_word(at, now);
    if same_day {
        format!("version of {day} {}", clock(at))
    } else {
        format!("version of {day}")
    }
}

fn since(d: &DeployRecord, now: i64) -> String {
    parse(&d.at).map_or_else(String::new, |t| format!("since {}", day_word(t, now)))
}

fn sender(by: &str, mine: bool) -> Option<&str> {
    if mine {
        Some("you")
    } else {
        Some(by).filter(|b| !b.is_empty())
    }
}

fn joined(parts: impl IntoIterator<Item = String>, by: &str) -> String {
    let parts: Vec<String> = parts.into_iter().filter(|p| !p.is_empty()).collect();
    parts.join(by)
}

// What runs at a place, for its row.
pub fn runs(env: &DeployEnv, all: &[DeployEnv], main: &str, now: i64) -> String {
    let Some(d) = &env.deployed else {
        return "Nothing runs there yet".into();
    };
    match branch(env, d, main) {
        Some(b) => joined([b.to_owned(), since(d, now)], ", "),
        None => capital(&version(env, d, all, main, now)),
    }
}

// The title of a place's own page, and the line under it.
pub fn head(env: &DeployEnv, all: &[DeployEnv], main: &str, now: i64) -> (String, String) {
    let only = if takes_only_main(env) {
        format!("Only {main} goes there.")
    } else {
        String::new()
    };
    let Some(d) = &env.deployed else {
        return (format!("Nothing runs on {} yet", env.words), only);
    };
    let sent = sender(&d.by, d.mine).map_or_else(String::new, |by| format!("sent by {by}"));
    if let Some(b) = branch(env, d, main) {
        let under = joined([since(d, now), sent], ", ");
        return (format!("{b} is on {}", env.words), capital(&under));
    }
    let title = format!("{} has the {}", env.place, version(env, d, all, main, now));
    let under = if only.is_empty() || sent.is_empty() {
        joined([capital(&sent), only], "")
    } else {
        format!("{}. {only}", capital(&sent))
    };
    (title, under)
}

pub fn takes_only_main(env: &DeployEnv) -> bool {
    env.production || env.default_branch_only
}

// "at 09:46", "yesterday at 23:50" or "on Monday at 09:47".
fn moment(at: i64, now: i64) -> String {
    let time = clock(at);
    match day_word(at, now).as_str() {
        "today" => format!("at {time}"),
        "yesterday" => format!("yesterday at {time}"),
        day => format!("on {day} at {time}"),
    }
}

pub fn started(r: &DeployRunning, now: i64) -> String {
    let by = sender(&r.by, r.mine).map_or_else(String::new, |by| format!("by {by}"));
    let at = parse(&r.at).map_or_else(String::new, |t| moment(t, now));
    let words = joined(["Started".to_owned(), by, at], " ");
    format!("{words}. You can leave this page.")
}

// Since when customers have it all.
pub fn out_since(at: &str, now: i64) -> Option<String> {
    let at = parse(at)?;
    let day = day_word(at, now);
    Some(format!("Since {}", if day == "today" { clock(at) } else { day }))
}

pub fn failed(env: &DeployEnv, f: &DeployFailed, all: &[DeployEnv], main: &str, now: i64) -> String {
    let at = parse(&f.at).map_or_else(String::new, |t| format!(" {}", moment(t, now)));
    if f.silent {
        return format!("The deploy service has not answered about the deploy started{at}.");
    }
    let step = if f.step.is_empty() {
        String::new()
    } else {
        format!(", at {}", f.step)
    };
    let why = if f.why.is_empty() {
        String::new()
    } else {
        format!(": {}", f.why.trim_end_matches('.'))
    };
    let still = env.deployed.as_ref().map(|d| {
        let what =
            branch(env, d, main).map_or_else(|| format!("the {}", version(env, d, all, main, now)), str::to_owned);
        if env.production {
            format!(" Customers still have {what}.")
        } else {
            format!(" {} still has {what}.", env.place)
        }
    });
    format!("The deploy failed{at}{step}{why}.{}", still.unwrap_or_default())
}

// "Ada, today", and "Lin, just now" for what came in this minute.
pub fn change(c: &DeployChange, now: i64) -> String {
    let at = parse(&c.at).map_or_else(String::new, |t| {
        if (0..JUST_NOW).contains(&(now - t)) {
            "just now".into()
        } else {
            day_word(t, now)
        }
    });
    capital(&joined([c.by.clone(), at], ", "))
}

// "Changed today", for a branch that can go out.
pub fn changed(at: &str, now: i64) -> Option<String> {
    parse(at).map(|t| format!("Changed {}", day_word(t, now)))
}

// Main is there already.
pub fn is_out(env: &DeployEnv, head: &str) -> bool {
    env.behind == Some(0) || env.deployed.as_ref().is_some_and(|d| d.sha == head)
}

// Production can get what its checks do not vouch for only from the menu.
pub fn can_go_anyway(s: &DeployStatus) -> bool {
    let Some((live, env)) = live_env(s) else { return false };
    s.as_of.is_none()
        && env.running.is_none()
        && !is_out(env, &s.head.sha)
        && matches!(live.checks.state, ChecksState::Failed | ChecksState::Running)
}

pub fn live_env(s: &DeployStatus) -> Option<(&crate::ops::data::DeployLive, &DeployEnv)> {
    let live = s.live.as_ref()?;
    Some((live, s.envs.iter().find(|e| e.name == live.env)?))
}

// "6 January", with the time where the version that runs now is of the same day.
fn version_day(to: i64, runs: Option<i64>, now: i64) -> String {
    let same = runs.is_some_and(|r| day_start(r) == day_start(to));
    let day = day_long(to, now);
    if same { format!("{day} {}", clock(to)) } else { day }
}

// "Put back 6 January"; none when no earlier version is left.
pub fn put_back(env: &DeployEnv, now: i64) -> Option<String> {
    let runs = parse(&env.deployed.as_ref()?.at);
    let to = parse(&env.rollback_to.as_ref()?.at)?;
    Some(format!("Put back {}", version_day(to, runs, now)))
}

pub fn warning(env: &DeployEnv) -> Option<&'static str> {
    if env.production {
        Some("This is a production environment.")
    } else if env.default_branch_only {
        Some("Only the default branch deploys here.")
    } else {
        None
    }
}

// Which versions are left out, for the question.
pub fn left_out(env: &DeployEnv, now: i64) -> Option<String> {
    match env.skipped.as_slice() {
        [] => None,
        [one] => Some(format!(
            "The version of {} was taken back once, so it is left out.",
            day_long(parse(one)?, now)
        )),
        more => Some(format!(
            "{} versions were taken back once, so they are left out.",
            more.len()
        )),
    }
}

// What was read before GitHub stopped answering.
pub fn as_of(at: &str, now: i64) -> String {
    let from = parse(at).map(|t| match day_word(t, now).as_str() {
        "today" => clock(t),
        day => format!("{day} at {}", clock(t)),
    });
    let from = from.map(|f| format!(" This is from {f}."));
    format!("GitHub does not answer.{}", from.unwrap_or_default())
}

// What the agent is asked in a project without a deploy file.
pub fn setup_prompt(repo: &str) -> String {
    format!("Set up deploys for {repo}: add a .deploy/app.yaml that names the app and its environments.")
}
