// The commits in the list of the review, under the files that are not committed. A commit unfolds to its files, and a file
// opens as what that commit changed in it (review.rs shows it).
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::*;

use super::explorer::{arrow, tree_line};
use super::{Explorer, FilesShown, fetch, parent_of};
use crate::diff::{counts, hide_entry};
use crate::net::{CommitFile, RecentCommit};
use crate::theme::{Colors, file_icon, kit, menu, tokens};
use crate::time::now_ms;
use crate::workspace::changes::history::made;

// Asks to show what a commit changed in a file.
pub struct OpenPast {
    pub hash: String,
    pub file: CommitFile,
}

impl EventEmitter<OpenPast> for Explorer {}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Line {
    Head(&'static str),
    // A file that is not committed, by its place in the rows.
    File(usize),
    Commit(usize),
    In(usize, usize),
    // Why a commit shows no files.
    Says(usize),
}

#[derive(Default)]
pub(super) struct Past {
    commits: Vec<RecentCommit>,
    files: HashMap<String, Result<Vec<CommitFile>, String>>,
    open: HashSet<String>,
    // The row the keys act on, when it is a commit or, with a path, a file of one.
    at: Option<(String, Option<String>)>,
    // Its first file opens once its files are read.
    opens: Option<String>,
    lines: Vec<Line>,
}

impl Explorer {
    pub(super) fn lists_past(&self) -> bool {
        self.review == Some(FilesShown::Changed) && self.found.is_none()
    }

    pub fn set_commits(&mut self, commits: &[RecentCommit], cx: &mut Context<Self>) {
        if self.past.commits != commits {
            self.past.commits = commits.to_vec();
            self.relist(cx);
        }
    }

    // Unfolds a commit and opens its first file.
    pub fn open_commit(&mut self, hash: &str, cx: &mut Context<Self>) {
        self.past.opens = Some(hash.to_owned());
        self.past.at = Some((hash.to_owned(), None));
        self.past.open.insert(hash.to_owned());
        self.reveal = true;
        match self.past.files.get(hash) {
            Some(Ok(_)) => self.open_first(cx),
            _ => self.read_commit(hash.to_owned(), cx),
        }
        self.relist(cx);
    }

    pub fn opens_commit(&self) -> bool {
        self.past.opens.is_some()
    }

    // A file as it is now shows, so no commit is picked.
    pub fn leave_commit(&mut self, cx: &mut Context<Self>) {
        self.past.opens = None;
        if self.past.at.take().is_some() {
            cx.notify();
        }
    }

    fn open_first(&mut self, cx: &mut Context<Self>) {
        let Some(hash) = self.past.opens.take() else { return };
        let files = self.past.files.get(&hash).and_then(|f| f.as_ref().ok());
        let shown = |f: &&CommitFile| self.sift.shows(&f.path);
        if let Some(file) = files.and_then(|f| f.iter().find(shown)).cloned() {
            self.open_past(hash, file, cx);
        }
    }

    fn open_past(&mut self, hash: String, file: CommitFile, cx: &mut Context<Self>) {
        self.past.at = Some((hash.clone(), Some(file.path.clone())));
        cx.emit(OpenPast { hash, file });
        cx.notify();
    }

    fn read_commit(&mut self, hash: String, cx: &mut Context<Self>) {
        self.past.files.remove(&hash);
        let (api, chat, of) = (self.api.clone(), self.chat.clone(), self.chat.clone());
        fetch(
            cx,
            move || (api.commit_details(&chat, &hash), hash),
            move |e, (r, hash), cx| {
                if e.chat != of {
                    return;
                }
                let read = r.map(|d| d.files).map_err(|err| err.to_string());
                e.past.files.insert(hash.clone(), read);
                if e.past.opens.as_ref() == Some(&hash) {
                    e.open_first(cx);
                }
                e.relist(cx);
            },
        );
    }

    fn turn_commit(&mut self, hash: &str, cx: &mut Context<Self>) {
        self.past.opens = None;
        self.past.at = Some((hash.to_owned(), None));
        if !self.past.open.remove(hash) {
            self.past.open.insert(hash.to_owned());
            if !matches!(self.past.files.get(hash), Some(Ok(_))) {
                self.read_commit(hash.to_owned(), cx);
            }
        }
        self.relist(cx);
    }

