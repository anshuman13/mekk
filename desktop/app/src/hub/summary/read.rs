// The Slack briefs read as lines under what they are: what was decided, what was said to all and what nobody answered.
use std::sync::LazyLock;

use hubstore::sync::{Row, num, text};
use regex::Regex;

use crate::hub::rows::deleted;
use crate::time::{at_hour, day_start, local};

static LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\(?\[([^\]]*)\]\((https?://[^)\s]+)\)\)?").unwrap());
// The time of a message in its address, in seconds.
static SENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"/p(\d{10})\d{6}").unwrap());

// What waits for you is in Needs you.
const WAITS: &str = "Needs you";
// As briefs from before 27 Dec 2026 call it.
const FOLLOWS: &str = "Worth following";
const TO_ALL: &str = "Said to all";

#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub text: String,
    // Who said it and where: "Ada in #rollout".
    pub who: String,
    pub url: Option<String>,
    pub at: Option<i64>,
}

fn chat_id(url: &str) -> Option<&str> {
    let (_, rest) = url.split_once("/archives/")?;
    rest.split(['/', '?', '#']).next().filter(|id| !id.is_empty())
}

// `chats` has each chat's address, its name and whether it is a channel.
fn read_line(said: &str, chats: &[(String, String, bool)]) -> Line {
    let link = LINK.captures_iter(said).last();
    let (name, url) = link.map_or((String::new(), None), |c| {
        (c[1].trim().to_owned(), Some(c[2].to_owned()))
    });
    let named = !name.is_empty() && !name.eq_ignore_ascii_case("link");
    // A link in the middle of a line keeps its words.
    let whole = LINK.captures_iter(said).last().and_then(|c| c.get(0));
    let cut = whole.filter(|m| said[m.end()..].trim_matches([' ', '.']).is_empty());
    let text = cut.map_or(said, |m| said[..m.start()].trim_end());
    let text = LINK
        .replace_all(text, "$1")
        .replace("**", "")
        .replace('`', "")
        .trim()
        .to_owned();
    let place = url.as_deref().and_then(chat_id).and_then(|id| {
        let chat = chats.iter().find(|(url, ..)| chat_id(url) == Some(id))?;
        chat.2.then(|| format!("in #{}", chat.1.trim_start_matches('#')))
    });
    let who = (named && cut.is_some()).then_some(name);
    Line {
        text,
        who: who.into_iter().chain(place).collect::<Vec<_>>().join(" "),
        at: url
            .as_deref()
            .and_then(|u| SENT.captures(u)?[1].parse::<i64>().ok())
            .map(|s| s * 1000),
        url,
    }
}

// The lines of the briefs by heading, in the order the headings first come up. A line that two briefs have stands once.
pub fn sections(briefs: &[Row], chats: &[(String, String, bool)]) -> Vec<(String, Vec<Line>)> {
    let mut out: Vec<(String, Vec<Line>)> = Vec::new();
    for b in briefs {
        let mut head = TO_ALL.to_owned();
        for line in text(b, "text").lines().map(str::trim).filter(|l| !l.is_empty()) {
            let bullet = line.strip_prefix("- ").or_else(|| line.strip_prefix("* "));
            let Some(said) = bullet else {
                let name = line
                    .trim_start_matches('#')
                    .trim()
                    .trim_matches('*')
                    .trim_end_matches(':')
                    .trim();
                head = if name == FOLLOWS { TO_ALL } else { name }.to_owned();
                continue;
            };
            let line = read_line(said, chats);
            if head == WAITS || line.text.is_empty() {
                continue;
            }
            match out.iter_mut().find(|s| s.0 == head) {
                Some((_, lines)) if lines.iter().any(|l| l.text == line.text) => {}
                Some((_, lines)) => lines.push(line),
                None => out.push((head.clone(), vec![line])),
            }
        }
    }
    out
}

// The start of today, or of the week with today in it.
pub fn since(week: bool, now: i64) -> i64 {
    let back = i64::from(local(now).weekday().to_monday_zero_offset());
    if week { at_hour(now, -back, 0) } else { day_start(now) }
}

// The Slack briefs since then, the newest first.
pub fn briefs_since(briefs: &[Row], from: i64) -> Vec<Row> {
    let ours = |b: &&Row| {
        !deleted(b) && text(b, "kind") == "slack" && num(b, "to_at") >= from && !text(b, "text").trim().is_empty()
    };
    let mut out: Vec<Row> = briefs.iter().filter(ours).cloned().collect();
    out.sort_by_key(|b| std::cmp::Reverse(num(b, "to_at")));
    out
}

// The chats with something said since then, the newest first.
pub fn chats_since(chats: &[Row], from: i64) -> Vec<Row> {
    let ours = |c: &&Row| !deleted(c) && !text(c, "summary").trim().is_empty() && num(c, "last_at") >= from;
    let mut out: Vec<Row> = chats.iter().filter(ours).cloned().collect();
    out.sort_by_key(|c| std::cmp::Reverse(num(c, "last_at")));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hub::undo::obj;
    use serde_json::json;

    #[test]
    fn a_line_has_who_said_it_and_the_way_there() {
        let url = "https://x.slack.com/archives/C1/p1766825000000100";
        let brief =
            obj(json!({ "text": format!("**Needs you**\n- Answer Ada\n**Decided**\n- We close at 16 [Ada]({url})") }));
        let chats = [("https://x.slack.com/archives/C1".to_owned(), "shop".to_owned(), true)];
        let want = Line {
            text: "We close at 16".into(),
            who: "Ada in #shop".into(),
            url: Some(url.into()),
            at: Some(1_766_825_000_000),
        };
        assert_eq!(sections(&[brief], &chats), [("Decided".to_owned(), vec![want])]);
    }
}
