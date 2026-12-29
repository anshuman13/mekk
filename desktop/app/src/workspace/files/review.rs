// The review of a session: its files and commits at the left and the open file beside them, as what changed or as the whole
// file. The shell puts the session at the right.
use gpui_kit::prelude::*;
use gpui_kit::*;
use tilework_gpui::{Choices, IconButton, split};

use super::explorer::Reviewed;
use super::{fetch, parent_of};
use crate::diff::{DiffMode, DiffPane, counts};
use crate::hub::board::bar::bar_row;
use crate::net::{CommitFile, NetResult};
use crate::page_text::PageText;
use crate::settings::prefs::Prefs;
use crate::theme::menu::Entry;
use crate::theme::{Colors, Theme, kit, menu, nothing, tokens};
use crate::workspace::changes::{Leads, changed};
use crate::workspace::{Main, Workspace};

const LIST_LEAST: Pixels = px(180.);
const LIST_MOST: Pixels = px(480.);
// The file keeps at least this much, else the list is away.
const FILE_LEAST: Pixels = px(360.);
const NARROW: Pixels = px(420.);

// A file as a commit changed it.
pub struct PastFile {
    hash: String,
    file: CommitFile,
    // Its text before and after, once they are read. None when it has no text.
    texts: Option<Result<Option<(String, String)>, String>>,
    // The file as it is now shows in its place.
    whole: bool,
    split: bool,
    pane: DiffPane,
    wide: ScrollHandle,
}

impl PastFile {
    pub(super) fn hash(&self) -> &str {
        &self.hash
    }
}

impl Workspace {
    // Shows a file in the review, at a line when one is given. Without a file it goes on with the one that shows, or
    // begins with the first that changed, else with the newest commit.
    pub fn review(&mut self, path: Option<&str>, line: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        self.follow_chat(cx);
        self.show_pane(crate::workspace::Pane::Review, cx);
        self.main = Main::Editor;
        if path.is_some() {
            self.leave_past(cx);
        } else if self.told.is_some() || self.past.is_some() || self.explorer.read(cx).opens_commit() {
            self.begins = false;
            return cx.notify();
        }
        let root = format!("{}/", self.dir.trim_end_matches('/'));
        let path = path.map(|p| p.strip_prefix(&root).unwrap_or(p).to_owned());
        let shown = self.editor.read(cx).shown().map(str::to_owned);
        let first = || self.changed_files(cx).into_iter().next().map(|f| f.path);
        let kept = shown.filter(|p| self.has_changed(p, cx));
        let Some(path) = path.or(kept).or_else(first) else {
            let read = self.changes.read(cx).status.is_some();
            self.begins = !read;
            let newest = self.changes.read(cx).recent().first().map(|c| c.hash.clone());
            if let Some(hash) = newest {
                return self.review_commit(&hash, cx);
            }
            self.explorer.update(cx, |e, cx| e.review_all(read, cx));
            return;
        };
        self.begins = false;
        let all = !self.has_changed(&path, cx);
        self.explorer.update(cx, |e, cx| e.review_all(all, cx));
        self.editor.update(cx, |e, cx| e.preview(&path, line, window, cx));
        if line.is_none() {
            self.show_way(window, cx);
        }
        cx.notify();
    }

    // Shows a commit unfolded in the list, with its first file open.
    pub fn review_commit(&mut self, hash: &str, cx: &mut Context<Self>) {
        self.follow_chat(cx);
        self.show_pane(crate::workspace::Pane::Review, cx);
        self.main = Main::Editor;
        self.begins = false;
        self.told = None;
        self.explorer.update(cx, |e, cx| {
            e.review_all(false, cx);
            e.open_commit(hash, cx);
        });
        cx.notify();
    }

    pub(in crate::workspace) fn list_review(&self, cx: &mut Context<Self>) {
        let files = self.changed_files(cx);
        let commits = self.changes.read(cx).recent().to_vec();
        self.explorer.update(cx, |e, cx| {
            e.set_reviewed(files, cx);
            e.set_commits(&commits, cx);
        });
    }

    pub(in crate::workspace) fn leave_past(&mut self, cx: &mut Context<Self>) {
        self.past = None;
        self.told = None;
        self.explorer.update(cx, |e, cx| e.leave_commit(cx));
    }

    pub(in crate::workspace) fn show_past(&mut self, hash: &str, file: &CommitFile, cx: &mut Context<Self>) {
        self.told = None;
        self.past = Some(PastFile {
            hash: hash.to_owned(),
            file: file.clone(),
            texts: None,
            whole: false,
            split: self.past.as_ref().is_some_and(|p| p.split),
            pane: DiffPane::default(),
            wide: ScrollHandle::new(),
        });
        self.read_past(cx);
    }