    // Lays out the list again and says where the picked row is.
    pub(super) fn list_past(&mut self) -> Option<usize> {
        let past = &self.past;
        let mut lines = vec![];
        if !self.rows.is_empty() && !past.commits.is_empty() {
            lines.push(Line::Head("Not committed"));
        }
        lines.extend((0..self.rows.len()).map(Line::File));
        if !past.commits.is_empty() {
            lines.push(Line::Head("Commits"));
        }
        for (i, commit) in past.commits.iter().enumerate() {
            lines.push(Line::Commit(i));
            if past.open.contains(&commit.hash) {
                match past.files.get(&commit.hash) {
                    Some(Ok(files)) if files.iter().any(|f| self.sift.shows(&f.path)) => {
                        let shown = files.iter().enumerate().filter(|(_, f)| self.sift.shows(&f.path));
                        lines.extend(shown.map(|(f, _)| Line::In(i, f)));
                    }
                    _ => lines.push(Line::Says(i)),
                }
            }
        }
        self.past.lines = lines;
        self.past.lines.iter().position(|l| self.is_at(*l))
    }

    // The changed files and those of the commits that are unfolded, each once.
    pub(super) fn past_paths(&self) -> Vec<String> {
        let open = self.past.commits.iter().filter(|c| self.past.open.contains(&c.hash));
        let files = open.filter_map(|c| self.past.files.get(&c.hash)?.as_ref().ok());
        let mut out: Vec<String> = self.reviewed.iter().map(|f| f.path.clone()).collect();
        out.extend(files.flatten().map(|f| f.path.clone()));
        let mut seen = HashSet::new();
        out.retain(|p| seen.insert(p.clone()));
        out
    }

    pub(super) fn past_count(&self) -> usize {
        self.past.lines.len()
    }

    fn file_in(&self, commit: usize, file: usize) -> Option<(&RecentCommit, &CommitFile)> {
        let commit = self.past.commits.get(commit)?;
        let files = self.past.files.get(&commit.hash)?.as_ref().ok()?;
        Some((commit, files.get(file)?))
    }

    fn is_at(&self, line: Line) -> bool {
        match (line, &self.past.at) {
            (Line::File(i), None) => self.rows.get(i).map(|r| &r.path) == self.selected.as_ref(),
            (Line::Commit(i), Some((hash, None))) => self.past.commits[i].hash == *hash,
            (Line::In(i, f), Some((hash, Some(path)))) => self
                .file_in(i, f)
                .is_some_and(|(c, file)| c.hash == *hash && file.path == *path),
            _ => false,
        }
    }

    // The arrows and Enter in this list; false for a key it does not use.
    pub(super) fn past_key(&mut self, key: &str, cx: &mut Context<Self>) -> bool {
        let at = self.past.lines.iter().position(|l| self.is_at(*l));
        let on = at.map(|i| self.past.lines[i]);
        match (key, on) {
            ("up" | "down", _) => {
                let stops = |l: &Line| !matches!(l, Line::Head(_) | Line::Says(_));
                let mut lines = self.past.lines.iter().copied().enumerate().filter(|(_, l)| stops(l));
                let to = match at {
                    Some(at) if key == "up" => lines.take_while(|(i, _)| *i < at).last(),
                    Some(at) => lines.find(|(i, _)| *i > at),
                    None => lines.next(),
                };
                if let Some((_, line)) = to {
                    self.pick_line(line, cx);
                }
            }
            ("left", Some(Line::In(i, _))) => self.pick_line(Line::Commit(i), cx),
            ("left" | "right" | "enter", Some(Line::Commit(i))) => {
                let hash = self.past.commits[i].hash.clone();
                let open = self.past.open.contains(&hash);
                match key {
                    "right" if open => return self.past_key("down", cx),
                    "left" if !open => {}
                    _ => self.turn_commit(&hash, cx),
                }
            }
            ("enter", Some(Line::In(i, f))) => {
                if let Some((commit, file)) = self.file_in(i, f) {
                    let (hash, file) = (commit.hash.clone(), file.clone());
                    self.open_past(hash, file, cx);
                }
            }
            ("left" | "right", _) => {}
            _ => return false,
        }
        true
    }

