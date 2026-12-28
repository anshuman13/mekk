// The page Sketches as it is drawn: the list by day, or the open sketch under its states, and what is asked over them.
use std::rc::Rc;

use gpui_kit::component::input::{Escape, Input};
use gpui_kit::prelude::*;
use gpui_kit::*;
use tilework_gpui::{Breadcrumbs, Button, Choice, Choices, IconButton, Modal, popover};

use super::rules::{LIVE, by_age, sketch_matches, sketch_title};
use super::{CONTEXT, Lead, NewSketch, Sketches};
use crate::hub::board::bar::{bar_row, page, page_head};
use crate::hub::wiki::index::ago;
use crate::net::SketchFile;
use crate::pane;
use crate::theme::menu::{self, Entry};
use crate::theme::press::on;
use crate::theme::{Colors, Theme, dialog, keys, kit, nothing, tokens};
use crate::time::now_ms;

type Act = fn(&mut Sketches, &SketchFile, &mut Window, &mut Context<Sketches>);

// What can be done with a sketch, and which of it an open one has only.
const ACTS: [(&str, &str, bool, Act); 4] = [
    ("Ask for a change", "comment", true, |_, f, _, cx| {
        cx.emit(Lead::Ask(f.path.clone()))
    }),
    ("Show the file", "file", true, |_, f, _, cx| {
        cx.emit(Lead::File(f.path.clone()))
    }),
    ("Rename", "edit", false, |s, f, window, cx| {
        s.start_rename(f.name.clone(), window, cx)
    }),
    ("Delete", "trash", false, |s, f, window, cx| {
        (s.note, s.deleting) = (None, Some(f.name.clone()));
        s.sync_preview(window, cx);
    }),
];

impl Sketches {
    // The project's name, which leads to its files.
    fn path(&self, cx: &Context<Self>) -> Breadcrumbs {
        let cwd = self
            .store
            .read(cx)
            .chats
            .rows()
            .find(|c| c.id == self.chat)
            .map(|c| c.cwd.clone())
            .unwrap_or_default();
        let project = cwd.trim_end_matches('/').rsplit('/').next().unwrap_or_default();
        let path = Breadcrumbs::new("sk-path");
        if project.is_empty() {
            return path;
        }
        path.step(project.to_owned(), on(cx, |_, _, cx| cx.emit(Lead::Files)))
    }

