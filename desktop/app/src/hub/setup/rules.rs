// Which setup rows show, when they are read again, and the steps of a sign-in.
use std::time::{Duration, Instant};

use serde::Deserialize;

const EVERY: Duration = Duration::from_secs(60);

// `SetupRow` and `SetupAction` in shared/workspace/setup.ts. A kind this app does not know has no button.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct SetupRow {
    pub id: String,
    pub state: String,
    pub text: String,
    pub action: Option<SetupAction>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct SetupAction {
    pub label: String,
    pub kind: Kind,
    #[serde(default)]
    pub value: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    SignIn,
    Terminal,
    Post,
    Connectors,
    Page,
    Recheck,
    #[serde(other)]
    Unknown,
}

pub fn shown(rows: Vec<SetupRow>) -> Vec<SetupRow> {
    rows.into_iter().filter(|r| r.state != "ok").collect()
}

// The Settings group a row's Page action opens.
pub fn settings_group(page: &str) -> &'static str {
    if page == "models" { "Accounts" } else { "Macs" }
}

pub fn due(last: Option<Instant>, now: Instant) -> bool {
    last.is_none_or(|l| now.saturating_duration_since(l) >= EVERY)
}

// `SignIn` in shared/workspace/setup.ts.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SignIn {
    // The Claude account it signs in, such as Work.
    pub slot: Option<String>,
    pub state: String,
    pub paste: bool,
    pub url: Option<String>,
    pub user_code: Option<String>,
    pub expects: Option<String>,
    pub email: Option<String>,
    pub warns: Option<String>,
    pub error: Option<String>,
    pub detail: Option<String>,
    pub again: Option<String>,
    pub note: Option<String>,
    pub docs: Option<String>,
}

// Why a sign-in did not go on: a sentence, the label of the button that starts over, and the command's own line.
#[derive(Debug, Clone, PartialEq)]
pub struct Failure {
    pub why: String,
    pub again: String,
    pub detail: Option<String>,
}

impl Failure {
    fn new(why: impl Into<String>) -> Self {
        Self {
            why: why.into(),
            again: "Retry".into(),
            detail: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    Starting,
    // The page shows a code to paste here.
    Paste {
        url: String,
        slot: Option<String>,
        expects: Option<String>,
    },
    // The page asks for this code. note: what helps when it refuses.
    Type {
        url: String,
        code: String,
        note: Option<String>,
    },
    // The provider's program is not on the Mac; docs is its page about it.
    Missing {
        why: String,
        install: String,
        docs: Option<String>,
    },
    Installing,
    Checking,
    // Who is signed in now, and what is wrong with that.
    Done {
        email: Option<String>,
        warns: Option<String>,
    },
    Failed(Failure),
}

impl Step {
    pub fn waits(&self) -> bool {
        matches!(self, Self::Paste { .. } | Self::Type { .. })
    }

    // It ends on its own, so it is asked again and again.
    pub fn follows(&self) -> bool {
        matches!(self, Self::Installing | Self::Type { .. })
    }

    pub fn name(&self) -> &'static str {
        match self {
            Self::Starting => "starting",
            Self::Paste { .. } => "paste",
            Self::Type { .. } => "type",
            Self::Missing { .. } => "missing",
            Self::Installing => "installing",
            Self::Checking => "checking",
            Self::Done { .. } => "done",
            Self::Failed(_) => "failed",
        }
    }
}

// Where to open a Claude sign-in: a browser approves the account it is already signed in to.
pub fn where_to_open(slot: Option<&str>, expects: Option<&str>) -> String {
    let account = match (expects, slot) {
        (Some(email), _) => email.to_owned(),
        (None, Some(s)) => format!("your {s} account"),
        (None, None) => "this account".into(),
    };
    format!("Open it in the browser or private window that has {account}")
}

pub fn started(reply: Result<SignIn, String>) -> Step {
    let s = match reply {
        Ok(s) => s,
        Err(e) => return Step::Failed(Failure::new(e)),
    };
    let failed = |why: &str| {
        Step::Failed(Failure {
            why: s.error.clone().unwrap_or_else(|| why.into()),
            again: s.again.clone().unwrap_or_else(|| "Retry".into()),
            detail: s.detail.clone(),
        })
    };
    let url = s.url.clone().filter(|u| u.starts_with("https://"));
    match (s.state.as_str(), url, s.user_code.clone()) {
        ("done", ..) => Step::Done {
            email: s.email,
            warns: s.warns,
        },
        ("installing", ..) => Step::Installing,
        ("missing", ..) => Step::Missing {
            why: s.error.unwrap_or_default(),
            install: s.again.unwrap_or_else(|| "Install".into()),
            docs: s.docs,
        },
        ("waiting", Some(url), _) if s.paste => Step::Paste {
            url,
            slot: s.slot,
            expects: s.expects,
        },
        ("waiting", Some(url), Some(code)) => Step::Type {
            url,
            code,
            note: s.note,
        },
        ("waiting", ..) => failed("The sign-in page did not come"),
        _ => failed("Signing in did not work"),
    }
}

// What a look at a sign-in changes. None keeps the step: it is where it was, or the server did not answer.
pub fn looked(now: &Step, reply: Result<SignIn, String>) -> Option<Step> {
    match reply {
        // The server's 404.
        Err(e) if e == "No sign-in" => Some(Step::Failed(Failure::new(
            "Mekk was restarted, so this sign-in is over",
        ))),
        Err(_) => None,
        // Installed, and its page does not have a link yet.
        Ok(s) if s.state == "waiting" && s.url.is_none() => None,
        ok => Some(started(ok)).filter(|s| s != now),
    }
}
