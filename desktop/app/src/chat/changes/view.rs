use gpui_kit::component::ElementExt;
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::Changes;
use super::rules::{Change, changed, changes, undo_all};
use crate::chat::above;
use crate::chat::head::{self};
use crate::chat::work::column;
use crate::chat::{PageDown, PageUp, ToLatest};
use crate::diff::cards;
use crate::shell::frames;
use crate::theme::menu::{self, Entry};
use crate::theme::press::on;
use crate::theme::{Colors, Theme, dialog, kit, tokens};
use tilework_gpui::{Breadcrumbs, Choices};

const ROW_H: Pixels = tokens::ROW_H;
const FILE_W: Pixels = px(160.);
const STATE_W: Pixels = px(130.);

// The line over the box, while there are changes to look through.
pub fn look_line(files: usize, c: &Colors) -> (Div, Stateful<Div>) {
    let line = above::says(changed(files), c).debug_selector(|| "changed-line".into());
    let look = kit::button("look-through", "Look through them", c).debug_selector(|| "look-through".into());
    (line, look)
}

fn state(change: &Change, c: &Colors) -> Div {
    let (icon, color, word) = match change.state() {
        Some("undone") => ("mark-empty", c.fg_muted, "Undone"),
        Some(_) => ("mark-done", c.ok, "Kept"),
        None => ("mark-empty", c.fg_muted, "Not looked at"),
    };
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(tokens::SPACE_8)
        .w(STATE_W)
        .whitespace_nowrap()
        .text_color(c.fg_muted)
        .child(kit::icon(icon, tokens::ICON_ROW, color))
        .child(word)
}

fn line(c: &Colors) -> Div {
    div()
        .flex()
        .items_center()
        .gap(tokens::SPACE_16)
        .px(tokens::SPACE_8)
        .border_b_1()
        .border_color(c.border)
}

impl Changes {
    fn header(&self, all: &[Change], c: &Colors, cx: &Context<Self>) -> Div {
        let path =
            Breadcrumbs::new("changes-path").step(head::title(self.store.read(cx)), on(cx, |w, _, cx| w.close(cx)));
        let shown = self.at.and_then(|at| Some((at, all.get(at)?)));
        let (path, acts) = match shown {
            Some((at, change)) => (
                path.here(change.name()),
                self.can(cx).then(|| self.decides((at, all.len()), change, c, cx)),
            ),
            None => {
                let path = path.step("Changes", on(cx, |w, _, cx| w.resume(cx)));
                (path.here("All changes"), None)
            }
        };
        let more = menu::more("changes-more", self.more(all, cx));
        kit::page_bar(c)
            .child(div().min_w_0().child(path))
            .child(more)
            .child(div().flex_1())
            .children(acts)
    }

    // What is done with all of them at once.
    fn more(&self, all: &[Change], cx: &Context<Self>) -> Vec<Entry> {
        let some = |is: fn(&Change) -> bool| self.can(cx) && all.iter().any(is);
        let act = |label: &'static str, act: fn(&mut Self, &mut Context<Self>)| {
            let this = cx.entity();
            Entry::new(label, "", move |_, cx| this.update(cx, act))
        };
        let list = self.at.is_some().then(|| act("All changes", |w, cx| w.go(None, cx)));
        let keep = some(|c| c.state().is_none()).then(|| act("Keep all", |w, cx| w.decide_all("keep", cx)));
        let undo = some(|c| !c.file.binary && c.state() != Some("undone")).then(|| {
            act("Undo all…", |w, cx| {
                w.asks = true;
                cx.notify();
            })
        });
        list.into_iter().chain(keep).chain(undo).collect()
    }

    // Undo it and Keep, or the way to the end of a change that is not read yet.
    fn decides(&self, (at, all_count): (usize, usize), change: &Change, c: &Colors, cx: &Context<Self>) -> Div {
        let undo = (!change.file.binary && change.state() != Some("undone")).then(|| {
            kit::button("change-undo", "Undo it", c)
                .debug_selector(|| "change-undo".into())
                .on_click(cx.listener(|w, _, _, cx| w.decide("undo", cx)))
        });
        let go = if self.waits() && self.below {
            kit::primary("change-end", "Go to the end", "", c)
                .debug_selector(|| "change-end".into())
                .on_click(cx.listener(|w, _, _, cx| w.to_end(cx)))
        } else {
            kit::primary("change-keep", "Keep", "", c)
                .debug_selector(|| "change-keep".into())
                .on_click(cx.listener(|w, _, _, cx| w.decide("keep", cx)))
        };
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(tokens::SPACE_8)
            .child(
                div()
                    .text_color(c.fg_muted)
                    .child(format!("{} of {}", at + 1, all_count)),
            )
            .children(undo)
            .child(go)
    }

    // The name of each change, to go to it.
    fn names(&self, at: usize, all: &[Change], cx: &Context<Self>) -> Stateful<Div> {
        let this = cx.weak_entity();
        let names: Vec<String> = all.iter().map(Change::name).collect();
        let pills = Choices::pills("change-names", "Changes", names, at).on_pick(move |i, _, cx| {
            let _ = this.update(cx, |w, cx| w.go(Some(*i), cx));
        });
        div()
            .id("change-names-row")
            .flex()
            .flex_none()
            .overflow_x_scroll()
            .px(tokens::SPACE_16)
            .py(tokens::SPACE_8)
            .child(pills)
    }

    fn failure(&self, c: &Colors) -> Option<Div> {
        (self.failed.clone()).map(|why| div().text_color(c.err).child(why))
    }

    fn one(&self, at: usize, all: &[Change], c: &Colors, cx: &Context<Self>) -> Div {
        let file = &all[at].file;
        let (add, del) = match all[at].hunk {
            Some(h) => (h.add.len(), h.del.len()),
            None => (file.lines.as_ref().map_or(0, Vec::len), 0),
        };
        let code = match &self.code {
            Some((i, code)) if *i == at => div()
                .debug_selector(|| "change-lines".into())
                .py(tokens::SPACE_4)
                .overflow_hidden()
                .child(code.draw(cx)),
            _ => div()
                .px(tokens::SPACE_16)
                .py(tokens::SPACE_12)
                .text_color(c.fg_muted)
                .child(match file.large {
                    true => "Too large to show, see Changes",
                    false => "This file has no lines to show",
                }),
        };
        let card = div()
            .rounded(tokens::R_CONTROL)
            .border_1()
            .border_color(c.border_card)
            .bg(c.background_lane_card)
            .child(cards::card_head(&file.path, add, del, c))
            .child(code);
        let page = div()
            .id("change")
            .debug_selector(|| "change".into())
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(tokens::SPACE_8)
                    .px(tokens::SPACE_16)
                    .pb(tokens::SPACE_16)
                    .children(self.failure(c))
                    .child(card),
            );
        let this = cx.entity().downgrade();
        div()
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .child(self.names(at, all, cx))
            .child(page)
            .on_prepaint(move |_, window, cx| {
                window.defer(cx, move |_, cx| {
                    let _ = this.update(cx, |w, cx| w.look(cx));
                });
            })
    }

    fn list(&self, all: &[Change], c: &Colors, cx: &Context<Self>) -> Div {
        let top = column()
            .flex_none()
            .pb_0()
            .gap(tokens::SPACE_12)
            .child(kit::heading("All changes", None, c))
            .children(self.failure(c));
        let head = line(c)
            .h(tokens::H_LIST)
            .text_size(tokens::TEXT_META)
            .text_color(c.fg_muted)
            .child(div().flex_1().child("Change"))
            .child(div().flex_none().w(FILE_W).child("File"))
            .child(div().flex_none().w(STATE_W).child("State"));
        let (colors, count) = (*c, all.len());
        let rows = uniform_list(
            "change-rows",
            count,
            cx.processor(move |w: &mut Self, range: std::ops::Range<usize>, _, cx| {
                let all = changes(w.files(cx));
                let rows = range.filter_map(|i| Some(row(i, all.get(i)?, &colors, cx)));
                rows.collect::<Vec<_>>()
            }),
        )
        .size_full();
        div()
            .flex()
            .flex_col()
            .size_full()
            .child(top)
            .child(column().flex_none().pt(tokens::SPACE_4).pb_0().child(head))
            .child(div().flex_1().min_h_0().child(rows))
    }
}

