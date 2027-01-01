// The file list: the chat folder as a tree (folders open on click and load on first open, files open beside it, a changed
// name is yellow and a new one green), and in its place the files whose name has the words of the field. It creates, renames
// (a new folder in the path moves it) and deletes (to the trash). Only the rows in view are drawn.
use crate::page_text::PageText;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

use crate::theme::menu::{self, Entry};
use gpui_kit::component::Sizable;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::*;
use tilework_gpui::{Button, Choices, Modal};

use super::past::Past;
use super::{
    FilesShown, OpenFile, PreviewFile, TREE, TreeRow, best_matches, changed_rows, fetch, join, moved_path, page,
    parent_of, tree_rows,
};
use crate::diff::{Sift, Sifting, counts, hide_entry};
use crate::hub::board::bar::bar_row;
use crate::net::{Api, GraphCommit, NO_ANSWER, NO_SERVER, TreeEntry};
use crate::settings::prefs::Prefs;
use crate::theme::press::on;
use crate::theme::{Colors, Theme, dialog, file_icon, kit, tokens};

// A repo with up to this many files and folders at its top opens with those folders unfolded.
const FEW: usize = 8;
// The names a search shows at most.
const FOUND: usize = 200;
// The arrow, the icon and the name start this far in, and each folder deeper one step more.
const INDENT: Pixels = tokens::SPACE_12;

#[derive(Debug, Clone, PartialEq)]
enum Edit {
    Create { parent: String, dir: bool },
    Rename { from: String },
}

pub struct Explorer {
    pub(super) api: Api,
    pub(super) chat: String,
    dirs: HashMap<String, Vec<TreeEntry>>,
    expanded: HashSet<String>,
    loading: HashSet<String>,
    // The chat's repo is not listed yet since the chat opened.
    fresh: bool,
    pub rows: Vec<TreeRow>,
    pub selected: Option<String>,
    edit: Option<Edit>,
    confirm_delete: bool,
    error: Option<String>,
    // Why a folder could not be listed.
    unread: Option<String>,
    input: Entity<InputState>,
    // The file the editor shows.
    pub shown: Option<String>,
    root: String,
    cwd: String,
    // The project's folder, by which the choice of files is kept.
    project: String,
    files_shown: FilesShown,
    // The review shows the changed files in one list, or all, whatever the page Files shows.
    pub(super) review: Option<FilesShown>,
    pub(super) past: Past,
    // Which changed files the review lists.
    pub(super) sift: Sift,
    pub(super) reviewed: Vec<Reviewed>,
    pub focus: FocusHandle,
    changed: HashMap<String, String>,
    // The open files with text that is not saved.
    pub unsaved: HashSet<String>,
    // The words of the field over the tree, and the files that have them once they are found.
    find: Entity<InputState>,
    pub(super) found: Option<Vec<TreeRow>>,
    // Every file of the folder, read when the field is used or no file is open.
    files: Option<Arc<Vec<String>>>,
    finding: Option<Task<()>>,
    // The shown file's row is scrolled to once its folders are listed.
    pub(super) reveal: bool,
    scroll: UniformListScrollHandle,
    _subs: [Subscription; 2],
}

// What an entry of a menu does with the selected file.
pub type Act = fn(&mut Explorer, &mut Window, &mut Context<Explorer>);

impl Explorer {
    // What a chat reads of it: the folder and the file or folder you selected.
    pub fn page_text(&self) -> String {
        PageText::new("Explorer")
            .fact(
                "Explorer shows the folder",
                if self.root.is_empty() { &self.cwd } else { &self.root },
            )
            .fact("Selected in the Explorer", self.selected.as_deref().unwrap_or_default())
            .text
    }
}

impl EventEmitter<OpenFile> for Explorer {}
impl EventEmitter<PreviewFile> for Explorer {}

// A file or folder was moved to `to`, or deleted without one.
pub struct Moved {
    pub from: String,
    pub to: Option<String>,
}

impl EventEmitter<Moved> for Explorer {}

// Another choice of files for the project in this folder.
pub struct ShowFiles {
    pub project: String,
    pub shown: FilesShown,
}

impl EventEmitter<ShowFiles> for Explorer {}

// Asks to show what a commit changed in a file.
pub struct ShowCommit {
    pub commit: GraphCommit,
    pub path: String,
}

impl EventEmitter<ShowCommit> for Explorer {}

// A changed file as the review lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reviewed {
    pub path: String,
    pub lines: (usize, usize),
}

