// What stands in the head of the page for the open file: its views, the lines it changed, Save, and the entries of its menu.
// Beside a second group each file has a bar of its own.
use gpui_kit::component::input::Search;
use gpui_kit::prelude::*;
use gpui_kit::*;
use tilework_gpui::{Button, IconButton};

use super::blocks::BlockAction;
use super::{Doc, Editor, FormatDocument, GoToLine, Save, SplitEditor, csv, is_doc};
use crate::diff::{DiffMode, counts};
use crate::theme::menu::{self, Entry};
use crate::theme::{Theme, file_icon, kit, tokens};

type Run = fn(&mut Editor, &mut Window, &mut Context<Editor>);

impl Editor {
    pub fn is_unsaved(&self, path: &str) -> bool {
        self.docs.get(path).is_some_and(Doc::unsaved)
    }

    fn entry(&self, label: &'static str, icon: &'static str, run: Run, cx: &Context<Self>) -> Entry {
        let me = cx.entity();
        Entry::new(label, icon, move |window, cx| me.update(cx, |e, cx| run(e, window, cx)))
    }

    // What the menu of the page has for the open file.
    pub fn entries(&self, cx: &Context<Self>) -> Vec<Entry> {
        let typed = self.focused_view().is_some();
        let mut out = vec![
            self.entry("Find in this file", "search", Self::find, cx)
                .keys("secondary-f")
                .disabled(!typed)
                .apart(),
            self.entry(
                "Go to a line",
                "go-to-file",
                |e, w, cx| e.on_go_to(&GoToLine, w, cx),
                cx,
            )
            .keys("ctrl-g")
            .disabled(!typed),
            self.entry(
                "Split",
                "split-horizontal",
                |e, w, cx| e.on_split(&SplitEditor, w, cx),
                cx,
            )
            .keys("secondary-\\"),
            self.entry(
                "Tidy the text",
                "whole-word",
                |e, w, cx| e.on_format(&FormatDocument, w, cx),
                cx,
            )
            .keys("shift-alt-f")
            .disabled(!typed),
        ];
        if self.open_files().len() > 1 {
            out.push(self.entry("Open files", "files", |e, _, cx| e.list_files(e.focused, cx), cx));
        }
        out
    }

