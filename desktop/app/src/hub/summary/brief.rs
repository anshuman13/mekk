// The latest Slack brief read as lines per channel.
use std::sync::LazyLock;

use regex::Regex;

// A link that only says where a line comes from: one in brackets, or one called "link".
static SOURCE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\s*(?:\(\[[^\]]*\]\([^)]*\)\)|\[link\]\([^)]*\))").unwrap());
static LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[([^\]]*)\]\([^)]*\)").unwrap());
static URL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\]\((https?://[^)\s]+)\)").unwrap());

fn plain(line: &str) -> String {
    let line = SOURCE.replace_all(line, "");
    let line = LINK.replace_all(&line, "$1");
    line.replace("**", "").replace('`', "").trim().to_string()
}

// The id of the chat a Slack link leads to.
fn chat_id(text: &str) -> Option<&str> {
    let (_, rest) = text.split_once("/archives/")?;
    rest.split(['/', '?', '#', ')']).next().filter(|id| !id.is_empty())
}

// "**rollout**: text" as its name and text, and "**rollout**" alone. Other bold words are no name.
fn named(line: &str) -> Option<(&str, &str)> {
    let (name, rest) = line.strip_prefix("**")?.split_once("**")?;
    let is_name = rest.is_empty() || rest.starts_with(':') || name.ends_with(':');
    is_name.then(|| (name.trim_end_matches(':'), rest.trim_start_matches([':', ' '])))
}

#[derive(Debug, PartialEq)]
pub struct Line {
    pub text: String,
    // The message it is about.
    pub url: Option<String>,
}

// The brief's lines by channel, in the order the channels first come up. The channel is a heading with #, else the chat
// its link leads to, else the heading above it. `chats` has each chat's url and name.
pub fn by_channel(brief: &str, chats: &[(String, String)]) -> Vec<(String, Vec<Line>)> {
    let mut out: Vec<(String, Vec<Line>)> = Vec::new();
    let mut head = String::new();
    for line in brief.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let bullet = line.strip_prefix("- ").or_else(|| line.strip_prefix("* "));
        let said = match (bullet, named(line)) {
            (Some(said), _) => said.trim(),
            (None, Some((name, said))) => {
                head = name.to_string();
                said
            }
            (None, None) if line.starts_with('#') => {
                // "## Rollout" is a heading, "#rollout" a channel.
                head = plain(line.trim_start_matches('#').trim_start());
                if !line.trim_start_matches('#').starts_with(' ') {
                    head.insert(0, '#');
                }
                ""
            }
            (None, None) => line,
        };
        let of_chat = || {
            let id = chat_id(said)?;
            let chat = chats.iter().find(|(url, _)| chat_id(url) == Some(id))?;
            Some(chat.1.clone()).filter(|n| !n.is_empty())
        };
        let (own, said) = match named(said).filter(|_| bullet.is_some()) {
            Some((name, rest)) if !rest.is_empty() => (Some(name.to_string()), rest),
            _ => (None, said),
        };
        let name = own
            .or_else(|| Some(head.clone()).filter(|h| h.starts_with('#')))
            .or_else(of_chat)
            .unwrap_or_else(|| head.clone());
        let line = Line {
            text: plain(said),
            url: URL.captures(said).map(|c| c[1].to_string()),
        };
        if line.text.is_empty() {
            continue;
        }
        let name = name.trim_start_matches('#').to_string();
        match out.iter_mut().find(|c| c.0 == name) {
            Some(channel) => channel.1.push(line),
            None => out.push((name, vec![line])),
        }
    }
    out
}