fn review_rows(files: &[Reviewed], sift: &Sift) -> Vec<TreeRow> {
    let row = |f: &Reviewed| TreeRow {
        path: f.path.clone(),
        name: f.path.rsplit('/').next().unwrap_or(&f.path).to_owned(),
        dir: false,
        depth: 0,
    };
    files.iter().filter(|f| sift.shows(&f.path)).map(row).collect()
}

impl Explorer {
    pub fn new(api: Api, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx));
        let sub = cx.subscribe(&input, |e, _, ev: &InputEvent, cx| {
            if let InputEvent::PressEnter { .. } = ev {
                e.submit(cx);
            }
        });
        let find = cx.new(|cx| InputState::new(window, cx).placeholder("Find"));
        let typed = cx.subscribe(&find, |e, _, ev: &InputEvent, cx| match ev {
            InputEvent::Change => e.search(cx),
            InputEvent::Focus => e.read_files(cx),
            _ => {}
        });
        Self {
            api,
            chat: String::new(),
            dirs: HashMap::new(),
            expanded: HashSet::new(),
            loading: HashSet::new(),
            fresh: true,
            rows: vec![],
            selected: None,
            edit: None,
            confirm_delete: false,
            error: None,
            unread: None,
            input,
            shown: None,
            root: String::new(),
            cwd: String::new(),
            project: String::new(),
            files_shown: FilesShown::default(),
            review: None,
            past: Past::default(),
            sift: Sift::default(),
            reviewed: vec![],
            focus: cx.focus_handle(),
            changed: HashMap::new(),
            unsaved: HashSet::new(),
            find,
            found: None,
            files: None,
            finding: None,
            reveal: false,
            scroll: UniformListScrollHandle::new(),
            _subs: [sub, typed],
        }
    }

    // The files are in `dir`, the chat's worktree or its folder; the title is the project's name.
    pub fn set_root(&mut self, cwd: &str, dir: &str, cx: &mut Context<Self>) {
        self.cwd = dir.trim_end_matches('/').to_owned();
        if self.project != cwd {
            self.project = cwd.to_owned();
            let kept = cx.try_global::<Prefs>().and_then(|p| p.files_shown.get(cwd));
            self.files_shown = kept.map(|id| FilesShown::of(id)).unwrap_or_default();
            self.relist(cx);
        }
        let name = cwd.trim_end_matches('/').rsplit('/').next().unwrap_or(cwd).to_owned();
        if name != self.root {
            self.root = name;
            cx.notify();
        }
    }

    pub fn set_shown(&mut self, shown: Option<String>, cx: &mut Context<Self>) {
        if shown == self.shown {
            return;
        }
        self.shown = shown.clone();
        if let Some(path) = shown {
            let mut p = parent_of(&path);
            while !p.is_empty() {
                self.expanded.insert(p.to_owned());
                p = parent_of(p);
            }
            self.selected = Some(path);
            self.reveal = true;
            self.relist(cx);
        }
        cx.notify();
    }

    pub fn set_unsaved(&mut self, unsaved: HashSet<String>, cx: &mut Context<Self>) {
        if self.unsaved != unsaved {
            self.unsaved = unsaved;
            cx.notify();
        }
    }

    // Reads the names of all files, for the field and for their count.
    pub fn read_files(&mut self, cx: &mut Context<Self>) {
        if self.chat.is_empty() {
            return;
        }
        let (api, chat, of) = (self.api.clone(), self.chat.clone(), self.chat.clone());
        fetch(
            cx,
            move || api.files(&chat),
            move |e, r, cx| {
                if e.chat != of {
                    return;
                }
                match r {
                    Ok(files) => e.files = Some(Arc::new(files)),
                    Err(err) => e.unread = Some(err.to_string()),
                }
                e.search(cx);
            },
        );
    }

    // How many files the folder has, once they are read.
    pub fn count(&self) -> Option<usize> {
        self.files.as_ref().map(|f| f.len())
    }

    // Finds the names off the main thread: a big folder has tens of thousands of them.
    fn search(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        let words = self.find.read(cx).value().trim().to_owned();
        if words.is_empty() {
            (self.found, self.finding) = (None, None);
            return;
        }
        let Some(files) = self.files.clone() else { return };
        let work = cx.background_spawn(async move {
            let row = |path: &str| TreeRow {
                path: path.to_owned(),
                name: path.rsplit('/').next().unwrap_or(path).to_owned(),
                dir: false,
                depth: 0,
            };
            let found = best_matches(&files, &words, FOUND);
            found.into_iter().map(|(path, _)| row(path)).collect::<Vec<_>>()
        });
        self.finding = Some(cx.spawn(async move |e, cx| {
            let found = work.await;
            let _ = e.update(cx, |e, cx| {
                e.found = Some(found);
                e.scroll.scroll_to_item(0, ScrollStrategy::Top);
                cx.notify();
            });
        }));
    }

    // The rows that show: what was found, else the tree.
    fn listed(&self) -> &[TreeRow] {
        self.found.as_deref().unwrap_or(&self.rows)
    }

    pub fn load_git(&mut self, cx: &mut Context<Self>) {
        if self.chat.is_empty() {
            return;
        }
        let (api, chat) = (self.api.clone(), self.chat.clone());
        fetch(
            cx,
            move || api.git_status(&chat),
            |e, r, cx| {
                if let Ok(st) = r {
                    e.changed = st.files.into_iter().map(|f| (f.path, f.status)).collect();
                    e.relist(cx);
                }
            },
        );
    }

    pub fn copy_path(&self, path: &str, absolute: bool, cx: &mut Context<Self>) {
        let text = if absolute {
            join(&self.cwd, path)
        } else {
            path.to_owned()
        };
        cx.write_to_clipboard(ClipboardItem::new_string(text));
    }

    fn key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.edit.is_some() {
            return;
        }
        let k = &ev.keystroke;
        let plain = !k.modifiers.modified();
        if plain && self.lists_past() && self.past_key(&k.key, cx) {
            return cx.stop_propagation();
        }
        // The other keys act on a file of the folder, which a row of a commit is not.
        if self.picks_past() {
            return;
        }
        match k.key.as_str() {
            "up" if plain => self.step(false, cx),
            "down" if plain => self.step(true, cx),
            "left" if plain => self.fold(cx),
            "right" if plain => self.unfold(cx),
            "enter" if plain => {
                if let Some(row) = self.selected_row().cloned() {
                    self.click(&row, false, cx);
                }
            }
            "n" if plain => self.create(false, window, cx),
            "f2" => self.rename(window, cx),
            "backspace" if k.modifiers.platform => self.delete(cx),
            "delete" => self.delete(cx),
            _ => return,
        }
        cx.stop_propagation();
    }

    fn pick(&mut self, path: String, cx: &mut Context<Self>) {
        self.selected = Some(path);
        self.reveal = true;
        self.relist(cx);
    }

    fn step(&mut self, down: bool, cx: &mut Context<Self>) {
        let at = self
            .selected
            .as_ref()
            .and_then(|s| self.listed().iter().position(|r| &r.path == s));
        let to = match at {
            Some(i) if down => i + 1,
            Some(i) => i.saturating_sub(1),
            None => 0,
        };
        if let Some(path) = self.listed().get(to).map(|r| r.path.clone()) {
            self.pick(path, cx);
        }
    }

    // Folds the open folder, or goes up to the folder the row is in.
    fn fold(&mut self, cx: &mut Context<Self>) {
        let Some(row) = self.selected_row().cloned() else {
            return;
        };
        if row.dir && self.expanded.contains(&row.path) {
            self.click(&row, false, cx);
        } else if row.depth > 0 {
            self.pick(parent_of(&row.path).to_owned(), cx);
        }
    }

    fn unfold(&mut self, cx: &mut Context<Self>) {
        let Some(row) = self.selected_row().filter(|r| r.dir).cloned() else {
            return;
        };
        if self.expanded.contains(&row.path) {
            self.step(true, cx);
        } else {
            self.click(&row, false, cx);
        }
    }

    fn show_files(&mut self, shown: FilesShown, cx: &mut Context<Self>) {
        self.files_shown = shown;
        cx.emit(ShowFiles {
            project: self.project.clone(),
            shown,
        });
        self.relist(cx);
    }

    pub fn reviews(&self) -> bool {
        self.review.is_some()
    }

    fn showing(&self) -> FilesShown {
        self.review.unwrap_or(self.files_shown)
    }

    pub fn review_all(&mut self, all: bool, cx: &mut Context<Self>) {
        self.review = Some(if all { FilesShown::Every } else { FilesShown::Changed });
        self.relist(cx);
    }

    pub fn leave_review(&mut self, cx: &mut Context<Self>) {
        if self.review.take().is_some() {
            self.relist(cx);
        }
    }

    pub fn set_reviewed(&mut self, files: Vec<Reviewed>, cx: &mut Context<Self>) {
        if self.reviewed != files {
            self.reviewed = files;
            self.relist(cx);
        }
    }

    fn collapse_all(&mut self, cx: &mut Context<Self>) {
        self.expanded.clear();
        self.relist(cx);
    }

    pub fn set_chat(&mut self, chat: &str, cx: &mut Context<Self>) {
        self.chat = chat.to_owned();
        self.dirs.clear();
        self.expanded.clear();
        self.loading.clear();
        self.fresh = true;
        self.selected = None;
        self.confirm_delete = false;
        self.edit = None;
        self.unread = None;
        self.files = None;
        self.found = None;
        self.finding = None;
        self.changed.clear();
        self.past = Past::default();
        self.sift = Sift::default();
        self.relist(cx);
        self.load_git(cx);
    }

    // Lists every loaded folder again.
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        let mut paths: Vec<String> = self.dirs.keys().cloned().collect();
        if paths.is_empty() {
            paths.push(String::new());
        }
        for p in paths {
            self.load(p, cx);
        }
        self.load_git(cx);
        // The names are read again when they are used the next time.
        if self.files.is_some() {
            self.read_files(cx);
        }
    }

    fn load(&mut self, path: String, cx: &mut Context<Self>) {
        if self.chat.is_empty() || !self.loading.insert(path.clone()) {
            return;
        }
        let (api, chat, of) = (self.api.clone(), self.chat.clone(), self.chat.clone());
        fetch(
            cx,
            move || (api.dir(&chat, &path), path),
            move |e, (r, path), cx| {
                // Another chat opened since.
                if e.chat != of {
                    return;
                }
                e.loading.remove(&path);
                match r {
                    Ok(list) => {
                        e.unread = None;
                        if path.is_empty() && std::mem::take(&mut e.fresh) {
                            e.unfold_top(&list);
                        }
                        e.dirs.insert(path, list);
                    }
                    Err(err) => {
                        let text = err.to_string();
                        let (had, root) = (e.dirs.contains_key(&path), path.is_empty());
                        // What is listed stays while the server is away. A folder gone since is dropped, so it is
                        // not asked for again.
                        if !(had && (root || text == NO_SERVER || text == NO_ANSWER)) {
                            e.expanded.remove(&path);
                            e.dirs.remove(&path);
                        }
                        if !had || root || text == NO_SERVER || text == NO_ANSWER {
                            e.unread = Some(text);
                        }
                        // A list without the root asks for it again at once.
                        if !e.dirs.contains_key("") {
                            cx.notify();
                            return;
                        }
                    }
                }
                e.relist(cx);
            },
        );
    }

    fn unfold_top(&mut self, top: &[TreeEntry]) {
        let shown = || top.iter().filter(|t| !t.hidden);
        if shown().count() <= FEW {
            self.expanded.extend(shown().filter(|t| t.dir).map(|t| t.name.clone()));
        }
    }

    pub(super) fn relist(&mut self, cx: &mut Context<Self>) {
        let (rows, missing) = match self.showing() {
            FilesShown::Changed if self.review.is_some() => (review_rows(&self.reviewed, &self.sift), vec![]),
            FilesShown::Changed => (changed_rows(&self.changed), vec![]),
            shown => tree_rows(&self.dirs, &self.expanded, shown == FilesShown::Ignored),
        };
        self.rows = rows;
        let past = self.lists_past().then(|| self.list_past());
        let of_path = |s: &String| self.listed().iter().position(|r| &r.path == s);
        if self.reveal
            && let Some(i) = past.unwrap_or_else(|| self.selected.as_ref().and_then(of_path))
        {
            self.reveal = false;
            self.scroll.scroll_to_item(i, ScrollStrategy::Nearest);
        }
        for p in missing {
            self.load(p, cx);
        }
        cx.notify();
    }

    pub fn show_row(&mut self, row: &TreeRow, cx: &mut Context<Self>) {
        if row.dir && self.expanded.contains(&row.path) {
            return;
        }
        self.click(row, true, cx);
    }

    // A single click previews a file, a double click keeps it open.
    fn click(&mut self, row: &TreeRow, preview: bool, cx: &mut Context<Self>) {
        self.selected = Some(row.path.clone());
        self.confirm_delete = false;
        self.leave_commit(cx);
        if row.dir && self.showing() == FilesShown::Changed {
            // Its folders are always open.
            cx.notify();
        } else if row.dir {
            if !self.expanded.remove(&row.path) {
                self.expanded.insert(row.path.clone());
            }
            self.relist(cx);
        } else if preview {
            cx.emit(PreviewFile {
                path: row.path.clone(),
                line: None,
            });
            cx.notify();
        } else {
            cx.emit(OpenFile {
                path: row.path.clone(),
                line: None,
            });
            cx.notify();
        }
    }

    fn selected_row(&self) -> Option<&TreeRow> {
        self.selected
            .as_ref()
            .and_then(|s| self.listed().iter().find(|r| &r.path == s))
    }

    fn start(&mut self, edit: Edit, window: &mut Window, cx: &mut Context<Self>) {
        let text = match &edit {
            Edit::Rename { from } => from.clone(),
            Edit::Create { .. } => String::new(),
        };
        self.edit = Some(edit);
        self.error = None;
        self.input.update(cx, |i, cx| {
            i.set_value(text, window, cx);
            i.focus(window, cx);
        });
        cx.notify();
    }

    pub fn create(&mut self, dir: bool, window: &mut Window, cx: &mut Context<Self>) {
        let parent = match self.selected_row() {
            Some(r) if r.dir => r.path.clone(),
            Some(r) => parent_of(&r.path).to_owned(),
            None => String::new(),
        };
        // The new row stands in the tree.
        self.find.update(cx, |f, cx| f.set_value("", window, cx));
        self.found = None;
        if self.lists_past() {
            self.review_all(true, cx);
        }
        if !parent.is_empty() {
            self.expanded.insert(parent.clone());
            self.relist(cx);
        }
        let at = self.new_at(&parent);
        self.scroll.scroll_to_item(at, ScrollStrategy::Nearest);
        self.start(Edit::Create { parent, dir }, window, cx);
    }

    // The place in the list of the row a new file is named in: the first one of its folder.
    fn new_at(&self, parent: &str) -> usize {
        self.rows.iter().position(|r| r.path == parent).map_or(0, |i| i + 1)
    }

    // The file or folder a menu was opened for.
    pub fn act_on(&mut self, path: &str, act: Act, window: &mut Window, cx: &mut Context<Self>) {
        self.selected = Some(path.to_owned());
        act(self, window, cx);
    }

    pub fn rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(from) = self.selected.clone() {
            self.start(Edit::Rename { from }, window, cx);
        }
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        let Some(edit) = self.edit.clone() else {
            return;
        };
        let text = self.input.read(cx).value().trim().trim_matches('/').to_owned();
        if text.is_empty() {
            return;
        }
        let (api, chat) = (self.api.clone(), self.chat.clone());
        let (target, open) = match &edit {
            Edit::Create { parent, dir } => (join(parent, &text), !dir),
            Edit::Rename { .. } => (text.clone(), false),
        };
        let to = target.clone();
        fetch(
            cx,
            move || match edit {
                Edit::Create { dir, .. } => api.create(&chat, &to, dir),
                Edit::Rename { from } => api.rename(&chat, &from, &to).map(|_| ()),
            },
            move |e, r, cx| match r {
                Ok(()) => {
                    if let Some(Edit::Rename { from }) = &e.edit {
                        cx.emit(Moved {
                            from: from.clone(),
                            to: Some(target.clone()),
                        });
                    }
                    e.moved(target.clone());
                    e.edit = None;
                    e.selected = Some(target.clone());
                    if open {
                        cx.emit(OpenFile {
                            path: target,
                            line: None,
                        });
                    }
                    e.refresh(cx);
                }
                Err(err) => {
                    let what = match &e.edit {
                        Some(Edit::Rename { .. }) => "renamed",
                        _ => "created",
                    };
                    e.error = Some(format!("Not {what}: {err}"));
                    cx.notify();
                }
            },
        );
    }

    // Keeps a renamed folder open under its new path, and opens the folders a move went into.
    fn moved(&mut self, to: String) {
        if let Some(Edit::Rename { from }) = &self.edit {
            self.expanded = self
                .expanded
                .iter()
                .map(|p| moved_path(p, from, &to).unwrap_or_else(|| p.clone()))
                .collect();
            self.dirs.retain(|p, _| moved_path(p, from, &to).is_none());
        }
        let mut p = parent_of(&to);
        while !p.is_empty() {
            self.expanded.insert(p.to_owned());
            p = parent_of(p);
        }
    }

    // Asks first; the dialog's button is `delete_now`.
    pub fn delete(&mut self, cx: &mut Context<Self>) {
        self.confirm_delete = self.selected.is_some();
        cx.notify();
    }

    fn delete_now(&mut self, cx: &mut Context<Self>) {
        self.confirm_delete = false;
        cx.notify();
        let Some(path) = self.selected.clone() else {
            return;
        };
        self.error = None;
        let (api, chat, p) = (self.api.clone(), self.chat.clone(), path.clone());
        fetch(
            cx,
            move || api.delete(&chat, &p),
            move |e, r, cx| {
                match r {
                    Ok(()) => {
                        e.selected = None;
                        e.expanded.retain(|x| moved_path(x, &path, "").is_none());
                        cx.emit(Moved { from: path, to: None });
                    }
                    Err(err) => e.error = Some(format!("Not deleted: {err}")),
                }
                e.refresh(cx);
            },
        );
    }

    fn cancel(&mut self, cx: &mut Context<Self>) {
        self.edit = None;
        self.error = None;
        cx.notify();
    }
}

