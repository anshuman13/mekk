// The framed document a sketch shows, its title, search and rename rules, and the groups of the list.
use std::sync::LazyLock;

use regex::Regex;

use crate::net::SketchFile;
use crate::time::{at_hour, day_start, local};

const GUARD: &str = "<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'unsafe-inline'; img-src data:; font-src data:\"><base target=\"_blank\">";

// The list shows a search box once it holds more than this many sketches.
pub const SEARCH_MIN: usize = 6;
const MAX_SKETCH: usize = 1_000_000;

static META: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?i)<meta\b(?:[^>"']|"[^"]*"|'[^']*')*>"#).unwrap());
static EQUIV: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\bhttp-equiv\b").unwrap());
static TARGET: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?i)([\s/"'])target\s*="#).unwrap());
static DOCTYPE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^\s*<!doctype[^>]*>").unwrap());
static PATH: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(^|/)\.(mekk|agentview|claude)/sketches/[^/]+\.(html|sketch\.json)$").unwrap());

static TITLE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)<title\b[^>]*>([^<]*)</title>").unwrap());
static BODY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)<(?:body|svg)\b").unwrap());

// A description that the app draws itself, with the parts of the design system.
pub const LIVE: &str = ".sketch.json";

pub fn is_sketch_path(path: &str) -> bool {
    PATH.is_match(path)
}

// Whether the page has the pictures of a sketch for the phone (shared/build/sketchPage.ts).
pub fn of_phone(html: &str) -> bool {
    html.contains(r#"<meta name="sketch-app" content="phone">"#)
}

// The name of a state as that page has it.
pub fn state_slug(name: &str) -> String {
    name.to_lowercase().replace(|c: char| !c.is_alphanumeric(), "-")
}

// Our own html and head come first so the policy covers the file; http-equiv metas go and targets are renamed.
// state: what a design of a build shows (`html[data-state]`). The first html tag wins, so it holds over the file's own.
pub fn sketch_doc(html: &str, theme: &str, state: Option<&str>) -> String {
    let clean = META.replace_all(html, |c: &regex::Captures| {
        if EQUIV.is_match(&c[0]) {
            String::new()
        } else {
            c[0].to_string()
        }
    });
    let clean = TARGET.replace_all(&clean, "${1}data-target=");
    let doctype = DOCTYPE.find(&clean).map_or("", |m| m.as_str());
    let state = state.map_or(String::new(), |s| format!(" data-state=\"{s}\""));
    format!(
        "{doctype}<html data-theme=\"{theme}\"{state}><head>{GUARD}</head>{}",
        &clean[doctype.len()..]
    )
}

// Why a read sketch cannot be shown: "gone" (also a file that is not text), "large", or None when it can.
pub fn sketch_problem(length: usize, mtime: Option<f64>, binary: bool) -> Option<&'static str> {
    if binary || mtime == Some(0.) {
        Some("gone")
    } else {
        (length > MAX_SKETCH).then_some("large")
    }
}

pub fn sketch_title(name: &str) -> &str {
    let bare = name.strip_suffix(".html").or_else(|| name.strip_suffix(LIVE));
    bare.unwrap_or(name)
}

// The title of the page, or the name of its file when it has none. An icon in the page can have a title too.
pub fn sketch_heading(html: &str, path: &str) -> String {
    let head = &html[..BODY.find(html).map_or(html.len(), |m| m.start())];
    let title = TITLE.captures(head).map_or("", |c| c.get(1).map_or("", |m| m.as_str()));
    let plain = title
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&");
    let words: Vec<&str> = plain.split_whitespace().collect();
    if words.is_empty() {
        sketch_title(path.rsplit('/').next().unwrap_or(path)).to_owned()
    } else {
        words.join(" ")
    }
}

fn spaced(s: &str) -> String {
    let mut out = String::new();
    let mut dash = false;
    for ch in s.chars() {
        if ch == '-' || ch == '_' {
            if !dash {
                out.push(' ');
            }
            dash = true;
        } else {
            out.push(ch);
            dash = false;
        }
    }
    out
}

// Every word of the query is in the title, dashes and underscores read as spaces.
pub fn sketch_matches(name: &str, query: &str) -> bool {
    let title = spaced(&sketch_title(name).to_lowercase());
    query
        .to_lowercase()
        .split_whitespace()
        .all(|w| title.contains(&spaced(w)))
}

// The list by when each changed last, in its own order; the week begins on Monday.
pub fn by_age(list: Vec<SketchFile>, now: i64) -> Vec<(&'static str, Vec<SketchFile>)> {
    let since_monday = i64::from(local(now).weekday().to_monday_zero_offset());
    let (today, monday) = (day_start(now), at_hour(now, -since_monday, 0));
    let (this_week, earlier): (Vec<_>, Vec<_>) = list.into_iter().partition(|f| f.mtime >= monday as f64);
    let (new, this_week): (Vec<_>, Vec<_>) = this_week.into_iter().partition(|f| f.mtime >= today as f64);
    [("Today", new), ("This week", this_week), ("Earlier", earlier)]
        .into_iter()
        .filter(|(_, files)| !files.is_empty())
        .collect()
}

// The new file name for what was typed; it stays the kind of file that `name` is.
pub fn sketch_rename(input: &str, name: &str) -> Option<String> {
    let title = sketch_title(input.trim()).trim();
    let kind = if name.ends_with(LIVE) { LIVE } else { ".html" };
    (!title.is_empty() && !title.starts_with('.') && !title.contains(['/', '\\', '\0']))
        .then(|| format!("{title}{kind}"))
}
