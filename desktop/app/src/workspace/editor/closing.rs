// The list of the open files, from the menu of the page, and Close all that are saved with its Undo.
use gpui_kit::*;
use tilework_gpui::{Command, CommandPalette};

use super::{Doc, Editor, Tabs, tab_folders};
use crate::format::plural;
use crate::theme::Colors;
use crate::theme::kit;

// The tabs of a group before its saved files were closed.
pub struct Closed {
    group: usize,
    before: Tabs,
    count: usize,
}

// The files that are back, in their old order, with those opened since after them.
fn back(before: &Tabs, now: &Tabs) -> Tabs {
    let mut tabs = before.clone();
    let new = now.files.iter().filter(|f| !before.files.contains(f));
    tabs.files.extend(new.cloned());
    tabs
}

impl Editor {
    pub(super) fn list_files(&mut self, g: usize, cx: &mut Context<Self>) {
        self.focused = g;
        self.listing = Some(g);
        cx.notify();
    }

    // The line with Undo shows, also when no file is left.
    pub fn just_closed(&self) -> bool {
        self.closed.is_some()
    }

    fn unsaved_in(&self, path: &str) -> bool {
        self.docs.get(path).is_some_and(Doc::unsaved)
    }

    // The open files of a group to search in, those that are not saved first.
    pub(super) fn listing_el(&self, cx: &mut Context<Self>) -> Option<CommandPalette> {
        let g = self.listing?;
        let tabs = self.groups.get(g)?;
        let folders = tab_folders(&tabs.files);
        let me = cx.entity().downgrade();
        let row = |(path, folder): (&String, &String)| {
            let name = path.rsplit('/').next().unwrap_or(path);
            let label = if folder.is_empty() {
                name.to_owned()
            } else {
                format!("{name}  {folder}")
            };
            let (me, to) = (me.clone(), path.clone());
            let group = if self.unsaved_in(path) {
                "Not saved"
            } else {
                "Open files"
            };
            Command::new(label, "file", move |_, cx| {
                let _ = me.update(cx, |e, cx| {
                    e.focused = g;
                    e.groups[g].open(&to);
                    e.take_focus = true;
                    e.schedule_keep(cx);
                    cx.notify();
                });
            })
            .group(group)
            .words([path.clone()])
        };
        let (unsaved, saved): (Vec<_>, Vec<_>) = tabs.files.iter().zip(&folders).partition(|(p, _)| self.unsaved_in(p));
        let close_all = (!saved.is_empty()).then(|| {
            let me = me.clone();
            Command::new("Close all that are saved", "close-all", move |_, cx| {
                let _ = me.update(cx, |e, cx| e.close_saved(g, cx));
            })
            .group("All")
        });
        let done = me.clone();
        let list = CommandPalette::new("open-files", move |_, cx| {
            let _ = done.update(cx, |e, cx| {
                e.listing = None;
                cx.notify();
            });
        });
        let rows: Vec<_> = unsaved.into_iter().chain(saved).map(row).collect();
        Some(list.placeholder("Find an open file").commands(rows).commands(close_all))
    }

    pub(super) fn close_saved(&mut self, g: usize, cx: &mut Context<Self>) {
        let before = self.groups[g].clone();
        let saved: Vec<String> = before.files.iter().filter(|p| !self.unsaved_in(p)).cloned().collect();
        self.focused = g;
        for path in &saved {
            // The group goes with its last file.
            self.focused = g.min(self.groups.len() - 1);
            self.drop_tab(path, cx);
        }
        self.closed = Some(Closed {
            group: g,
            before,
            count: saved.len(),
        });
        cx.notify();
    }

    fn undo_close(&mut self, cx: &mut Context<Self>) {
        let Some(Closed { group, before, .. }) = self.closed.take() else {
            return;
        };
        match self.groups.get(group) {
            Some(now) => self.groups[group] = back(&before, now),
            None => self.groups.push(before),
        }
        self.focused = group.min(self.groups.len() - 1);
        self.take_focus = true;
        self.schedule_keep(cx);
        cx.notify();
    }

    pub(super) fn closed_line(&self, c: &Colors, cx: &mut Context<Self>) -> Option<Div> {
        let closed = self.closed.as_ref()?;
        let undo = kit::button("closed-undo", "Undo", c).on_click(cx.listener(|e, _, _, cx| e.undo_close(cx)));
        let gone = kit::icon_button("closed-ok", "Close", "close", c).on_click(cx.listener(|e, _, _, cx| {
            e.closed = None;
            cx.notify();
        }));
        let text = format!("Closed {}", plural(closed.count, "file"));
        Some(
            super::meanwhile::row(c)
                .child(div().flex_1().child(text))
                .child(undo)
                .child(gone),
        )
    }
}

#[cfg(test)]
mod tests {
    // Over the test macro that gpui_kit exports.
    use core::prelude::v1::test;

    use super::*;

    #[test]
    fn the_closed_files_come_back_in_their_order() {
        let tabs = |files: &[&str]| Tabs {
            files: files.iter().map(ToString::to_string).collect(),
            ..Default::default()
        };
        let now = tabs(&["b", "new"]);
        assert_eq!(back(&tabs(&["a", "b", "c"]), &now).files, ["a", "b", "c", "new"]);
    }
}