fn row(at: usize, change: &Change, c: &Colors, cx: &Context<Changes>) -> Div {
    let hover = c.list_hover;
    let row = line(c)
        .id(("change-row", at))
        .debug_selector(|| format!("change-row-{at}"))
        .h(ROW_H)
        .cursor_pointer()
        .hover(move |d| d.bg(hover))
        .on_click(cx.listener(move |w, _, _, cx| w.go(Some(at), cx)))
        .child(div().flex_1().min_w_0().truncate().child(change.name()))
        .child(
            div()
                .flex_none()
                .w(FILE_W)
                .truncate()
                .text_color(c.fg_muted)
                .child(change.file.path.clone()),
        )
        .child(state(change, c));
    column().pt_0().pb_0().child(row)
}

impl Render for Changes {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        frames::drew("changes", cx);
        let c = Theme::of(cx).c;
        let all = changes(self.files(cx));
        let body = match self.at.filter(|at| *at < all.len()) {
            Some(at) => self.one(at, &all, &c, cx),
            None => self.list(&all, &c, cx),
        };
        let count = all.len();
        let note = self.note.as_ref().map(|n| {
            let undo = kit::button("change-back", "Undo", &c)
                .debug_selector(|| "change-back".into())
                .on_click(cx.listener(|w, _, _, cx| w.take_back(cx)));
            kit::note(n.text.clone(), c.fg_strong, vec![undo], &c)
        });
        let ask = self.asks.then(|| {
            let yes = cx.listener(|w, _, _, cx| w.decide_all("undo", cx));
            let no = cx.listener(|w, _, _, cx| {
                w.asks = false;
                cx.notify();
            });
            let text =
                "The files get the text they had before this answer. You can bring the changes back from the chat.";
            dialog::dialog("undo-all", undo_all(count), text, "Undo all", yes, no).for_good()
        });
        div()
            .track_focus(&self.keys)
            .on_key_down(cx.listener(|w, e: &KeyDownEvent, window, cx| {
                if w.key(e, window, cx) {
                    cx.stop_propagation();
                }
            }))
            .on_action(cx.listener(|w, _: &PageUp, _, cx| w.page(-w.turn(), cx)))
            .on_action(cx.listener(|w, _: &PageDown, _, cx| w.page(w.turn(), cx)))
            .on_action(cx.listener(|w, _: &ToLatest, _, cx| w.page(w.scroll.max_offset().y, cx)))
            // A click on a button leaves the keys with the page.
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|w, _, window, cx| {
                    if w.is_open() && !w.asks {
                        w.keys.focus(window, cx);
                    }
                }),
            )
            .flex()
            .flex_col()
            .size_full()
            .bg(c.surf_bg)
            .text_color(c.fg)
            .text_size(tokens::TEXT_BODY)
            .child(self.header(&all, &c, cx))
            .child(div().flex_1().min_h_0().child(body))
            .children(note)
            .children(ask)
    }
}
