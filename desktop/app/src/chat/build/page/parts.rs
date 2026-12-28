// What the pages of a build are drawn with: the title, a part under its name, the rows, the buttons at the head and the
// box of what waits for you.
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::BuildPage;
use super::feature::{MARK, Mark, mark_of};
use crate::theme::press::{filled, pill, press};
use crate::theme::{Colors, keys, kit, tokens};
use tilework_gpui::Button;

const ROW: Pixels = px(40.);

pub(super) fn small(text: impl Into<SharedString>, tone: Hsla) -> Div {
    div()
        .min_w_0()
        .text_size(tokens::TEXT_SMALL)
        .text_color(tone)
        .child(text.into())
}

// The title of a page with its text under it.
pub(super) fn page_top(name: &str, text: String, c: &Colors) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(tokens::SPACE_8)
        .child(
            div()
                .text_size(tokens::TEXT_PAGE_TITLE)
                .line_height(tokens::LINE_TITLE)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(c.fg_strong)
                .child(name.to_owned()),
        )
        .children((!text.is_empty()).then(|| reading(c).child(text)))
}

pub(super) fn reading(c: &Colors) -> Div {
    div()
        .text_size(tokens::TEXT_READING)
        .line_height(tokens::LINE_READING)
        .text_color(c.fg)
}

// A part of a page under its name, with what stands beside the name.
pub(super) fn section(label: impl Into<SharedString>, end: Option<Div>, c: &Colors) -> Div {
    let head = div()
        .flex()
        .items_center()
        .gap(tokens::SPACE_8)
        .min_h(tokens::H_CONTROL)
        .child(
            div()
                .flex_none()
                .text_size(tokens::TEXT_READING)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(c.fg_strong)
                .child(label.into()),
        )
        .children(end);
    div()
        .flex()
        .flex_col()
        .gap(tokens::SPACE_8)
        .pt(tokens::SPACE_32)
        .child(head)
}

// The name with how many there are, or how many of them are done.
pub(super) fn counted(label: &'static str, count: String, c: &Colors) -> Div {
    section(label, Some(small(count, c.fg_muted)), c)
}

fn row(id: impl Into<ElementId>) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .gap(tokens::SPACE_8)
        .min_h(ROW)
        .mx(-tokens::SPACE_8)
        .px(tokens::SPACE_8 - px(1.))
        .py(tokens::SPACE_4)
        .rounded(tokens::R_CONTROL)
        .border_1()
        .border_color(transparent_black())
        .text_size(tokens::TEXT_SMALL)
}

// A row that opens something. Its text lines up with the page's own, and Tab reaches it.
pub(super) fn open_row(id: impl Into<ElementId>, c: &Colors) -> Stateful<Div> {
    let (focus, over) = (c.focus, c.background_row_hover);
    row(id)
        .tab_index(0)
        .key_context(keys::CONTROL)
        .cursor_pointer()
        .hover(move |d| d.bg(over))
        .focus_visible(move |d| d.border_color(focus))
}

pub(super) fn still_row(id: impl Into<ElementId>) -> Stateful<Div> {
    row(id)
}

// A name, and what it is about in quieter words under it.
pub(super) fn words(name: impl Into<SharedString>, under: impl Into<SharedString>, c: &Colors) -> Div {
    let under = under.into();
    let under = (!under.is_empty()).then(|| div().text_size(tokens::TEXT_META).text_color(c.fg_muted).child(under));
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .gap(tokens::SPACE_2)
        .child(
            div()
                .font_weight(FontWeight::MEDIUM)
                .text_color(c.fg_strong)
                .child(name.into()),
        )
        .children(under)
}

// How it stands, what it is, and a word where that needs one.
pub(super) fn state_row(
    el: Stateful<Div>,
    at: Mark,
    name: &str,
    under: String,
    word: Option<&str>,
    c: &Colors,
) -> Stateful<Div> {
    let sign = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .w(MARK)
        // Beside the name.
        .when(!under.is_empty(), |d| d.self_start().h(tokens::LINE_SMALL).mt(px(1.)))
        .child(mark_of(at, word, c));
    el.child(sign)
        .child(words(name.to_owned(), under, c))
        .children(word.map(|word| {
            div()
                .flex_none()
                .text_size(tokens::TEXT_META)
                .text_color(c.fg_muted)
                .child(word.to_owned())
        }))
}

