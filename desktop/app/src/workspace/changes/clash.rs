// A merge that has stopped: each file in conflict with both sides of every place, one under the other. A choice is kept by
// the server until the merge is finished, so nothing is written before that and the phone shows the same.
use gpui_kit::prelude::*;
use gpui_kit::*;
use tilework_gpui::Button;

use super::Changes;
use crate::diff::{HEAD_H, Mark, card_head, code_text};
use crate::net::{ConflictFile, ConflictKind, ConflictPart, ConflictSide, ConflictState};
use crate::theme::menu::{self, Entry};
use crate::theme::press::found;
use crate::theme::{Colors, Theme, kit, tokens};
use crate::workspace::files::fetch;

// The lines around a place that show before the rest is folded.
const NEAR: usize = 3;
const FOLDS: usize = 8;

#[derive(Default)]
pub(super) struct Places {
    pub state: Option<ConflictState>,
    pub file: Option<ConflictFile>,
    // The file that was asked for.
    path: Option<String>,
    // The lines that were opened, by the part they are in.
    opened: Vec<usize>,
    // A choice is on its way.
    picking: bool,
    pub failed: Option<String>,
    asked: u64,
}

fn side_text(side: ConflictSide) -> &'static str {
    match side {
        ConflictSide::Ours => "Yours kept",
        ConflictSide::Theirs => "Theirs taken",
        ConflictSide::Both => "Both kept",
    }
}

impl Changes {
    // The places of the stopped merge can be chosen here. A rebase and its like swap the two sides.
    pub(super) fn by_places(&self) -> bool {
        self.stopped.is_some_and(|s| s.sides) && self.places.state.is_some()
    }

    // Every place of every file has a choice.
    pub(super) fn all_chosen(&self) -> bool {
        let state = self.places.state.as_ref().filter(|_| self.by_places());
        state.is_some_and(|s| s.outside == 0 && s.files.iter().all(|f| f.left == 0))
    }

    pub(super) fn left_of(&self, path: &str) -> Option<usize> {
        let state = self.places.state.as_ref()?;
        state.files.iter().find(|f| f.path == path).map(|f| f.left)
    }

    // Reads the files in conflict and the open one again.
    pub(super) fn read_places(&mut self, cx: &mut Context<Self>) {
        if !self.stopped.is_some_and(|s| s.sides) {
            self.places = Places::default();
            return;
        }
        self.places.asked += 1;
        let (api, chat, asked) = (self.api.clone(), self.chat.clone(), self.places.asked);
        let wanted = self.selected.clone().or(self.places.path.clone());
        fetch(
            cx,
            move || {
                let state = api.conflicts(&chat).map_err(|e| e.to_string())?;
                let has = |p: &String| state.files.iter().any(|f| f.path == *p);
                let path = wanted
                    .filter(has)
                    .or_else(|| state.files.first().map(|f| f.path.clone()));
                let file = match &path {
                    Some(path) => Some(api.conflict(&chat, path).map_err(|e| e.to_string())?),
                    None => None,
                };
                Ok((state, file))
            },
            move |c, got: Result<_, String>, cx| {
                if c.places.asked != asked {
                    return;
                }
                match got {
                    Ok((state, file)) => {
                        let path = file.as_ref().map(|f| f.path.clone());
                        if path != c.places.path {
                            c.places.opened.clear();
                            c.clash_scroll.set_offset(Point::default());
                        }
                        c.places.failed = None;
                        (c.places.state, c.places.path, c.places.file) = (Some(state), path, file);
                    }
                    Err(e) => c.places.failed = Some(e),
                }
                cx.notify();
            },
        );
    }

    // Keeps a side of a place, or of all places of the file. None takes it back.
    fn pick(&mut self, place: Option<usize>, side: Option<ConflictSide>, cx: &mut Context<Self>) {
        let Some(file) = self
            .places
            .file
            .clone()
            .filter(|_| !self.places.picking && self.busy.is_none())
        else {
            return;
        };
        self.places.picking = true;
        let (api, chat) = (self.api.clone(), self.chat.clone());
        let asked = chat.clone();
        cx.notify();
        fetch(
            cx,
            move || api.pick_side(&chat, &file, place, side).map_err(|e| e.to_string()),
            move |c, got, cx| {
                if c.chat != asked {
                    return;
                }
                c.places.picking = false;
                match got {
                    Ok(file) => c.places.file = Some(file),
                    // The file is another one by now, so what shows of it is read again.
                    Err(e) => c.places.failed = Some(e),
                }
                c.read_places(cx);
            },
        );
    }

    fn code(&self, file: &ConflictFile, lines: &[String], at: usize, mark: Option<Mark>, cx: &App) -> Div {
        div().children(
            lines
                .iter()
                .enumerate()
                .map(|(i, l)| code_text(&file.path, l.trim_end_matches('\r'), at + i, mark, cx)),
        )
    }

