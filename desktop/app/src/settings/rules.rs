// The Models and Macs rules: the model picker's selection and detail line, the New chats default and `thisComputer`.
use std::collections::BTreeMap;
use std::sync::LazyLock;

use regex::Regex;

use super::data::{ProviderOption, RouterModel, RouterView};
use super::prefs::KnownMac;
use crate::shell::away::words::not_answered_line;

static MODEL_ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[\w~.-]+/[\w.-]+(?::[\w.-]+)*$").unwrap());

// Every setting's group and name, as its row shows it, for the search. The Macs' rows have their own names.
const NAMES: [(&str, &str); 28] = [
    ("General", "Theme"),
    ("General", "Colours"),
    ("General", "Code size"),
    ("General", "Tab size"),
    ("General", "Tab inserts spaces"),
    ("General", "Word wrap"),
    ("General", "Name"),
    ("General", "Design system"),
    ("General", "Version"),
    ("Notifications", "Needs you"),
    ("Notifications", "Finished"),
    ("Notifications", "Failed"),
    ("Notifications", "Quiet nights"),
    ("Notifications", "From"),
    ("Notifications", "To"),
    ("Notifications", "Ring when a session needs you or fails"),
    ("Accounts", "Claude"),
    ("Accounts", "ChatGPT"),
    ("Accounts", "OpenRouter"),
    ("Models", "New sessions"),
    ("Models", "OpenRouter models"),
    ("MCP servers", "Add a server"),
    ("Usage", "Next 5 hours"),
    ("Usage", "This week"),
    ("Usage", "Tokens each day"),
    ("Macs", "Mac in use"),
    ("Macs", "Update"),
    ("Macs", "Mordin"),
];

// The settings with every word of the query in their name, then those that need their group's name for it.
pub fn found(query: &str) -> Vec<(&'static str, &'static str)> {
    let query = query.to_lowercase();
    let has = |text: &str| {
        let text = text.to_lowercase();
        query.split_whitespace().all(|w| text.contains(w))
    };
    let (named, rest): (Vec<_>, Vec<_>) = NAMES.into_iter().partition(|(_, name)| has(name));
    let grouped = rest.into_iter().filter(|(group, name)| has(&format!("{group} {name}")));
    named.into_iter().chain(grouped).collect()
}

pub fn router_detail(billing: &str, tools: bool, context: Option<u64>) -> String {
    let manual = billing == "unknown";
    let kind = if manual {
        "Unverified, charges possible"
    } else if billing == "paid" {
        "Paid"
    } else {
        "Free"
    };
    let tools = if !manual && tools { "Tools" } else { "Chat only" };
    let context = context.map_or("unknown".to_string(), |c| c.to_string());
    format!("{kind} · {tools} · Context {context}")
}

#[derive(Debug)]
pub struct Choice<'a> {
    pub model: Option<&'a RouterModel>,
    pub billing: &'static str,
    pub favorite: bool,
    pub valid: bool,
    pub blocked: bool,
}

// What setting `id` as the default would do: a model missing from the catalog bills as manual, and a manual free id
// is refused, since a free model is always listed.
pub fn choice<'a>(view: Option<&'a RouterView>, id: &str, busy: bool) -> Choice<'a> {
    let model = view.and_then(|v| v.catalog.models.iter().find(|m| m.id == id));
    let billing = match model.map(|m| m.billing.as_str()) {
        Some("free") => "free",
        Some("paid") => "paid",
        _ => "manual",
    };
    let favorite = view.is_some_and(|v| v.favorites.iter().any(|f| f == id));
    let valid = MODEL_ID.is_match(id) && id.chars().count() <= 200;
    let blocked = view.is_none_or(|v| v.catalog.stale)
        || !valid
        || busy
        || (billing == "manual" && (id == "openrouter/free" || id.ends_with(":free")));
    Choice {
        model,
        billing,
        favorite,
        valid,
        blocked,
    }
}

// Favourites first, then the catalog, without repeats; those containing `query` and not equal to it, at most six.
pub fn suggestions(view: &RouterView, query: &str) -> Vec<String> {
    let q = query.to_lowercase();
    let mut out: Vec<String> = vec![];
    for id in view.favorites.iter().chain(view.catalog.models.iter().map(|m| &m.id)) {
        if out.contains(id) || id == query || !id.to_lowercase().contains(&q) {
            continue;
        }
        out.push(id.clone());
        if out.len() == 6 {
            break;
        }
    }
    out
}

pub fn accept_label(billing: &str) -> String {
    match billing {
        "manual" => "Accept possible charges and set default",
        "paid" => "Accept charges and set default",
        _ => "Set default",
    }
    .to_string()
}

// The provider new chats use: the saved one while it is enabled, else the first enabled one.
pub fn current_provider<'a>(providers: &'a [ProviderOption], saved: Option<&str>) -> Option<&'a ProviderOption> {
    let enabled = || providers.iter().filter(|p| p.enabled);
    enabled()
        .find(|p| Some(p.id.as_str()) == saved)
        .or_else(|| enabled().next())
}

pub fn is_local(base: &str) -> bool {
    let host = base.split("://").nth(1).unwrap_or(base).split('/').next().unwrap_or("");
    let host = host.rsplit_once(':').map_or(host, |(h, _)| h);
    matches!(host, "localhost" | "127.0.0.1" | "[::1]")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MacButton {
    Use,
    Retry,
}

// A row of the list of Macs, and of the menu of them in the sidebar.
#[derive(Debug, Clone, PartialEq)]
pub struct MacRow {
    pub name: String,
    pub url: String,
    pub under: String,
    pub button: Option<MacButton>,
    // The Mac in use.
    pub on: bool,
}

// As `macRows` on the phone, both by `shared/fixtures/mac-rows.json`: the Mac in use, then the others in the order they
// were first seen. `answers` lacks a Mac that was not heard yet, and `away` is of the one in use.
pub fn mac_rows(
    known: &[KnownMac],
    used: (&str, &str),
    away: bool,
    answers: &BTreeMap<String, bool>,
    now: i64,
) -> Vec<MacRow> {
    let (name, base) = used;
    let seen = |url: &str| {
        let mac = known.iter().find(|m| m.url == url);
        mac.map(|m| m.seen).filter(|at| *at > 0)
    };
    let first = MacRow {
        name: name.to_owned(),
        url: base.to_owned(),
        under: if away {
            format!("In use. {}", not_answered_line(seen(base), now))
        } else {
            "In use".into()
        },
        button: away.then_some(MacButton::Retry),
        on: true,
    };
    let others = known.iter().filter(|m| m.url != base).map(|m| {
        let (under, button) = match answers.get(&m.url) {
            None => ("Looking".into(), None),
            Some(true) => ("Answers".into(), Some(MacButton::Use)),
            Some(false) => (not_answered_line(seen(&m.url), now), Some(MacButton::Retry)),
        };
        MacRow {
            name: m.name.clone(),
            url: m.url.clone(),
            under,
            button,
            on: false,
        }
    });
    std::iter::once(first).chain(others).collect()
}

// What to call a Mac that never answered: This computer, or the host of its address.
pub fn host_name(base: &str) -> String {
    if is_local(base) {
        return "This computer".into();
    }
    let host = base.split("://").nth(1).unwrap_or(base);
    host.rsplit_once(':').map_or(host, |(h, _)| h).into()
}

// The address to save for a picked Mac: this Mac is the empty default.
pub fn saved_mac(url: &str) -> String {
    if is_local(url) {
        String::new()
    } else {
        url.trim_end_matches('/').to_string()
    }
}
