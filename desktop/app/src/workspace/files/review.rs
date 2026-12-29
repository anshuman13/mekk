// The review of a session: its files at the left and the open one beside them, as what changed or as the whole file. The
// shell puts the session at the right.
use gpui_kit::prelude::*;
use gpui_kit::*;
use tilework_gpui::{Choices, IconButton, split};

use super::explorer::Reviewed;
use super::parent_of;
use crate::diff::counts;
use crate::hub::board::bar::bar_row;
use crate::settings::prefs::Prefs;
use crate::theme::{Theme, kit, menu, nothing, tokens};
use crate::workspace::changes::Leads;
use crate::workspace::{Main, Workspace};

const LIST_LEAST: Pixels = px(180.);
const LIST_MOST: Pixels = px(480.);
// The file keeps at least this much, else the list is away.
const FILE_LEAST: Pixels = px(360.);
const NARROW: Pixels = px(420.);

impl Workspace {
    // Shows a file in the review, at a line when one is given. Without a file it goes on with the one that shows, or
    // begins with the first that changed.
    pub fn review(&mut self, path: Option<&str>, line: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        self.follow_chat(cx);
        self.show_pane(crate::workspace::Pane::Review, cx);
        self.main = Main::Editor;
        let root = format!("{}/", self.dir.trim_end_matches('/'));
        let path = path.map(|p| p.strip_prefix(&root).unwrap_or(p).to_owned());
        let shown = self.editor.read(cx).shown().map(str::to_owned);
        let first = || self.changed_files(cx).into_iter().next().map(|f| f.path);
        let kept = shown.filter(|p| self.has_changed(p, cx));
        let Some(path) = path.or(kept).or_else(first) else {
            let read = self.changes.read(cx).status.is_some();
            self.begins = !read;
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

    fn has_changed(&self, path: &str, cx: &App) -> bool {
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
        let c = Theme::of(cx).c;
        let (add, del) = self.changes.read(cx).lines_of(path);
        let editor = self.editor.read(cx);
        let (changed, unsaved) = (
            self.has_changed(path, cx) && editor.can_compare(path),
            editor.is_unsaved(path),
        );
        let folder = parent_of(path);
        let name = path.rsplit('/').next().unwrap_or(path).to_owned();
        let at = usize::from(!editor.compares());
        let me = cx.weak_entity();
        let ways = changed.then(|| {
            Choices::pills("review-ways", "What shows of the file", ["Changes", "File"], at).on_pick(
                move |i, window, cx| {
                    let whole = *i == 1;
                    let _ = me.update(cx, |w, cx| {
                        w.whole = whole;
                        w.show_way(window, cx);
                        cx.notify();
                    });
                },
            )
        });
        let tools = self.editor.update(cx, |e, cx| e.tools(true, cx));
        let mut entries = self.editor.update(cx, |e, cx| e.change_entries(cx));
        entries.extend(self.file_menu(path, cx));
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
            .children(ways.map(|w| div().flex_none().child(w)))
            .children(tools)
            .child(menu::more("file-more", entries))
            .child(self.review_close(cx))
    }

    fn review_close(&self, cx: &mut Context<Self>) -> IconButton {
        IconButton::new("review-close", "Back to the session", "close")
            .on_click(cx.listener(|w, _, _, cx| w.lead(Leads::Chat, cx)))
    }

    pub(in crate::workspace) fn review_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        let shown = self.editor.read(cx).shown().map(str::to_owned);
        let main = div().flex().flex_col().size_full();
        let main = match &shown {
            Some(path) => main
                .child(self.review_head(path, cx))
                .child(div().flex_1().min_h_0().child(self.editor.clone())),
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