    // The lines between two places. Many of them fold behind one line that opens them.
    fn plain(&self, file: &ConflictFile, part: usize, cx: &Context<Self>) -> Div {
        let ConflictPart::Lines { lines, at } = &file.parts[part] else {
            return div();
        };
        let (first, last) = (part == 0, part + 1 == file.parts.len());
        let head = if first { 0 } else { NEAR.min(lines.len()) };
        let tail = if last {
            lines.len()
        } else {
            lines.len().saturating_sub(NEAR).max(head)
        };
        let end = if last { head.max(NEAR.min(lines.len())) } else { head };
        let hidden = if last { end..lines.len() } else { head..tail };
        if self.places.opened.contains(&part) || hidden.len() < FOLDS {
            return self.code(file, lines, *at, None, cx);
        }
        let c = Theme::of(cx).c;
        let fg = c.fg;
        let fold = div()
            .id(("clash-fold", part))
            .flex()
            .items_center()
            .justify_center()
            .h(tokens::H_CONTROL)
            .text_size(tokens::TEXT_META)
            .text_color(c.fg_muted)
            .cursor_pointer()
            .hover(move |d| d.text_color(fg))
            .child(format!("{} unchanged lines", hidden.len()))
            .on_click(cx.listener(move |ch, _, _, cx| {
                ch.places.opened.push(part);
                cx.notify();
            }));
        div()
            .child(self.code(file, &lines[..hidden.start], *at, None, cx))
            .child(fold)
            .child(self.code(file, &lines[hidden.end..], at + hidden.end, None, cx))
    }

    fn choice(
        &self,
        id: &str,
        label: &'static str,
        place: Option<usize>,
        side: ConflictSide,
        cx: &Context<Self>,
    ) -> Button {
        Button::new(SharedString::from(format!("{id}-{}", place.unwrap_or_default())), label)
            .round()
            .disabled(self.places.picking || self.busy.is_some())
            .on_click(cx.listener(move |ch, _, _, cx| ch.pick(place, Some(side), cx)))
    }

    fn picked_el(&self, place: Option<usize>, side: ConflictSide, c: &Colors, cx: &Context<Self>) -> Div {
        let again = Button::new(("clash-again", place.unwrap_or_default()), "Choose again")
            .quiet()
            .disabled(self.places.picking || self.busy.is_some())
            .on_click(cx.listener(move |ch, _, _, cx| ch.pick(place, None, cx)));
        div()
            .flex()
            .items_center()
            .gap(tokens::SPACE_6)
            .pl(px(58.))
            .py(tokens::SPACE_4)
            .text_size(tokens::TEXT_META)
            .text_color(c.fg_muted)
            .child(kit::icon("pass-filled", tokens::ICON_ROW, c.ok))
            .child(side_text(side))
            .child(again)
    }