impl Explorer {
    // Files or Search, and at their end which files show and what can be made.
    fn bar(&self, cx: &Context<Self>) -> Div {
        let me = cx.entity();
        if self.review.is_some() {
            let at = usize::from(self.showing() != FilesShown::Changed);
            let pick = Choices::pills("review-files", "Which files", ["Changed", "All files"], at);
            let pick = pick.on_pick(move |i, _, cx| {
                let all = *i == 1;
                me.update(cx, |e, cx| e.review_all(all, cx));
            });
            let langs = self.lists_past().then(|| {
                let langs = self.sift.button("review-langs", &self.past_paths(), &self.sifting(cx));
                div().flex().flex_1().justify_end().children(langs)
            });
            return bar_row().child(pick).children(langs);
        }
        let shown = FilesShown::ALL.map(|shown| {
            let me = me.clone();
            Entry::new(shown.label(), "", move |_, cx| {
                me.update(cx, |e, cx| e.show_files(shown, cx));
            })
            .on(shown == self.files_shown)
        });
        let entry = |label: &'static str, icon: &'static str, act: Act| {
            let me = me.clone();
            Entry::new(label, icon, move |window, cx| me.update(cx, |e, cx| act(e, window, cx)))
        };
        let mut which = shown.to_vec();
        which.push(entry("Fold all folders", "collapse-all", |e, _, cx| e.collapse_all(cx)).apart());
        which.push(entry("Refresh", "refresh", |e, _, cx| e.refresh(cx)));
        let new = vec![
            entry("New file", "new-file", |e, w, cx| e.create(false, w, cx)),
            entry("New folder", "new-folder", |e, w, cx| e.create(true, w, cx)),
        ];
        page::pane_bar(0)
            .child(menu::filter_on(
                "ex-filter",
                self.files_shown != FilesShown::Every,
                which,
            ))
            .child(menu::icon("ex-new", "add", "New", new))
    }

