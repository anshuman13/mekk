// What to talk about in a meeting: what Mordin found from the times before, and your own points. A tick and a point of your
// own are lines of a checklist in the meeting's agenda, so that both apps have them. Checked by
// shared/fixtures/meeting-talk.json, which the phone's TalkPoint.kt runs too.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Point {
    pub text: String,
    // Who asked or since when, empty for one of your own.
    pub meta: String,
    pub done: bool,
    pub own: bool,
}

// A line of a checklist as its tick and its words.
fn item(line: &str) -> Option<(bool, &str)> {
    let rest = line.trim_start().strip_prefix("- [")?;
    let (mark, words) = rest.split_once(']')?;
    let done = match mark {
        " " => false,
        "x" | "X" => true,
        _ => return None,
    };
    Some((done, words.trim())).filter(|(_, words)| !words.is_empty())
}

fn same(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

// What was found comes first, each with its tick, then the lines that only the agenda has.
pub fn talk(found: &[(String, String)], agenda: &str) -> Vec<Point> {
    let kept: Vec<(bool, &str)> = agenda.lines().filter_map(item).collect();
    let mut out: Vec<Point> = Vec::new();
    for (text, meta) in found {
        if !out.iter().any(|p| same(&p.text, text)) {
            out.push(Point {
                text: text.trim().to_string(),
                meta: meta.clone(),
                done: kept.iter().any(|(done, words)| *done && same(words, text)),
                own: false,
            });
        }
    }
    for (done, words) in kept {
        if !out.iter().any(|p| same(&p.text, words)) {
            out.push(Point {
                text: words.to_string(),
                meta: String::new(),
                done,
                own: true,
            });
        }
    }
    out
}

fn with_line(agenda: &str, line: String) -> String {
    let kept = agenda.trim_end();
    if kept.is_empty() {
        line
    } else {
        format!("{kept}\n{line}")
    }
}

// The agenda with this point ticked or not.
pub fn tick(agenda: &str, text: &str, done: bool) -> String {
    let mark = if done { "x" } else { " " };
    let line = format!("- [{mark}] {}", text.trim());
    if !agenda.lines().filter_map(item).any(|(_, words)| same(words, text)) {
        return with_line(agenda, line);
    }
    let of = |l: &str| match item(l) {
        Some((_, words)) if same(words, text) => line.clone(),
        _ => l.to_string(),
    };
    agenda.lines().map(of).collect::<Vec<_>>().join("\n")
}

// The agenda with a point of your own, or None when it has no words or stands there already.
pub fn add(agenda: &str, text: &str) -> Option<String> {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let there = agenda.lines().filter_map(item).any(|(_, words)| same(words, &text));
    (!text.is_empty() && !there).then(|| with_line(agenda, format!("- [ ] {text}")))
}

pub fn remove(agenda: &str, text: &str) -> String {
    let keep = |l: &&str| !item(l).is_some_and(|(_, words)| same(words, text));
    agenda.lines().filter(keep).collect::<Vec<_>>().join("\n")
}

pub fn list_text(title: &str, points: &[Point]) -> String {
    let line = |p: &Point| format!("- [{}] {}", if p.done { "x" } else { " " }, p.text);
    format!(
        "# {title}\n\n{}\n",
        points.iter().map(line).collect::<Vec<_>>().join("\n")
    )
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;

    #[test]
    fn the_agenda_keeps_ticks_and_own_points() {
        let cases: Value =
            serde_json::from_str(include_str!("../../../../../shared/fixtures/meeting-talk.json")).unwrap();
        let s = |v: &Value| v.as_str().unwrap_or("").to_string();
        for case in cases["talk"].as_array().unwrap() {
            let found = case["found"].as_array().unwrap().iter();
            let found: Vec<(String, String)> = found.map(|f| (s(&f[0]), s(&f[1]))).collect();
            let got = talk(&found, case["agenda"].as_str().unwrap());
            let got: Vec<Value> = got
                .iter()
                .map(|p| serde_json::json!([p.text, p.meta, p.done, p.own]))
                .collect();
            assert_eq!(Value::Array(got), case["points"], "{}", case["name"]);
        }
        for case in cases["tick"].as_array().unwrap() {
            let got = tick(&s(&case["agenda"]), &s(&case["text"]), case["done"].as_bool().unwrap());
            assert_eq!(got, s(&case["after"]), "{}", case["name"]);
        }
        for case in cases["add"].as_array().unwrap() {
            let got = add(&s(&case["agenda"]), &s(&case["text"]));
            assert_eq!(got.unwrap_or_default(), s(&case["after"]), "{}", case["name"]);
        }
        for case in cases["remove"].as_array().unwrap() {
            let got = remove(&s(&case["agenda"]), &s(&case["text"]));
            assert_eq!(got, s(&case["after"]), "{}", case["name"]);
        }
    }
}