    fn place_el(&self, file: &ConflictFile, part: usize, of: usize, c: &Colors, cx: &Context<Self>) -> Div {
        let ConflictPart::Place {
            place,
            ours,
            theirs,
            at,
            pick,
        } = &file.parts[part]
        else {
            return div();
        };
        let mine = |lines: &[String], at| self.code(file, lines, at, Some(Mark::Add), cx);
        let other = |lines: &[String], at| self.code(file, lines, at, Some(Mark::Del), cx);
        if let Some(side) = pick {
            let lines = match side {
                ConflictSide::Ours => div().child(mine(ours, *at)),
                ConflictSide::Theirs => div().child(mine(theirs, *at)),
                ConflictSide::Both => div().child(mine(ours, *at)).child(mine(theirs, at + ours.len())),
            };
            return div()
                .py(tokens::SPACE_4)
                .child(lines)
                .child(self.picked_el(Some(*place), *side, c, cx));
        }
        let head = |name: &'static str, branch: &str| {
            div()
                .flex()
                .items_center()
                .gap(tokens::SPACE_6)
                .h(tokens::H_CONTROL)
                .pl(px(60.))
                .text_size(tokens::TEXT_META)
                .font_weight(FontWeight::MEDIUM)
                .text_color(c.fg)
                .child(name)
                .child(
                    div()
                        .font_family(tokens::FONT_CODE)
                        .font_weight(FontWeight::NORMAL)
                        .text_color(c.fg_muted)
                        .child(branch.to_owned()),
                )
        };
        let none = |lines: &[String]| {
            lines.is_empty().then(|| {
                div()
                    .pl(px(60.))
                    .text_size(tokens::TEXT_META)
                    .text_color(c.fg_muted)
                    .child("No lines here")
            })
        };
        let n = *place;
        div()
            .my(tokens::SPACE_4)
            .border_y_1()
            .border_color(c.border_strong)
            .bg(c.background_quiet)
            .child(head("Yours", &file.ours))
            .children(none(ours))
            .child(mine(ours, *at))
            .child(head("Theirs", &file.theirs))
            .children(none(theirs))
            .child(other(theirs, *at))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(tokens::SPACE_6)
                    .pl(px(58.))
                    .pr(tokens::SPACE_16)
                    .py(tokens::SPACE_8)
                    .text_size(tokens::TEXT_META)
                    .child(found(
                        format!("clash-ours-{n}"),
                        self.choice("clash-ours", "Keep yours", Some(n), ConflictSide::Ours, cx),
                    ))
                    .child(found(
                        format!("clash-theirs-{n}"),
                        self.choice("clash-theirs", "Take theirs", Some(n), ConflictSide::Theirs, cx),
                    ))
                    .child(
                        self.choice("clash-both", "Keep both", Some(n), ConflictSide::Both, cx)
                            .quiet(),
                    )
                    .child(div().flex_1())
                    .child(div().text_color(c.fg_muted).child(format!("{} of {of}", n + 1))),
            )
    }

    // A file that is kept from one side as a whole, one that was edited by hand, or one that only the editor can show.
    fn whole_el(&self, file: &ConflictFile, c: &Colors, cx: &Context<Self>) -> Div {
        let line = |text: String| {
            div()
                .flex()
                .items_center()
                .gap(tokens::SPACE_8)
                .p(tokens::SPACE_16)
                .text_size(tokens::TEXT_SMALL)
                .child(div().flex_1().min_w_0().text_color(c.fg).child(text))
        };
        match (file.kind, file.pick) {
            (ConflictKind::Edited, _) => line("You solved it by hand. Finishing the merge takes it as it is.".into()),
            (ConflictKind::Whole, Some(side)) => self.picked_el(None, side, c, cx).py(tokens::SPACE_12),
            (ConflictKind::Whole, None) => {
                let text = match file.gone {
                    Some(ConflictSide::Ours) => format!("You removed this file, and {} changed it.", file.theirs),
                    Some(_) => format!("You changed this file, and {} removed it.", file.theirs),
                    None => "This file has no lines to show, so one side is kept.".to_owned(),
                };
                line(text)
                    .child(self.choice("clash-ours", "Keep yours", None, ConflictSide::Ours, cx))
                    .child(self.choice("clash-theirs", "Take theirs", None, ConflictSide::Theirs, cx))
            }
            _ => {
                let path = file.path.clone();
                line("The places in this file cannot be told apart here.".into()).child(
                    Button::new("clash-editor", "Open in the editor")
                        .round()
                        .on_click(cx.listener(move |ch, _, _, cx| ch.open_torn(path.clone(), cx))),
                )
            }
        }
    }

    fn clash_menu(&self, file: &ConflictFile, cx: &Context<Self>) -> Vec<Entry> {
        let all = |label: &'static str, side: ConflictSide, key: &'static str| {
            let me = cx.weak_entity();
            Entry::new(label, "check", move |_, cx| {
                let _ = me.update(cx, |ch, cx| ch.pick(None, Some(side), cx));
            })
            .note(key)
            .disabled(!matches!(file.kind, ConflictKind::Places | ConflictKind::Whole))
        };
        let (me, path) = (cx.weak_entity(), file.path.clone());
        vec![
            all("Keep yours everywhere", ConflictSide::Ours, "M"),
            all("Take theirs everywhere", ConflictSide::Theirs, "T"),
            Entry::new("Open in the editor", "file", move |_, cx| {
                let _ = me.update(cx, |ch, cx| ch.open_torn(path.clone(), cx));
            })
            .apart(),
        ]
    }

    // The keys for a whole file. In a merge that shows its places they choose, and can be taken back.
    pub(super) fn pick_all(&mut self, side: ConflictSide, cx: &mut Context<Self>) -> bool {
        let shows = self.by_places() && self.places.file.is_some();
        if shows {
            self.pick(None, Some(side), cx);
        }
        shows
    }

    pub(super) fn clash_el(&self, c: &Colors, cx: &mut Context<Self>) -> AnyElement {
        if let Some(e) = &self.places.failed {
            let retry = kit::button("clash-retry", "Try again", c).on_click(cx.listener(|ch, _, _, cx| {
                ch.places.failed = None;
                ch.read_places(cx);
            }));
            return crate::theme::failed(cx, e.clone(), Some(retry), c).into_any_element();
        }
        let Some(file) = &self.places.file else {
            return div().into_any_element();
        };
        let of = file
            .parts
            .iter()
            .filter(|p| matches!(p, ConflictPart::Place { .. }))
            .count();
        let body = if file.kind == ConflictKind::Places {
            div().children((0..file.parts.len()).map(|i| match file.parts[i] {
                ConflictPart::Lines { .. } => self.plain(file, i, cx),
                ConflictPart::Place { .. } => self.place_el(file, i, of, c, cx),
            }))
        } else {
            self.whole_el(file, c, cx)
        };
        let card =
            div()
                .rounded(tokens::R_CONTROL)
                .border_1()
                .border_color(c.border_card)
                .bg(c.background_lane_card)
                .overflow_hidden()
                .child(div().h(HEAD_H).border_b_1().border_color(c.border_card).child(
                    card_head(&file.path, 0, 0, c).child(menu::more_small("clash-more", self.clash_menu(file, cx))),
                ))
                .child(body);
        div()
            .id("clash-scroll")
            .size_full()
            .overflow_y_scroll()
            .restrict_scroll_to_axis()
            .track_scroll(&self.clash_scroll)
            .child(card)
            .into_any_element()
    }
}