    pub(super) fn sifting(&self, cx: &Context<Self>) -> Sifting {
        let me = cx.weak_entity();
        Rc::new(move |sifts, cx| {
            let _ = me.update(cx, |e, cx| {
                e.sift.take(sifts);
                e.relist(cx);
            });
        })
    }

    // How many of the changed files the review lists, while it is not all.
    fn sift_line(&self, c: &Colors, cx: &Context<Self>) -> Option<Div> {
        let paths = self.lists_past().then(|| self.past_paths())?;
        let line = self.sift.line_counted("review-sift", &paths, &self.sifting(cx), c)?;
        Some(line.px(tokens::SPACE_16).pb(tokens::SPACE_8))
    }

    // The field a new file or folder gets its name in, as a row of the tree.
    fn new_row(&self, depth: usize, dir: bool, c: &Colors, cx: &Context<Self>) -> AnyElement {
        let name = div()
            .flex_1()
            .min_w_0()
            .rounded(tokens::R_ROW)
            .border_1()
            .border_color(c.focus)
            .bg(c.field)
            .child(Input::new(&self.input).appearance(false).xsmall());
        tree_line("ex-new-row", depth)
            .capture_key_down(cx.listener(|e, ev: &KeyDownEvent, window, cx| {
                if ev.keystroke.key == "escape" {
                    e.cancel(cx);
                    e.focus.focus(window, cx);
                    cx.stop_propagation();
                }
            }))
            .child(arrow(None, c))
            .child(file_icon::icon("", dir, false))
            .child(name)
            .into_any_element()
    }