    // The find of the code view stands over the text, so that shows first.
    fn find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let g = self.focused;
        if let Some(path) = self.groups[g].shown().map(str::to_owned) {
            self.groups[g].diff = None;
            self.groups[g].show_source(&path);
        }
        if let Some(view) = self.focused_view() {
            view.update(cx, |s, cx| s.focus(window, cx));
            window.defer(cx, |window, cx| window.dispatch_action(Box::new(Search), cx));
        }
        cx.notify();
    }

    // The change F7 last moved to, and how the change is shown.
    fn change_menu(&self, split: bool, cx: &Context<Self>) -> Vec<Entry> {
        let me = cx.entity();
        let act = |label: &'static str, icon: &'static str, a: BlockAction| {
            let me = me.clone();
            Entry::new(label, icon, move |window, cx| {
                me.update(cx, |e, cx| e.block_action(a, window, cx));
            })
        };
        let (label, icon): (_, _) = if split {
            ("In one column", "diff")
        } else {
            ("Side by side", "split-horizontal")
        };
        let turn: Run = if split {
            |e, w, cx| e.set_diff(Some(DiffMode::Inline), w, cx)
        } else {
            |e, w, cx| e.set_diff(Some(DiffMode::Split), w, cx)
        };
        vec![
            act("Add to the commit", "add", BlockAction::PutIn),
            act("Leave out of the commit", "remove", BlockAction::LeaveOut),
            act("Undo this change", "discard", BlockAction::Revert),
            self.entry("Next change", "arrow-down", |e, _, cx| e.step_change(true, cx), cx)
                .keys("f7")
                .apart(),
            self.entry("Previous change", "arrow-up", |e, _, cx| e.step_change(false, cx), cx)
                .keys("shift-f7"),
            self.entry(label, icon, turn, cx).apart(),
        ]
    }

    // The same for the one menu the review has; none while the file itself shows.
    pub fn change_entries(&self, cx: &Context<Self>) -> Vec<Entry> {
        let mode = self.groups[self.focused].diff;
        mode.map_or_else(Vec::new, |m| self.change_menu(m == DiffMode::Split, cx))
    }

    // At the right of the head, for the file of the group with the keys.
    // The review has its own way between the changes and the file.
    pub fn tools(&self, review: bool, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let c = Theme::of(cx).c;
        let g = self.focused;
        let Some(path) = self.groups[g].shown().map(str::to_owned) else {
            return vec![];
        };
        let Some(doc) = self.docs.get(&path) else { return vec![] };
        let mut out = vec![];
        if let Some(note) = &self.git_note {
            let note = div().min_w_0().truncate().text_color(c.fg_muted).child(note.clone());
            out.push(note.into_any_element());
        }
        let plain = doc.binary || doc.picture || doc.error.is_some();
        let diff = self.groups[g].diff.filter(|_| !plain);
        let table = csv::is_table(&path);
        if (table || is_doc(&path)) && diff.is_none() && !plain {
            let rendered = !self.groups[g].shows_source(&path);
            let (icon, tip) = match (table, rendered) {
                (true, true) => ("code", "Show as text"),
                (true, false) => ("table", "Show as a table"),
                (false, true) => ("edit", "Show the source"),
                (false, false) => ("open-preview", "Show it as a page"),
            };
            let turn = IconButton::new("file-view", tip, icon).on_click(cx.listener(move |e, _, window, cx| {
                e.groups[g].toggle_source(&path);
                e.take_focus = true;
                e.show_views(window, cx);
                cx.notify();
            }));
            out.push(turn.into_any_element());
        }
        if doc.differs() {
            return out;
        }
        let (add, del) = doc.counts;
        if let Some(mode) = diff {
            if !review {
                let entries = self.change_menu(mode == DiffMode::Split, cx);
                out.push(menu::more("change-more", entries).into_any_element());
                let back = Button::new("file-back", "Back to the file").round();
                let back = back.on_click(cx.listener(|e, _, window, cx| e.set_diff(None, window, cx)));
                out.push(back.into_any_element());
            }
        } else if !review && !plain && add + del > 0 {
            let hover = c.list_hover;
            let show = div()
                .id("file-diff")
                .debug_selector(|| "file-diff".into())
                .role(Role::Button)
                .aria_label("Show the difference")
                .flex()
                .flex_none()
                .items_center()
                .gap(tokens::SPACE_6)
                .h(tokens::H_CONTROL)
                .px(tokens::SPACE_8)
                .rounded(tokens::H_CONTROL)
                .cursor_pointer()
                .text_size(tokens::TEXT_META)
                .hover(move |d| d.bg(hover))
                .child(kit::icon("diff", tokens::ICON, c.fg_muted))
                .child(counts(add, del, &c))
                .on_click(cx.listener(|e, _, window, cx| e.set_diff(Some(DiffMode::Inline), window, cx)));
            out.push(show.into_any_element());
        }
        if doc.dirty {
            let save = Button::new("file-save", "Save").primary().round().tip("Save (⌘S)");
            let save = save.on_click(cx.listener(|e, _, window, cx| e.on_save(&Save, window, cx)));
            out.push(save.into_any_element());
        }
        out
    }

    // Over each of two groups: its file, and the way to close it.
    pub(super) fn group_bar(&self, g: usize, cx: &mut Context<Self>) -> Option<Div> {
        let c = Theme::of(cx).c;
        let path = self.groups[g].shown().filter(|_| self.groups.len() > 1)?.to_owned();
        let name = path.rsplit('/').next().unwrap_or(&path).to_owned();
        let color = if g == self.focused { c.fg_strong } else { c.fg_muted };
        let close = IconButton::new(("group-close", g), "Close", "close").on_click(cx.listener(move |e, _, _, cx| {
            e.focused = g;
            e.close(&path, cx);
        }));
        Some(
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(tokens::SPACE_6)
                .h(tokens::H_LIST)
                .pl(tokens::SPACE_16)
                .pr(tokens::SPACE_4)
                .text_size(tokens::TEXT_META)
                .font_weight(FontWeight::MEDIUM)
                .text_color(color)
                .child(file_icon::icon(&name, false, false))
                .child(kit::cut(name).flex_1().min_w_0())
                .child(close),
        )
    }
}
