// The changes of a turn as a list you step through. The phone has the same rules in chat/changes/Change.kt
// (`shared/fixtures/change-steps.json`).
use crate::protocol::{ReviewFile, ReviewHunk};

// A run of changed lines, or a whole file that has none. `k` is its place in the file.
#[derive(Clone, Copy)]
pub struct Change<'a> {
    pub file: &'a ReviewFile,
    pub hunk: Option<&'a ReviewHunk>,
    pub k: usize,
}

pub fn changes(files: &[ReviewFile]) -> Vec<Change<'_>> {
    let of = |file| {
        let whole = Change { file, hunk: None, k: 0 };
        let hunks = file.hunks.iter().enumerate();
        let mut all: Vec<Change> = hunks.map(|(k, h)| Change { k, hunk: Some(h), file }).collect();
        if all.is_empty() {
            all.push(whole);
        }
        all
    };
    files.iter().flat_map(of).collect()
}

impl Change<'_> {
    pub fn state(&self) -> Option<&str> {
        self.hunk.map_or(&self.file.state, |h| &h.state).as_deref()
    }

    pub fn name(&self) -> String {
        let name = self.hunk.map_or(&self.file.name, |h| &h.name);
        match (name, self.hunk) {
            (Some(name), _) => name.clone(),
            (None, Some(h)) => format!("Line {}", h.line),
            _ if self.file.created => "New file".into(),
            _ if self.file.large => "Large change".into(),
            _ => "Binary file".into(),
        }
    }
}

// The one to decide next: the first after `at` that is open, else the first of all.
pub fn next(all: &[Change], at: Option<usize>) -> Option<usize> {
    let open = |i: &usize| all[*i].state().is_none() && Some(*i) != at;
    let from = at.map_or(0, |at| at + 1).min(all.len());
    (from..all.len()).find(open).or_else(|| (0..from).find(open))
}

pub fn changed(files: usize) -> String {
    format!("It changed {files} file{}", if files == 1 { "" } else { "s" })
}

pub fn undo_all(count: usize) -> String {
    match count {
        1 => "Undo the change?".into(),
        n => format!("Undo all {n} changes?"),
    }
}