    pub(super) fn row(&self, i: usize, keys: bool, c: &Colors, cx: &Context<Self>) -> AnyElement {
        let Some(row) = self.listed().get(i) else {
            return div().into_any_element();
        };
        let picked = self.selected.as_deref() == Some(row.path.as_str()) && !self.picks_past();
        let open = self.showing() == FilesShown::Changed || self.expanded.contains(&row.path);
        let color = match self.changed.get(&row.path).map(String::as_str) {
            Some("?" | "A" | "U") => c.ok,
            Some("D") => c.err,
            Some(_) => c.modified,
            None => c.fg,
        };
        // Where a file that was found is.
        let listed = self.review.is_some() && self.showing() == FilesShown::Changed && self.found.is_none();
        let twice = listed && self.rows.iter().filter(|r| r.name == row.name).count() > 1;
        let folder = (self.found.is_some() || twice).then(|| parent_of(&row.path).to_owned());
        let lines = self.reviewed.iter().find(|f| listed && f.path == row.path);
        let lines = lines.map(|f| f.lines);
        let (hover, clicked) = (c.list_hover, row.clone());
        let line = tree_line(ElementId::Name(row.path.clone().into()), row.depth)
            .cursor_pointer()
            .map(|d| match picked {
                true => kit::picked(d, keys, c),
                false => d.hover(move |d| d.bg(hover)),
            })
            .child(arrow(row.dir.then_some(open), c))
            .child(file_icon::icon(&row.name, row.dir, open))
            .child(kit::cut(row.name.clone()).min_w_0().text_color(color))
            .children(folder.map(|f| {
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .text_ellipsis_middle()
                    .font_weight(FontWeight::NORMAL)
                    .text_color(c.fg_muted)
                    .child(f)
            }))
            .when(lines.is_some() && !twice, |d| d.child(div().flex_1()))
            .children(self.unsaved.contains(&row.path).then(|| {
                div()
                    .id("not-saved")
                    .flex_none()
                    .aria_label("Not saved")
                    .child(kit::icon("circle-filled", tokens::ICON_SMALL, c.fg_muted))
            }))
            .children(lines.map(|(add, del)| counts(add, del, c)))
            .on_click(cx.listener(move |e, ev: &ClickEvent, window, cx| {
                e.focus.focus(window, cx);
                e.click(&clicked, ev.click_count() < 2, cx);
            }));
        let me = cx.entity();
        let entry = |label: &'static str, icon: &'static str, act: Act| {
            let (me, path) = (me.clone(), row.path.clone());
            Entry::new(label, icon, move |window, cx| {
                me.update(cx, |e, cx| e.act_on(&path, act, window, cx));
            })
        };
        let copy = |absolute: bool| -> Act {
            if absolute {
                |e, _, cx| e.copy_path(&e.selected.clone().unwrap_or_default(), true, cx)
            } else {
                |e, _, cx| e.copy_path(&e.selected.clone().unwrap_or_default(), false, cx)
            }
        };
        let mut entries = vec![];
        if listed {
            entries.push(hide_entry(&row.path, &self.sifting(cx)));
        }
        entries.extend([
            entry("New file", "new-file", |e, w, cx| e.create(false, w, cx)),
            entry("New folder", "new-folder", |e, w, cx| e.create(true, w, cx)),
            entry("Copy path", "copy", copy(true)).apart(),
            entry("Copy path in the project", "copy", copy(false)),
            entry("Rename or move", "edit", |e, w, cx| e.rename(w, cx))
                .keys("f2")
                .apart(),
            entry("Delete", "trash", |e, _, cx| e.delete(cx))
                .keys("secondary-backspace")
                .danger(),
        ]);
        menu::on_right_click(&row.path, div().px(tokens::SPACE_8).child(line), Rc::new(entries))
    }

