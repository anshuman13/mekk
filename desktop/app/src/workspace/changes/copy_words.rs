// What the page Kept copies says of a copy and which button leads.
// shared: kept-copies.json, Android's `CopyLogic.kt`.
use std::collections::HashSet;

use super::rules::name_of;
use crate::format::capital;
use crate::net::{CopyFile, CopyKind, CopyPage, CopyState, KeptCopy};
use crate::time::{clock, day_word};

const HAND_MADE: &str = "Made in a terminal";
pub const BOTH: &str = "Red is what you have now, green is the copy.";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Does {
    Back,
    Compare,
    Remove,
}

pub type Press = (String, Does);

#[derive(Clone, Debug, PartialEq)]
pub struct Head {
    pub title: String,
    pub under: String,
    pub main: Option<Press>,
    pub second: Option<Press>,
}

// The day inside a sentence: "today", "on Friday" or "on 9 January".
fn on_day(at: f64, now: i64) -> String {
    let day = day_word(at as i64, now);
    match day.as_str() {
        "today" | "yesterday" => day,
        _ => format!("on {day}"),
    }
}

// The line under a copy in the list.
pub fn row_line(copy: &KeptCopy, now: i64) -> String {
    let day = day_word(copy.at as i64, now);
    if copy.kind == CopyKind::Terminal && copy.title != HAND_MADE {
        return format!("{HAND_MADE}, {day}");
    }
    let day = capital(&day);
    if day == "Today" {
        format!("{day}, {}", clock(copy.at as i64))
    } else {
        day
    }
}

// The end of a file's row. `mine`: you kept your own text.
pub fn row_end(f: &CopyFile, mine: bool) -> String {
    if mine {
        return "Yours stays".into();
    }
    if f.state == CopyState::Changed {
        return "Changed since".into();
    }
    match (f.add, f.del) {
        _ if f.binary => String::new(),
        (0, 0) => String::new(),
        (add, 0) => format!("+{add}"),
        (0, del) => format!("−{del}"),
        (add, del) => format!("+{add} −{del}"),
    }
}

fn came(copy: &CopyPage, now: i64) -> String {
    let day = on_day(copy.at, now);
    let mut said = match copy.kind {
        CopyKind::Undo | CopyKind::Chat => format!("Undone {day}."),
        CopyKind::Pull => format!("Your changes from before the pull {day}."),
        CopyKind::Terminal => format!("{HAND_MADE} {day}. It stays until you remove it."),
    };
    if let Some(until) = copy.until {
        said.push_str(&format!(" Goes {}.", on_day(until, now)));
    }
    if let Some(place) = &copy.place {
        let what = if copy.files.len() == 1 { "It goes" } else { "They go" };
        said.push_str(&format!(" {what} back into the folder of {place}."));
    }
    said
}

fn number(n: usize) -> String {
    let words = ["two", "three", "four", "five", "six", "seven", "eight", "nine"];
    n.checked_sub(2)
        .and_then(|i| words.get(i))
        .map_or_else(|| n.to_string(), |w| (*w).to_owned())
}

fn paths(copy: &CopyPage, state: CopyState) -> Vec<&str> {
    let of = copy.files.iter().filter(|f| f.state == state);
    of.map(|f| f.path.as_str()).collect()
}

// The files Bring back takes: never one that has other text since.
pub fn sends(copy: &CopyPage) -> Vec<String> {
    paths(copy, CopyState::Ready).into_iter().map(str::to_owned).collect()
}

// The files with other text that you have not kept yours of.
pub fn unsettled<'a>(copy: &'a CopyPage, mine: &HashSet<String>) -> Vec<&'a str> {
    let mut files = paths(copy, CopyState::Changed);
    files.retain(|p| !mine.contains(*p));
    files
}