pub(super) fn rows(rows: impl IntoIterator<Item = impl IntoElement>) -> Div {
    div().flex().flex_col().children(rows)
}

// The box of what waits for you, over the title.
pub(super) fn boxed(c: &Colors) -> Div {
    div()
        .flex()
        .flex_col()
        .flex_none()
        .gap(tokens::SPACE_8)
        .p(tokens::SPACE_16)
        .rounded(tokens::R_CARD)
        .border_1()
        .border_color(c.border_card)
        .bg(c.surf_card)
        .text_size(tokens::TEXT_SMALL)
}

// Its title, and at the end how many come after it.
pub(super) fn box_title(text: impl Into<SharedString>, after: String, c: &Colors) -> Div {
    div()
        .flex()
        .items_center()
        .gap(tokens::SPACE_8)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(tokens::TEXT_READING)
                .line_height(tokens::LINE_READING)
                .font_weight(FontWeight::MEDIUM)
                .text_color(c.fg_strong)
                .child(text.into()),
        )
        .child(
            div()
                .flex_none()
                .text_size(tokens::TEXT_META)
                .text_color(c.fg_muted)
                .child(after),
        )
}

// Its buttons, the main one first, and at the other side what does not answer it.
pub(super) fn box_foot(buttons: Vec<AnyElement>, end: Option<AnyElement>) -> Div {
    div()
        .flex()
        .items_center()
        .gap(tokens::SPACE_8)
        .pt(tokens::SPACE_4)
        .children(buttons)
        .child(div().flex_1())
        .children(end)
}

// A command, whole however long it is.
pub(super) fn command(text: impl Into<SharedString>, c: &Colors) -> Div {
    div()
        .w_full()
        .p(tokens::SPACE_12)
        .rounded(tokens::R_CONTROL)
        .border_1()
        .border_color(c.border_card)
        .bg(c.surf_bg)
        .font_family(tokens::FONT_CODE)
        .text_size(tokens::TEXT_META)
        .text_color(c.fg_strong)
        .child(text.into())
}

fn plain(button: Button) -> Button {
    button.quiet().round()
}

impl BuildPage {
    pub(super) fn main_button(
        id: &'static str,
        label: impl Into<SharedString>,
        off: bool,
        cx: &Context<Self>,
        act: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> AnyElement {
        press(id, label, filled, off, cx, act)
    }

    pub(super) fn button(
        id: &'static str,
        label: impl Into<SharedString>,
        off: bool,
        cx: &Context<Self>,
        act: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> AnyElement {
        press(id, label, pill, off, cx, act)
    }

    // Without a ring.
    pub(super) fn plain_button(
        id: &'static str,
        label: impl Into<SharedString>,
        cx: &Context<Self>,
        act: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> AnyElement {
        press(id, label, plain, false, cx, act)
    }

    // The page this one was opened from, over its title.
    pub(super) fn back_line(
        to: impl Into<SharedString>,
        c: &Colors,
        cx: &Context<Self>,
        act: impl Fn(&mut Self, &mut Context<Self>) + 'static,
    ) -> Div {
        let over = c.fg_strong;
        let line = div()
            .id("build-back")
            .debug_selector(|| "build-back".into())
            .flex()
            .items_center()
            .gap(tokens::SPACE_8)
            .rounded(tokens::R_CONTROL)
            .text_size(tokens::TEXT_SMALL)
            .text_color(c.fg_muted)
            .cursor_pointer()
            .hover(move |d| d.text_color(over))
            .child(kit::icon("chevron-left", tokens::ICON, c.fg_muted).flex_none())
            .child(to.into())
            .on_click(cx.listener(move |p, _, _, cx| act(p, cx)));
        div().flex().pb(tokens::SPACE_12).child(line)
    }
}