    // The rows in view of the tree, or of what was found.
    fn tree(&self, keys: bool, cx: &mut Context<Self>) -> UniformList {
        let new = match &self.edit {
            Some(Edit::Create { parent, dir }) => {
                let depth = if parent.is_empty() {
                    0
                } else {
                    parent.split('/').count()
                };
                Some((self.new_at(parent), depth, *dir))
            }
            _ => None,
        };
        let past = self.lists_past();
        let count = match past {
            true => self.past_count(),
            false => self.listed().len() + usize::from(new.is_some()),
        };
        let rows = cx.processor(move |e, range: std::ops::Range<usize>, _, cx| {
            let c = Theme::of(cx).c;
            range
                .map(|i| match new {
                    _ if past => e.past_row(i, keys, &c, cx),
                    Some((at, depth, dir)) if i == at => {
                        let row = e.new_row(depth, dir, &c, cx);
                        div().px(tokens::SPACE_8).child(row).into_any_element()
                    }
                    Some((at, ..)) if i > at => e.row(i - 1, keys, &c, cx),
                    _ => e.row(i, keys, &c, cx),
                })
                .collect::<Vec<_>>()
        });
        uniform_list("explorer-rows", count, rows)
            .track_scroll(&self.scroll)
            .flex_1()
    }