    fn read_past(&mut self, cx: &mut Context<Self>) {
        let Some(past) = &mut self.past else { return };
        past.texts = None;
        let (api, chat) = (self.store.read(cx).api(), self.chat.clone());
        let (hash, file) = (past.hash.clone(), past.file.clone());
        let of = (chat.clone(), hash.clone(), file.path.clone());
        fetch(
            cx,
            move || {
                let from = file.from.as_ref().unwrap_or(&file.path);
                let old = api.rev_file(&chat, &format!("{hash}^"), from)?;
                let new = api.rev_file(&chat, &hash, &file.path)?;
                Ok((!old.binary && !new.binary).then_some((old.content, new.content)))
            },
            move |w, r: NetResult<_>, cx| {
                let chat = w.chat.clone();
                let past = w.past.as_mut();
                if let Some(p) = past.filter(|p| (chat, p.hash.clone(), p.file.path.clone()) == of) {
                    p.texts = Some(r.map_err(|e| e.to_string()));
                    cx.notify();
                }
            },
        );
        cx.notify();
    }

    pub(in crate::workspace) fn past_text(&self) -> PageText {
        let page = PageText::new("Review");
        match &self.past {
            Some(p) => page
                .on(&p.file.path)
                .fact("Shows what this commit changed in the file", &p.hash),
            None => page,
        }
    }

    // Between what the commit changed and the file as it is now.
    fn turn_past(&mut self, whole: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(past) = &mut self.past else { return };
        past.whole = whole;
        let path = past.file.path.clone();
        if whole {
            self.editor.update(cx, |e, cx| {
                e.preview(&path, None, window, cx);
                e.show_changes(false, window, cx);
            });
        }
        cx.notify();
    }

    fn past_menu(&self, past: &PastFile, cx: &mut Context<Self>) -> Vec<Entry> {
        let turned = cx.weak_entity();
        let (label, icon) = match past.split {
            true => ("In one column", "diff"),
            false => ("Side by side", "split-horizontal"),
        };
        let mut entries = vec![Entry::new(label, icon, move |_, cx| {
            let _ = turned.update(cx, |w, cx| {
                if let Some(p) = &mut w.past {
                    p.split = !p.split;
                }
                cx.notify();
            });
        })];
        entries.extend(self.path_entries(&past.file.path, cx));
        entries
    }

    pub(super) fn path_entries(&self, path: &str, cx: &mut Context<Self>) -> Vec<Entry> {
        let asks = cx.weak_entity();
        let (path, explorer) = (path.to_owned(), self.explorer.clone());
        let ask = path.clone();
        vec![
            Entry::new("Ask the session about this", "comment", move |_, cx| {
                let _ = asks.update(cx, |w, cx| w.lead(Leads::Ask(ask.clone()), cx));
            })
            .apart(),
            Entry::new("Copy path", "copy", move |_, cx| {
                explorer.update(cx, |e, cx| e.copy_path(&path, true, cx));
            }),
        ]
    }

    fn past_el(&self, past: &PastFile, c: &Colors, cx: &Context<Self>) -> AnyElement {
        let path = &past.file.path;
        match &past.texts {
            None => changed::loading(0),
            Some(Err(why)) => changed::no_diff(path, why, cx.listener(|w, _, _, cx| w.read_past(cx)), c, cx),
            Some(Ok(None)) => changed::says("This file has no text to show", c),
            Some(Ok(Some((old, new)))) => changed::Texts {
                id: "past-diff",
                path,
                old,
                new,
                mode: if past.split { DiffMode::Split } else { DiffMode::Inline },
            }
            .diff(&past.pane, &past.wide, c, cx),
        }
    }

    pub(super) fn has_changed(&self, path: &str, cx: &App) -> bool {
        let changes = self.changes.read(cx);
        changes
            .status
            .as_ref()
            .is_some_and(|s| s.files.iter().any(|f| f.path == path))
    }

    pub(in crate::workspace) fn changed_files(&self, cx: &App) -> Vec<Reviewed> {
        let changes = self.changes.read(cx);
        let files = changes.status.iter().flat_map(|s| &s.files);
        files
            .map(|f| Reviewed {
                path: f.path.clone(),
                lines: changes.lines_of(&f.path),
            })
            .collect()
    }

    // A changed file shows what changed, unless you asked for whole files.
    pub(in crate::workspace) fn show_way(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let shown = self.editor.read(cx).shown().map(str::to_owned);
        let changes = !self.whole && shown.is_some_and(|p| self.has_changed(&p, cx));
        self.editor.update(cx, |e, cx| e.show_changes(changes, window, cx));
    }

    // What hears the keys when the review opens.
    pub fn review_focus(&self, cx: &App) -> FocusHandle {
        if self.lists(cx) {
            self.explorer.read(cx).focus.clone()
        } else {
            self.focus.clone()
        }
    }

    fn lists(&self, cx: &App) -> bool {
        let prefs = Prefs::of(cx);
        // Before the first frame it has no room yet.
        !prefs.files_hidden && (self.room == px(0.) || self.room - px(prefs.review_list) >= FILE_LEAST)
    }

