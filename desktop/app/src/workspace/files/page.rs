// The page Files: its head, the list at the left with Files and Search, whose edge can be dragged, and the open file with
// the Outline and its commits at the right.
use gpui_kit::prelude::*;
use gpui_kit::*;
use tilework_gpui::{Breadcrumbs, Choices, IconButton, split};

use super::{Act, parent_of};
use crate::format::grouped;
use crate::hub::board::bar::{bar_row, page as whole, page_head};
use crate::settings::prefs::{self, Prefs};
use crate::shell::{FindInFiles, ShowExplorer};
use crate::theme::menu::{self, Entry};
use crate::theme::press::on;
use crate::theme::{Theme, kit, nothing, tokens};
use crate::workspace::changes::Leads;
use crate::workspace::{Pane, Workspace};

const LEAST: Pixels = px(200.);
const MOST: Pixels = px(640.);

// Files or Search over the list, with room at the end for what the shown one has.
pub(super) fn pane_bar(at: usize) -> Div {
    let tabs = Choices::pills("files-panes", "Parts", ["Files", "Search"], at).on_pick(move |i, window, cx| {
        let to: Box<dyn Action> = if *i == 0 {
            Box::new(ShowExplorer)
        } else {
            Box::new(FindInFiles)
        };
        if *i != at {
            window.dispatch_action(to, cx);
        }
    });
    bar_row().child(tabs).child(div().flex_1())
}

impl Workspace {
    pub(super) fn keep(&self, change: impl FnOnce(&mut Prefs), cx: &mut Context<Self>) {
        let mut prefs = Prefs::of(cx).clone();
        change(&mut prefs);
        prefs.save(&self.data);
        prefs::apply(prefs, cx);
        cx.notify();
    }

    pub fn show_list(&mut self, cx: &mut Context<Self>) {
        if Prefs::of(cx).files_hidden {
            self.keep(|p| p.files_hidden = false, cx);
        }
    }

    // Everything that can be done with the open file, and in the list with the same words.
    pub(super) fn file_menu(&self, path: &str, cx: &mut Context<Self>) -> Vec<Entry> {
        let me = cx.entity();
        let ask = path.to_owned();
        let mut out = vec![Entry::new("Ask the session about this", "comment", move |_, cx| {
            let lead = Leads::Ask(ask.clone());
            me.update(cx, |w, cx| w.lead(lead, cx));
        })];
        let explorer = self.explorer.clone();
        let entry = |label: &'static str, icon: &'static str, act: Act| {
            let (explorer, path) = (explorer.clone(), path.to_owned());
            Entry::new(label, icon, move |window, cx| {
                explorer.update(cx, |e, cx| e.act_on(&path, act, window, cx));
            })
        };
        out.push(entry("Copy path", "copy", |e, _, cx| {
            e.copy_path(&e.selected.clone().unwrap_or_default(), true, cx);
        }));
        out.extend(self.editor.update(cx, |e, cx| e.entries(cx)));
        out.push(
            entry("Rename or move", "edit", |e, w, cx| e.rename(w, cx))
                .keys("f2")
                .apart(),
        );
        out.push(
            entry("Delete", "trash", |e, _, cx| e.delete(cx))
                .keys("secondary-backspace")
                .danger(),
        );
        out
    }

    pub(super) fn list_toggle(&self, cx: &mut Context<Self>) -> IconButton {
        let tip = if Prefs::of(cx).files_hidden {
            "Show the file list"
        } else {
            "Hide the file list"
        };
        IconButton::new("files-list", tip, "list-tree")
            .on_click(cx.listener(|w, _, _, cx| w.keep(|p| p.files_hidden = !p.files_hidden, cx)))
    }

    fn files_head(&self, shown: Option<&str>, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let toggle = self.list_toggle(cx);
        let list = || {
            on(cx, |w: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                w.show_list(cx);
                window.dispatch_action(Box::new(ShowExplorer), cx);
            })
        };
        let project = if self.project.is_empty() {
            "Files".to_owned()
        } else {
            self.project.clone()
        };
        let path = Breadcrumbs::new("files-path");
        let path = match shown {
            None if self.project.is_empty() => path.here("Files"),
            None => path.step(project, list()).here("Files"),
            Some(file) => {
                let folder = parent_of(file);
                let path = path.step(project, list());
                let path = if folder.is_empty() {
                    path
                } else {
                    path.step(folder.to_owned(), list())
                };
                path.here(file.rsplit('/').next().unwrap_or(file).to_owned())
            }
        };
        let unsaved = shown.is_some_and(|f| self.editor.read(cx).is_unsaved(f));
        let dot = unsaved.then(|| {
            div()
                .id("file-unsaved")
                .flex_none()
                .aria_label("Not saved")
                .child(kit::icon("circle-filled", tokens::ICON_SMALL, c.fg_muted))
        });
        let menu = shown.map(|f| menu::more("file-more", self.file_menu(f, cx)));
        let tools = self.editor.update(cx, |e, cx| e.tools(false, cx));
        let side = shown.map(|_| {
            let open = self.side.read(cx).open;
            let tip = if open {
                "Hide the side panel"
            } else {
                "Outline and commits"
            };
            IconButton::new("files-side", tip, "layout-sidebar-right")
                .round()
                .on(open)
                .on_click(cx.listener(|w, _, _, cx| {
                    let open = w.side.update(cx, |s, cx| {
                        s.toggle(cx);
                        s.open
                    });
                    w.keep(|p| p.files_side = open, cx);
                }))
        });
        page_head(&c)
            .child(toggle)
            .child(kit::icon("folder", tokens::ICON, c.fg_muted).flex_none())
            .child(div().min_w_0().child(path))
            .children(dot)
            .children(menu)
            .child(div().flex_1())
            .children(tools)
            .children(side)
    }

    pub(in crate::workspace) fn files_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let c = Theme::of(cx).c;
        let shown = self.editor.read(cx).shown().map(str::to_owned);
        let head = self.files_head(shown.as_deref(), cx);
        let main = match shown.is_some() || self.editor.read(cx).just_closed() {
            true => div()
                .flex()
                .size_full()
                .child(div().flex_1().min_w_0().h_full().child(self.editor.clone()))
                .when(shown.is_some() && self.side.read(cx).open, |d| {
                    d.child(self.side.clone())
                })
                .into_any_element(),
            false => {
                let count = self.explorer.read(cx).count();
                let count = count.map(|n| {
                    if n == 1 {
                        "1 file".to_owned()
                    } else {
                        format!("{} files", grouped(n))
                    }
                });
                nothing(count.unwrap_or_default(), "", None, &c).into_any_element()
            }
        };
        let prefs = Prefs::of(cx);
        let body = if prefs.files_hidden {
            main
        } else {
            let list: AnyView = match self.pane {
                Pane::Search => self.search.clone().into(),
                _ => self.explorer.clone().into(),
            };
            let me = cx.weak_entity();
            split("files-split", list, main)
                .size(px(prefs.files_width))
                .within(LEAST, MOST)
                .on_resize(move |w, _, cx| {
                    let width = f32::from(*w);
                    let _ = me.update(cx, |ws, cx| ws.keep(|p| p.files_width = width, cx));
                })
                .into_any_element()
        };
        whole()
            .child(head)
            .child(div().flex_1().min_h_0().child(body))
            .into_any_element()
    }
}