    // Asks before a file goes, or for its new path.
    fn question(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if let Some(Edit::Rename { .. }) = &self.edit {
            let close = Rc::new(on(cx, |e: &mut Self, window, cx| {
                e.cancel(cx);
                e.focus.focus(window, cx);
            }));
            let (cancel, save) = (close.clone(), on(cx, |e: &mut Self, _, cx| e.submit(cx)));
            let ask = Modal::new("ex-rename", "Rename or move", move |_, window, cx| close(window, cx))
                .focus(&self.input.focus_handle(cx))
                .child(Input::new(&self.input))
                .children(self.error.clone().map(|e| kit::error_line(e, &Theme::of(cx).c)))
                .button(Button::new("ex-rename-no", "Cancel").on_click(move |_, window, cx| cancel(window, cx)))
                .button(
                    Button::new("ex-rename-yes", "Rename")
                        .primary()
                        .on_click(move |_, window, cx| save(window, cx)),
                );
            return Some(ask.into_any_element());
        }
        let path = self.selected.as_deref().filter(|_| self.confirm_delete)?;
        let name = path.rsplit('/').next().unwrap_or(path);
        let ask = dialog::dialog(
            "ex-delete",
            format!("Move {name} to the Trash?"),
            "You can put it back from the Trash in Finder.",
            "Move to Trash",
            cx.listener(|e, _, _, cx| e.delete_now(cx)),
            cx.listener(|e, _, _, cx| {
                e.confirm_delete = false;
                cx.notify();
            }),
        );
        Some(ask.deletes().into_any_element())
    }
}