    fn review_head(&self, path: &str, cx: &mut Context<Self>) -> Div {
        let past = self.past.as_ref();
        let (add, del) = past.map_or_else(|| self.changes.read(cx).lines_of(path), |p| (p.file.add, p.file.del));
        // What a commit changed shows, and none of the editor.
        let then = past.filter(|p| !p.whole);
        let editor = self.editor.read(cx);
        let (changed, unsaved) = (
            match past {
                Some(p) => p.file.status != "D",
                None => self.has_changed(path, cx) && editor.can_compare(path),
            },
            then.is_none() && editor.is_unsaved(path),
        );
        let at = usize::from(past.map_or_else(|| !editor.compares(), |p| p.whole));
        let me = cx.weak_entity();
        let ways = changed.then(|| {
            Choices::pills("review-ways", "What shows of the file", ["Changes", "File"], at).on_pick(
                move |i, window, cx| {
                    let whole = *i == 1;
                    let _ = me.update(cx, |w, cx| {
                        if w.past.is_some() {
                            return w.turn_past(whole, window, cx);
                        }
                        w.whole = whole;
                        w.show_way(window, cx);
                        cx.notify();
                    });
                },
            )
        });
        let (tools, entries) = match then {
            Some(p) => (vec![], self.past_menu(p, cx)),
            None => {
                let tools = self.editor.update(cx, |e, cx| e.tools(true, cx));
                let mut entries = self.editor.update(cx, |e, cx| e.change_entries(cx));
                entries.extend(self.file_menu(path, cx));
                (tools, entries)
            }
        };
        self.file_bar(path, (add, del), unsaved, cx)
            .children(ways.map(|w| div().flex_none().child(w)))
            .children(tools)
            .child(menu::more("file-more", entries))
            .child(self.review_close(cx))
    }

    // The left of the head: the file's name and its changed lines.
    pub(super) fn file_bar(
        &self,
        path: &str,
        (add, del): (usize, usize),
        unsaved: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let c = Theme::of(cx).c;
        let folder = parent_of(path);
        let name = path.rsplit('/').next().unwrap_or(path).to_owned();
        bar_row()
            .child(self.list_toggle(cx))
            .child(
                div()
                    .id("review-path")
                    .flex()
                    .min_w_0()
                    .overflow_hidden()
                    .font_weight(FontWeight::MEDIUM)
                    .when(!folder.is_empty(), |d| {
                        d.child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_color(c.fg_muted)
                                .child(format!("{folder}/")),
                        )
                    })
                    .child(div().flex_none().text_color(c.fg_strong).child(name)),
            )
            .children(unsaved.then(|| kit::icon("circle-filled", tokens::ICON_SMALL, c.fg_muted).flex_none()))
            // In a narrow window the name needs the room.
            .children((self.room >= NARROW).then(|| counts(add, del, &c)))
            .child(div().flex_1())
    }

    pub(super) fn review_close(&self, cx: &mut Context<Self>) -> IconButton {
        IconButton::new("review-close", "Back to the session", "close")
            .on_click(cx.listener(|w, _, _, cx| w.lead(Leads::Chat, cx)))
    }

    pub(in crate::workspace) fn review_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        let past = self.past.as_ref();
        let shown = match past {
            Some(p) => Some(p.file.path.clone()),
            None => self.editor.read(cx).shown().map(str::to_owned),
        };
        let then = past.filter(|p| !p.whole).map(|p| self.past_el(p, &c, cx));
        let main = div().flex().flex_col().size_full();
        let told = self
            .told
            .as_ref()
            .map(|t| (self.told_head(t, cx), self.told_el(t, &c, cx)));
        let main = match &shown {
            _ if let Some((head, told)) = told => main.child(head).child(div().flex_1().min_h_0().child(told)),
            Some(path) => main
                .child(self.review_head(path, cx))
                .child(div().flex_1().min_h_0().map(|d| match then {
                    Some(then) => d.child(then),
                    None => d.child(self.editor.clone()),
                })),
            None => main
                .child(
                    bar_row()
                        .child(self.list_toggle(cx))
                        .child(div().flex_1())
                        .child(self.review_close(cx)),
                )
                .child(div().flex_1().min_h_0().child(nothing("No file is open", "", None, &c))),
        };
        let body = if self.lists(cx) {
            let me = cx.weak_entity();
            split("review-split", self.explorer.clone(), main)
                .size(px(Prefs::of(cx).review_list))
                .within(LIST_LEAST, LIST_MOST)
                .on_resize(move |w, _, cx| {
                    let width = f32::from(*w);
                    let _ = me.update(cx, |ws, cx| ws.keep(|p| p.review_list = width, cx));
                })
                .into_any_element()
        } else {
            main.into_any_element()
        };
        div()
            .size_full()
            .text_size(tokens::TEXT_SMALL)
            .child(body)
            .into_any_element()
    }
}