    fn start_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.searching = true;
        self.query.update(cx, |i, cx| i.focus(window, cx));
        cx.notify();
    }

    pub(super) fn end_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.searching = false;
        self.query.update(cx, |i, cx| i.set_value("", window, cx));
        self.focus.focus(window, cx);
        cx.notify();
    }

    fn list_head(&self, c: &Colors, cx: &Context<Self>) -> Div {
        let folder = kit::icon("folder", tokens::ICON, c.fg_muted).flex_none();
        if self.searching || !self.query.read(cx).value().is_empty() {
            let end = IconButton::new("sk-search-end", "Close search", "close");
            return page_head(c)
                .on_action(cx.listener(|s, _: &Escape, window, cx| s.end_search(window, cx)))
                .child(kit::icon("search", tokens::ICON, c.fg_muted).flex_none())
                .child(div().flex_1().child(Input::new(&self.query).appearance(false)))
                .child(end.on_click(cx.listener(|s, _, window, cx| s.end_search(window, cx))));
        }
        let new = Entry::new("New sketch", "add", |window, cx| {
            window.dispatch_action(Box::new(NewSketch), cx);
        });
        let refresh = {
            let me = cx.entity();
            Entry::new("Refresh", "refresh", move |_, cx| me.update(cx, |s, cx| s.load(cx)))
        };
        let search = IconButton::new("sk-search", "Search", "search").round();
        page_head(c)
            .child(folder)
            .child(div().min_w_0().child(self.path(cx).here("Sketches")))
            .child(menu::more("sk-list-more", vec![new, refresh]))
            .child(div().flex_1())
            .child(search.on_click(cx.listener(|s, _, window, cx| s.start_search(window, cx))))
    }

    fn row_el(&self, f: &SketchFile, c: &Colors, cx: &Context<Self>) -> AnyElement {
        let entries = ACTS.iter().filter(|a| !a.2).map(|(label, icon, _, act)| {
            let (me, file, act) = (cx.entity(), f.clone(), *act);
            Entry::new(*label, icon, move |window, cx| {
                me.update(cx, |s, cx| act(s, &file, window, cx))
            })
        });
        let entries: Vec<Entry> = entries.collect();
        let file = f.clone();
        let row = pane::row(SharedString::from(format!("sk-{}", f.name)), c)
            .child(kit::icon("paintcan", tokens::ICON, c.fg_muted).flex_none())
            .child(pane::name(sketch_title(&f.name).to_owned(), c).flex_1())
            .children((f.mtime > 0.).then(|| pane::meta(ago(f.mtime as i64), c.fg_muted)))
            .child(menu::more_small(
                SharedString::from(format!("sk-more-{}", f.name)),
                entries.clone(),
            ))
            .on_click(cx.listener(move |s, _, window, cx| s.open_sketch(file.clone(), window, cx)));
        menu::on_right_click(&format!("sk-{}", f.name), kit::stop(row, c, cx), Rc::new(entries))
    }

    fn list_el(&self, c: &Colors, cx: &mut Context<Self>) -> AnyElement {
        if let Some(e) = &self.error {
            let retry = pane::button("sk-load", "Retry", cx, |s: &mut Self, _, cx| s.load(cx));
            let why = crate::theme::reason(cx, format!("Could not load sketches: {e}"));
            return pane::failed(why, [retry], c).into_any_element();
        }
        let Some(list) = &self.list else {
            let lines = kit::loading("sk-loading", 6);
            return div().p(tokens::SPACE_16).child(lines).into_any_element();
        };
        if list.is_empty() {
            let new = pane::button("sk-new", "New session", cx, |_: &mut Self, window, cx| {
                window.dispatch_action(Box::new(NewSketch), cx);
            });
            let text = "Ask a session to draw a screen with /sketch. It shows here.";
            let new = new.primary().into_any_element();
            return nothing("No sketches yet", text, Some(new), c).into_any_element();
        }
        let query = self.query.read(cx).value();
        let shown: Vec<SketchFile> = list
            .iter()
            .filter(|s| sketch_matches(&s.name, &query))
            .cloned()
            .collect();
        if shown.is_empty() {
            return pane::foot("No sketches match", c).into_any_element();
        }
        let found = !query.is_empty();
        let groups = by_age(shown, now_ms()).into_iter().map(|(label, files)| {
            let open = found || !self.folded.contains(&label);
            let rows: Vec<AnyElement> = files.iter().filter(|_| open).map(|f| self.row_el(f, c, cx)).collect();
            pane::group(
                "sk-group",
                label,
                Some(files.len()),
                open,
                rows,
                cx,
                move |s: &mut Self, cx| {
                    if s.folded.contains(&label) {
                        s.folded.retain(|l| *l != label);
                    } else {
                        s.folded.push(label);
                    }
                    cx.notify();
                },
            )
        });
        let groups: Vec<Div> = groups.collect();
        div()
            .id("sketches-body")
            .size_full()
            .pt(tokens::SPACE_6)
            .overflow_y_scroll()
            .restrict_scroll_to_axis()
            .track_scroll(&self.scroll)
            .children(groups)
            .into_any_element()
    }

    // The menu of the open one. Its page is hidden meanwhile, or it would cover the menu.
    fn open_menu(&self, file: &SketchFile, cx: &Context<Self>) -> impl IntoElement + use<> {
        let (me, page, file) = (cx.entity(), cx.weak_entity(), file.clone());
        let more = IconButton::new("sk-more-button", "More", "ellipsis");
        popover("sk-more", more, move |_, cx| {
            let c = Theme::of(cx).c;
            let row = |(i, (label, icon, _, act)): (usize, &(&'static str, &'static str, bool, Act))| {
                let (me, file, act) = (me.clone(), file.clone(), *act);
                let color = if *label == "Delete" { c.err } else { c.fg };
                let hover = c.list_hover;
                div()
                    .id(("sk-act", i))
                    .role(Role::MenuItem)
                    .flex()
                    .items_center()
                    .gap(tokens::SPACE_8)
                    .h(tokens::H_CONTROL)
                    .px(tokens::SPACE_8)
                    .rounded(tokens::SPACE_6)
                    .text_size(tokens::TEXT_SMALL)
                    .text_color(color)
                    .cursor_pointer()
                    .hover(move |d| d.bg(hover))
                    .child(kit::icon(icon, tokens::ICON, color))
                    .child(*label)
                    .on_click(move |_, window, cx| {
                        me.update(cx, |s, cx| {
                            s.menu = false;
                            act(s, &file, window, cx);
                        });
                    })
            };
            div().flex().flex_col().children(ACTS.iter().enumerate().map(row))
        })
        .open(self.menu)
        .p(tokens::SPACE_4)
        .w(px(190.))
        .on_open_change(move |open, window, cx| {
            let open = *open;
            let _ = page.update(cx, |s, cx| {
                s.menu = open;
                s.sync_preview(window, cx);
            });
        })
    }

    // The states of the open one, and at the right its width and light or dark.
    fn states_el(&self, file: &SketchFile, cx: &Context<Self>) -> Div {
        let states = self.screen.as_ref().map(sketch::Screen::states).unwrap_or_default();
        let tabs = (states.len() > 1).then(|| {
            let picks = states.into_iter().map(Choice::new);
            Choices::pills("sk-state", "States", picks, self.state).on_pick(cx.listener(|s, at, window, cx| {
                s.state = *at;
                s.sync_preview(window, cx);
            }))
        });
        let wide = (!file.name.ends_with(LIVE)).then(|| {
            let (tip, icon, to) = if self.device == "phone" {
                ("Desktop width", "vm", "desktop")
            } else {
                ("Phone width", "device-mobile", "phone")
            };
            IconButton::new("sk-device", tip, icon)
                .round()
                .on_click(cx.listener(move |s, _, window, cx| {
                    s.device = to;
                    s.sync_preview(window, cx);
                }))
        });
        let (tip, to) = if self.theme == "dark" {
            ("Light", "light")
        } else {
            ("Dark", "dark")
        };
        let theme = IconButton::new("sk-theme", tip, "color-mode")
            .round()
            .on_click(cx.listener(move |s, _, window, cx| {
                s.theme = to;
                s.sync_preview(window, cx);
            }));
        bar_row()
            .child(div().flex_1().min_w_0().children(tabs))
            .children(wide)
            .child(theme)
    }

    fn sketch_el(&self, file: &SketchFile, c: &Colors, cx: &mut Context<Self>) -> Div {
        let path = self
            .path(cx)
            .step("Sketches", on(cx, |s, window, cx| s.close(window, cx)));
        let head = page_head(c)
            .child(kit::icon("folder", tokens::ICON, c.fg_muted).flex_none())
            .child(div().min_w_0().child(path.here(sketch_title(&file.name).to_owned())))
            .child(self.open_menu(file, cx));
        let retry = |cx: &Context<Self>| {
            let file = file.clone();
            pane::button("sk-retry", "Retry", cx, move |s: &mut Self, window, cx| {
                s.open_sketch(file.clone(), window, cx)
            })
        };
        let body = match self.problem {
            Some("failed") => {
                let why = crate::theme::reason(cx, format!("Could not load the sketch: {}", self.why));
                pane::failed(why, [retry(cx)], c).into_any_element()
            }
            Some("large") => nothing("Could not load the sketch", "Too large to show", None, c).into_any_element(),
            Some(_) => {
                let text = "It may have moved. Go back to the list";
                let retry = retry(cx).into_any_element();
                nothing("Could not load the sketch", text, Some(retry), c).into_any_element()
            }
            None => {
                let screen = match &self.screen {
                    _ if self.html.is_some() => self.preview.clone().into_any_element(),
                    Some(screen) => div()
                        .size_full()
                        .rounded(tokens::R_CONTROL)
                        .border_1()
                        .border_color(c.border)
                        .overflow_hidden()
                        .child(sketch::live(self.theme == "dark", cx, |cx| screen.draw(self.state, cx)))
                        .into_any_element(),
                    None => kit::loading("sk-one-loading", 4).into_any_element(),
                };
                div()
                    .size_full()
                    .p(tokens::SPACE_24)
                    .bg(c.surf_chrome)
                    .child(screen)
                    .into_any_element()
            }
        };
        page()
            .child(head)
            .child(self.states_el(file, cx))
            .child(div().flex_1().min_h_0().child(body))
    }

    // Asks before a sketch goes, or for its new name.
    fn question(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.renaming.is_some() {
            let close = Rc::new(on(cx, |s: &mut Self, window, cx| {
                s.note = None;
                s.answered(window, cx);
            }));
            let (cancel, save) = (
                close.clone(),
                on(cx, |s: &mut Self, window, cx| s.do_rename(window, cx)),
            );
            let c = Theme::of(cx).c;
            let ask = Modal::new("sk-rename", "Rename the sketch", move |_, window, cx| close(window, cx))
                .focus(&self.rename.focus_handle(cx))
                .child(Input::new(&self.rename))
                .children(self.note.clone().map(|n| kit::error_line(n, &c)))
                .button(Button::new("sk-rename-no", "Cancel").on_click(move |_, window, cx| cancel(window, cx)))
                .button(
                    Button::new("sk-rename-yes", "Save")
                        .primary()
                        .on_click(move |_, window, cx| save(window, cx)),
                );
            return Some(ask.into_any_element());
        }
        let name = self.deleting.as_ref()?;
        let ask = dialog::dialog(
            "sk-ask",
            format!("Delete {}?", sketch_title(name)),
            "",
            "Delete",
            cx.listener(|s, _, window, cx| s.do_delete(window, cx)),
            cx.listener(|s, _, window, cx| s.answered(window, cx)),
        );
        Some(ask.deletes().into_any_element())
    }

    // What failed, or that a sketch was deleted, with Undo.
    fn note_el(&self, c: &Colors, cx: &Context<Self>) -> Option<Div> {
        let close = kit::icon_button("sk-note-close", "Close", "close", c).on_click(cx.listener(|s, _, _, cx| {
            (s.note, s.gone) = (None, None);
            cx.notify();
        }));
        if let Some(note) = self.note.clone().filter(|_| self.renaming.is_none()) {
            return Some(kit::note(note, c.fg_strong, vec![close], c));
        }
        let gone = self.gone.as_ref()?;
        let undo =
            kit::button("sk-undo", "Undo", c).on_click(cx.listener(|s, _, window, cx| s.undo_delete(window, cx)));
        let text = format!("{} deleted", sketch_title(gone));
        Some(kit::note(text, c.fg_strong, vec![undo, close], c))
    }
}

impl Render for Sketches {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = Theme::of(cx).c;
        let shown = match self.open.clone() {
            Some(file) => self.sketch_el(&file, &c, cx),
            None => page()
                .child(self.list_head(&c, cx))
                .child(div().flex_1().min_h_0().child(self.list_el(&c, cx))),
        };
        keys::over(div().id("sketches"), CONTEXT, Some(&self.scroll))
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::back))
            .size_full()
            .child(kit::noted(shown, self.note_el(&c, cx)))
            .children(self.question(cx))
    }
}