// A row of the tree, `depth` folders deep.
pub(super) fn tree_line(id: impl Into<ElementId>, depth: usize) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .w_full()
        .items_center()
        .gap(tokens::SPACE_6)
        .h(tokens::H_TREE)
        .pl(tokens::SPACE_8 + INDENT * depth as f32)
        .pr(tokens::SPACE_8)
        .rounded(tokens::SPACE_6)
        .text_size(tokens::TEXT_META)
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
}

// The arrow of a folder. A file keeps its room.
pub(super) fn arrow(open: Option<bool>, c: &Colors) -> Div {
    let icon = open.map(|open| if open { "fold-open" } else { "fold-shut" });
    div()
        .flex()
        .flex_none()
        .w(tokens::ICON_SMALL)
        .children(icon.map(|name| kit::icon(name, tokens::ICON_SMALL, c.fg_muted)))
}

impl Render for Explorer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = Theme::of(cx).c;
        let keys = self.focus.is_focused(window);
        let line = |text: &'static str| {
            div()
                .px(tokens::SPACE_16)
                .py(tokens::SPACE_8)
                .text_color(c.fg_muted)
                .child(text)
        };
        let nothing = if self.found.as_ref().is_some_and(Vec::is_empty) {
            Some(line("No files match"))
        } else if self.found.is_none()
            && self.showing() == FilesShown::Changed
            && self.rows.is_empty()
            && !(self.lists_past() && self.past_count() > 0)
        {
            let hides = self.lists_past() && !self.reviewed.is_empty();
            Some(line(if hides {
                "No files to show"
            } else {
                "Nothing has changed"
            }))
        } else {
            None
        };
        let naming = matches!(self.edit, Some(Edit::Rename { .. }));
        let error = self.error.clone().filter(|_| !naming);
        div()
            .key_context(TREE)
            .flex()
            .flex_col()
            .size_full()
            .text_size(tokens::TEXT_SMALL)
            .child(self.bar(cx))
            .child(
                div()
                    .flex_none()
                    .px(tokens::SPACE_8)
                    .pb(tokens::SPACE_8)
                    .child(kit::search_small(&self.find, &c)),
            )
            .children(self.sift_line(&c, cx))
            .children(error.map(|e| {
                div()
                    .px(tokens::SPACE_16)
                    .pb(tokens::SPACE_8)
                    .child(kit::error_line(e, &c))
            }))
            .children(self.unread.clone().map(|e| {
                let retry = kit::button("ex-retry", "Retry", &c).on_click(cx.listener(|e, _, _, cx| e.refresh(cx)));
                crate::theme::failed(cx, format!("Could not list the files: {e}"), Some(retry), &c)
                    .flex_none()
                    .mx(tokens::SPACE_8)
            }))
            .children(nothing)
            .child(
                div()
                    .track_focus(&self.focus)
                    .on_key_down(cx.listener(Self::key))
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .child(self.tree(keys, cx)),
            )
            .children(self.question(cx))
    }
}
