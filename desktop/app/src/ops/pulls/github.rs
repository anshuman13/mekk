// The GitHub page's rules.
use crate::ops::data::{CheckState, PrCheck, PullAt, PullGroup, PullRequest};

pub struct Setup {
    pub title: &'static str,
    pub text: &'static str,
    pub cmd: Option<&'static str>,
}

// What to do about a pull request list error: install gh, sign in, or open a GitHub repo.
pub fn setup_for(error: &str) -> Option<Setup> {
    let e = error.to_lowercase();
    if e.contains("not installed") {
        Some(Setup {
            title: "GitHub is not connected",
            text: "Pull requests show here once the GitHub CLI is installed and signed in",
            cmd: Some("brew install gh"),
        })
    } else if e.contains("not logged in") {
        Some(Setup {
            title: "GitHub is not connected",
            text: "The pull requests that wait for you show here once you are signed in",
            cmd: Some("gh auth login"),
        })
    } else if e.contains("no github remote") {
        Some(Setup {
            title: "No GitHub remote",
            text: "Open a chat in a folder whose repository lives on GitHub",
            cmd: None,
        })
    } else {
        None
    }
}

// What gh says when GitHub cannot be reached.
pub fn is_away(error: &str) -> bool {
    let e = error.to_lowercase();
    [
        "timed out",
        "timeout",
        "error connecting",
        "no such host",
        "connection re",
        "http 5",
    ]
    .iter()
    .any(|w| e.contains(w))
}

// GitHub did not merge because somebody has to approve it first.
pub fn lacks_review(error: &str) -> bool {
    let e = error.to_lowercase();
    e.contains("approving review") || e.contains("review is required")
}

// One check's state, beside its name.
pub fn check_word(state: CheckState) -> &'static str {
    match state {
        CheckState::Success => "Passed",
        CheckState::Failure => "Failed",
        CheckState::Pending => "Running",
        CheckState::None => "No result",
    }
}

// A check's own page, which any service can name: only a web address is opened.
pub fn web_url(url: &str, or: String) -> String {
    if url.starts_with("https://") || url.starts_with("http://") {
        url.to_owned()
    } else {
        or
    }
}

// The checks that failed first, then those that run; each kind keeps its order.
pub fn checks_first(checks: &[PrCheck]) -> Vec<PrCheck> {
    let mut out = checks.to_vec();
    out.sort_by_key(|k| match k.state {
        CheckState::Failure => 0,
        CheckState::Pending => 1,
        _ => 2,
    });
    out
}

// The chat that made a PR: the same number in the same repository (both carry the server's repoKey).
pub fn pr_chat<'a, C>(
    live: &'a [C],
    pr: &PullRequest,
    of: impl Fn(&C) -> (Option<u64>, Option<String>),
) -> Option<&'a C> {
    let repo = pr.repo.clone()?;
    live.iter().find(|c| of(c) == (Some(pr.number), Some(repo.clone())))
}

// The parts of the list, by tab: what needs you, and what waits.
pub const NEED: [(PullGroup, &str); 3] = [
    (PullGroup::Review, "Needs your review"),
    (PullGroup::Stopped, "Stopped"),
    (PullGroup::Ready, "Ready to merge"),
];
pub const WAIT: [(PullGroup, &str); 3] = [
    (PullGroup::Waiting, "Waiting for others"),
    (PullGroup::Others, "Between others"),
    (PullGroup::Done, "Done"),
];

pub fn needs_you(p: &PullRequest) -> bool {
    NEED.iter().any(|(group, _)| *group == p.group)
}

// The one that needs you most, but not this one.
pub fn next<'a>(pulls: &'a [PullRequest], but: Option<&PullAt>) -> Option<&'a PullRequest> {
    let other = |p: &&PullRequest| but.is_none_or(|b| b.number != p.number || b.dir != p.dir);
    let of = |group: PullGroup| pulls.iter().filter(other).find(move |p| p.group == group);
    NEED.iter().find_map(|(group, _)| of(*group))
}
