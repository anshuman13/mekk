// Which files go into the next commit. A tick is only the app's until the commit; git's staging is read, not written.
// shared: commit-ticks.json, Android's `CommitLogic.kt`.
use std::collections::BTreeSet;

use crate::net::{GitFile, GitStatus, Picked};

// What the user chose. None until the first choice: then all go in, or only what was staged before.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ticks(Option<Chosen>);

#[derive(Clone, Debug, Default, PartialEq)]
struct Chosen {
    // What a file without a choice of its own gets, also one that changes later.
    rest: bool,
    // The files with the other value.
    flipped: BTreeSet<String>,
    // The files that go in as they are staged.
    parts: BTreeSet<String>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tick {
    On,
    Off,
    Half,
}

// A changed file, once, with the state it has against the last commit.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub file: GitFile,
    // Something of it is staged and something is not.
    pub half: bool,
}

pub fn rows(files: &[GitFile]) -> Vec<Row> {
    let mut out: Vec<Row> = vec![];
    for f in files {
        let Some(row) = out.iter_mut().find(|r| r.file.path == f.path) else {
            out.push(Row {
                file: f.clone(),
                half: false,
            });
            continue;
        };
        let (index, disk) = if f.staged { (f, &row.file) } else { (&row.file, f) };
        let status = match (index.status.as_str(), disk.status.as_str()) {
            (_, "D") => "D",
            ("D", _) => "M",
            (s, _) => s,
        };
        row.file = GitFile {
            status: status.to_owned(),
            staged: true,
            conflict: f.conflict || row.file.conflict,
            ..f.clone()
        };
        row.half = true;
    }
    out
}

impl Ticks {
    // `halted` is while git waits for conflicts: then a tick is git's own staging.
    fn chosen(&self, rows: &[Row], halted: bool) -> Chosen {
        if let Some(chosen) = self.0.as_ref().filter(|_| !halted) {
            return chosen.clone();
        }
        let staged = || rows.iter().filter(|r| r.file.staged);
        let paths = |half: bool| {
            staged()
                .filter(|r| r.half == half)
                .map(|r| r.file.path.clone())
                .collect()
        };
        Chosen {
            rest: !halted && staged().next().is_none(),
            flipped: paths(false),
            parts: paths(true),
        }
    }

    pub fn all(&self, rows: &[Row], halted: bool) -> Vec<Tick> {
        let chosen = self.chosen(rows, halted);
        rows.iter().map(|r| chosen.of(r)).collect()
    }

    pub fn flip(&mut self, path: &str, rows: &[Row]) {
        let mut chosen = self.chosen(rows, false);
        let on = rows
            .iter()
            .find(|r| r.file.path == path)
            .is_some_and(|r| chosen.of(r) == Tick::On);
        chosen.parts.remove(path);
        if on == chosen.rest {
            chosen.flipped.insert(path.to_owned());
        } else {
            chosen.flipped.remove(path);
        }
        self.0 = Some(chosen);
    }

    pub fn flip_all(&mut self, rows: &[Row]) {
        self.0 = Some(Chosen {
            rest: heading(&self.all(rows, false)) != Tick::On,
            ..Chosen::default()
        });
    }

    // A part of the file was left out or put in, which git's staging then says.
    pub fn part(&mut self, path: &str, rows: &[Row]) {
        let mut chosen = self.chosen(rows, false);
        chosen.parts.insert(path.to_owned());
        self.0 = Some(chosen);
    }

    pub fn untouched(&self) -> bool {
        self.0.is_none()
    }
}

impl Chosen {
    fn of(&self, r: &Row) -> Tick {
        let path = &r.file.path;
        let on = match self.parts.contains(path) {
            true if r.half => return Tick::Half,
            true => r.file.staged,
            false => self.rest != self.flipped.contains(path),
        };
        if on { Tick::On } else { Tick::Off }
    }
}

// The tick of the list's heading.
pub fn heading(all: &[Tick]) -> Tick {
    if !all.is_empty() && all.iter().all(|t| *t == Tick::On) {
        Tick::On
    } else if all.iter().all(|t| *t == Tick::Off) {
        Tick::Off
    } else {
        Tick::Half
    }
}

pub fn count(all: &[Tick]) -> usize {
    all.iter().filter(|t| **t != Tick::Off).count()
}

// The files that go in whole, and those that go in as they are staged.
pub fn sent(rows: &[Row], all: &[Tick]) -> Picked {
    let of = |tick: Tick| {
        let on = rows.iter().zip(all).filter(|(_, t)| **t == tick);
        on.map(|(r, _)| r.file.path.clone()).collect()
    };
    Picked {
        files: of(Tick::On),
        parts: of(Tick::Half),
    }
}