    fn pick_line(&mut self, line: Line, cx: &mut Context<Self>) {
        self.past.at = match line {
            Line::File(i) => {
                self.selected = self.rows.get(i).map(|r| r.path.clone());
                None
            }
            Line::Commit(i) => Some((self.past.commits[i].hash.clone(), None)),
            Line::In(i, f) => self
                .file_in(i, f)
                .map(|(c, file)| (c.hash.clone(), Some(file.path.clone()))),
            Line::Head(_) | Line::Says(_) => return,
        };
        self.reveal = true;
        self.relist(cx);
    }

    pub(super) fn past_row(&self, i: usize, keys: bool, c: &Colors, cx: &Context<Self>) -> AnyElement {
        let Some(line) = self.past.lines.get(i).copied() else {
            return div().into_any_element();
        };
        let picked = self.is_at(line);
        let hover = c.list_hover;
        let pressed = |d: Stateful<Div>| {
            d.cursor_pointer().map(|d| match picked {
                true => kit::picked(d, keys, c),
                false => d.hover(move |d| d.bg(hover)),
            })
        };
        let row = match line {
            Line::File(at) => return self.row(at, keys, c, cx),
            Line::Head(text) => tree_line(text, 0).text_color(c.fg_muted).child(text),
            Line::Commit(at) => {
                let commit = &self.past.commits[at];
                let hash = commit.hash.clone();
                pressed(tree_line(("past", at), 0))
                    .child(arrow(Some(self.past.open.contains(&hash)), c))
                    .child(kit::cut(commit.subject.clone()).flex_1().min_w_0())
                    .child(
                        div()
                            .flex_none()
                            .font_weight(FontWeight::NORMAL)
                            .text_color(c.fg_muted)
                            .child(made(commit.at as i64, now_ms())),
                    )
                    .on_click(cx.listener(move |e, _, window, cx| {
                        e.focus.focus(window, cx);
                        e.turn_commit(&hash, cx);
                    }))
            }
            Line::In(at, f) => {
                let Some((commit, file)) = self.file_in(at, f) else {
                    return div().into_any_element();
                };
                let name = file.path.rsplit('/').next().unwrap_or(&file.path);
                let (hash, clicked) = (commit.hash.clone(), file.clone());
                let hide = hide_entry(&file.path, &self.sifting(cx));
                let key = format!("past-{hash}-{}", file.path);
                let row = pressed(tree_line(ElementId::Name(format!("{hash}:{}", file.path).into()), 1))
                    .child(arrow(None, c))
                    .child(file_icon::icon(name, false, false))
                    .child(kit::cut(name.to_owned()).min_w_0())
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .text_ellipsis_middle()
                            .font_weight(FontWeight::NORMAL)
                            .text_color(c.fg_muted)
                            .children(self.twice_in(at, name).then(|| parent_of(&file.path).to_owned())),
                    )
                    .child(counts(file.add, file.del, c))
                    .on_click(cx.listener(move |e, _, window, cx| {
                        e.focus.focus(window, cx);
                        e.past.opens = None;
                        e.open_past(hash.clone(), clicked.clone(), cx);
                    }));
                let row = div().px(tokens::SPACE_8).child(row);
                return menu::on_right_click(&key, row, Rc::new(vec![hide]));
            }
            Line::Says(at) => {
                let text = match self.past.files.get(&self.past.commits[at].hash) {
                    None => "Loading…".to_owned(),
                    Some(Ok(files)) if !files.is_empty() => "No files to show".into(),
                    Some(Ok(_)) => "No files changed in this folder".into(),
                    Some(Err(why)) => format!("Could not load the commit: {why}"),
                };
                tree_line(("past-says", at), 1)
                    .text_color(c.fg_muted)
                    .child(kit::cut(text).min_w_0())
            }
        };
        div().px(tokens::SPACE_8).child(row).into_any_element()
    }

    // Two files of the commit have this name, so their folders tell them apart.
    fn twice_in(&self, commit: usize, name: &str) -> bool {
        let files = self.past.files.get(&self.past.commits[commit].hash);
        let files = files.and_then(|f| f.as_ref().ok()).into_iter().flatten();
        files.filter(|f| f.path.rsplit('/').next() == Some(name)).count() > 1
    }

    pub(super) fn picks_past(&self) -> bool {
        self.lists_past() && self.past.at.is_some()
    }
}