// `comparing`: both texts of a changed file show, with their own buttons.
pub fn head(copy: &CopyPage, mine: &HashSet<String>, comparing: bool, now: i64) -> Head {
    let (ready, there) = (paths(copy, CopyState::Ready), paths(copy, CopyState::There));
    let plain = |under: String, main| Head {
        title: copy.title.clone(),
        under,
        main,
        second: None,
    };
    if comparing {
        return plain(came(copy, now), None);
    }
    let back = match ready.as_slice() {
        [] => None,
        [one] => Some(format!("Bring back {}", name_of(one))),
        all => Some(format!("Bring back {} files", all.len())),
    };
    let back = back.map(|label| (label, Does::Back));
    if let changed @ [first, ..] = unsettled(copy, mine).as_slice() {
        let compare = (format!("Compare {}", name_of(first)), Does::Compare);
        let title = match changed {
            [one] => format!("{} has changed since", name_of(one)),
            all => format!("{} files have changed since", all.len()),
        };
        let under = match ready.as_slice() {
            [] if changed.len() == 1 => "Read both texts and choose one.".into(),
            [] => "Read both texts of each and choose one.".into(),
            [one] => format!("{} can come back now.", name_of(one)),
            some if some.len() + changed.len() == copy.files.len() => {
                format!("The {} others can come back now.", number(some.len()))
            }
            some => format!("{} others can come back now.", capital(&number(some.len()))),
        };
        let (main, second) = match back {
            Some(back) => (back, Some(compare)),
            None => (compare, None),
        };
        return Head {
            title,
            under,
            main: Some(main),
            second,
        };
    }
    if there.len() == copy.files.len() && copy.lost == 0 {
        let day = on_day(copy.at, now);
        let day = day.strip_prefix("on ").unwrap_or(&day);
        let under = format!("From {day}. Its text is already in your files.");
        return plain(under, Some(("Remove the copy".into(), Does::Remove)));
    }
    let mut under = came(copy, now);
    match there.as_slice() {
        [] => {}
        [one] => under.push_str(&format!(" The text of {} is already there.", name_of(one))),
        all => under.push_str(&format!(" The text of {} files is already there.", all.len())),
    }
    plain(under, back)
}

pub fn remove_ask(lost: usize) -> (&'static str, String) {
    let text = match lost {
        0 => "Its text is already in your files.".into(),
        n => format!(
            "The text of {n} file{} is not in your project now. It is gone for good.",
            if n == 1 { "" } else { "s" }
        ),
    };
    ("Remove this copy?", text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::time::parse;
    use serde_json::{Value, json};

    // The times are written as in the list.
    fn timed(v: &Value) -> Value {
        let mut v = v.clone();
        for key in ["at", "until"] {
            if let Some(at) = v[key].as_str().and_then(parse) {
                v[key] = at.into();
            }
        }
        v
    }

    fn press(p: Option<Press>) -> Value {
        p.map_or(Value::Null, |(label, does)| {
            let does = match does {
                Does::Back => "back",
                Does::Compare => "compare",
                Does::Remove => "remove",
            };
            json!({ "label": label, "does": does })
        })
    }

    #[test]
    fn the_words_follow_the_shared_list() {
        let list: Value =
            serde_json::from_str(include_str!("../../../../../shared/fixtures/kept-copies.json")).unwrap();
        let now = parse(list["now"].as_str().unwrap()).unwrap();
        for case in list["rows"].as_array().unwrap() {
            let mut row = timed(case);
            (row["id"], row["files"]) = ("undo:a".into(), 1.into());
            assert_eq!(row_line(&serde_json::from_value(row).unwrap(), now), case["line"]);
        }
        for case in list["ends"].as_array().unwrap() {
            let file = serde_json::from_value(case["file"].clone()).unwrap();
            assert_eq!(row_end(&file, case["mine"] == true), case["end"]);
        }
        for case in list["pages"].as_array().unwrap() {
            let mut copy = timed(&case["copy"]);
            let files = case["files"].as_array().unwrap();
            copy["files"] = files.iter().map(|f| json!({ "path": f[0], "state": f[1] })).collect();
            if copy["lost"].is_null() {
                copy["lost"] = files.iter().filter(|f| f[1] != "there").count().into();
            }
            let copy: CopyPage = serde_json::from_value(copy).unwrap();
            let mine: HashSet<String> = serde_json::from_value(case["mine"].clone()).unwrap_or_default();
            let said = head(&copy, &mine, case["comparing"] == true, now);
            let name = &case["name"];
            assert_eq!([&case["title"], &case["under"]], [&said.title, &said.under], "{name}");
            assert_eq!(
                [press(said.main), press(said.second)],
                [case["main"].clone(), case["second"].clone()],
                "{name}"
            );
            assert_eq!(json!(sends(&copy)), case["sends"], "{name}");
        }
        for case in list["remove"].as_array().unwrap() {
            let asked = remove_ask(case["lost"].as_u64().unwrap() as usize);
            assert_eq!(json!(asked), json!([case["title"], case["text"]]));
        }
    }
}