// `outside` files are staged outside the folder and go in too.
pub fn commit_label(all: &[Tick], outside: usize) -> String {
    match count(all) {
        0 => "Choose files".into(),
        n if n + outside == 1 => "Commit 1 file".into(),
        n => format!("Commit {} files", n + outside),
    }
}

// While the last commit is changed, which may be its message only.
pub fn amend_label(all: &[Tick], outside: usize) -> String {
    match count(all) + outside {
        0 => "Change the message".into(),
        1 => "Change it and add 1 file".into(),
        n => format!("Change it and add {n} files"),
    }
}

// What a row says of its file at the end. `lines` are the ones gained and lost, where they are known.
pub fn row_end(f: &GitFile, lines: Option<(usize, usize)>) -> String {
    if f.conflict {
        return "Clash".into();
    }
    let word = match f.status.as_str() {
        "?" | "A" => Some("New"),
        "D" => Some("Deleted"),
        "R" => Some("Renamed"),
        _ => None,
    };
    let (add, del) = lines.unwrap_or_default();
    let counts = match (add, del) {
        (0, 0) => None,
        (_, 0) => Some(format!("+{add}")),
        (0, _) => Some(format!("−{del}")),
        _ => Some(format!("+{add} −{del}")),
    };
    match (word, counts) {
        (Some(word), Some(counts)) => format!("{word}, {counts}"),
        (word, counts) => word.map(str::to_owned).or(counts).unwrap_or_default(),
    }
}

// What a half tick means.
pub fn half_text(path: &str, status: &GitStatus) -> String {
    match status.parts.get(path) {
        Some(p) if p.goes < p.of => {
            let verb = if p.goes == 1 { "goes" } else { "go" };
            format!("{} of {} changes {verb} in", p.goes, p.of)
        }
        _ => "An older version goes in".into(),
    }
}

// Why not all files are ticked, before the user chose any.
pub fn picked_before(ticks: &Ticks, all: &[Tick], halted: bool) -> Option<String> {
    if halted || !ticks.untouched() || matches!(heading(all), Tick::On | Tick::Off) {
        return None;
    }
    Some(match count(all) {
        1 => "Only the file picked in a terminal or by the chat is ticked.".into(),
        n => format!("Only the {n} files picked in a terminal or by the chat are ticked."),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn status(of: &Value) -> GitStatus {
        let parts = of.get("parts").cloned().unwrap_or(json!({}));
        serde_json::from_value(json!({ "branch": "main", "files": of["files"], "parts": parts })).unwrap()
    }

    #[test]
    fn ticks_say_what_a_commit_holds() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../shared/fixtures/commit-ticks.json");
        let all: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        for case in all["cases"].as_array().unwrap() {
            let name = &case["name"];
            let halted = case.get("stopped").is_some();
            let outside = case["outside"].as_u64().unwrap_or(0) as usize;
            let mut now = status(case);
            let mut ticks = Ticks::default();
            for does in case["does"].as_array().unwrap() {
                let list = rows(&now.files);
                if let Some(path) = does["flip"].as_str() {
                    ticks.flip(path, &list);
                } else if let Some(path) = does["part"].as_str() {
                    ticks.part(path, &list);
                } else if does.get("files").is_some() {
                    now = status(does);
                } else {
                    ticks.flip_all(&list);
                }
            }
            let list = rows(&now.files);
            let on = ticks.all(&list, halted);
            let tick = |t: Tick| match t {
                Tick::On => json!(true),
                Tick::Off => json!(false),
                Tick::Half => json!("half"),
            };
            let shown: Vec<Value> = list
                .iter()
                .zip(&on)
                .map(|(r, t)| {
                    let mut row = json!({ "path": r.file.path, "status": r.file.status, "tick": tick(*t) });
                    if *t == Tick::Half {
                        row["under"] = half_text(&r.file.path, &now).into();
                    }
                    row
                })
                .collect();
            assert_eq!(json!(shown), case["rows"], "{name}");
            assert_eq!(tick(heading(&on)), case["all"], "{name}");
            assert_eq!(json!(commit_label(&on, outside)), case["button"], "{name}");
            let Picked { files, parts } = sent(&list, &on);
            assert_eq!(json!({ "files": files, "parts": parts }), case["sends"], "{name}");
            assert_eq!(json!(picked_before(&ticks, &on, halted)), case["line"], "{name}");
        }
        for case in all["ends"].as_array().unwrap() {
            let file: GitFile = serde_json::from_value(case["file"].clone()).unwrap();
            let lines = serde_json::from_value(case["lines"].clone()).unwrap();
            assert_eq!(json!(row_end(&file, lines)), case["end"]);
        }
        for case in all["amends"].as_array().unwrap() {
            let ticks = vec![Tick::On; case["ticks"].as_u64().unwrap() as usize];
            let outside = case["outside"].as_u64().unwrap() as usize;
            assert_eq!(json!(amend_label(&ticks, outside)), case["button"]);
        }
    }
}
