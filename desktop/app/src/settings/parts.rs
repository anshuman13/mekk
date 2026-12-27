// The pieces every group of Settings is built from: the page in its column, its name, the way back to a list, the name of
// a group and the rows of a card.
use gpui_kit::component::Sizable;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::theme::{Colors, kit, tokens};

const COLUMN: Pixels = px(640.);
const ROW_H: Pixels = px(60.);
const INSET: Pixels = tokens::SPACE_16;

pub fn column() -> Div {
    div()
        .flex()
        .flex_col()
        .w_full()
        .max_w(COLUMN + tokens::SPACE_32)
        .mx_auto()
        .px(tokens::SPACE_16)
        .pt(px(60.))
        .pb(tokens::SPACE_48)
        .gap(tokens::SPACE_16)
        .text_size(tokens::TEXT_SMALL)
}

// What the page is called and one line about it, with its buttons at the right.
pub fn title(name: impl Into<SharedString>, about: impl Into<SharedString>, c: &Colors) -> Div {
    div().flex().items_start().gap(tokens::SPACE_8).px(INSET).child(
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .gap(tokens::SPACE_4)
            .child(
                div()
                    .text_size(tokens::TEXT_PAGE_TITLE)
                    .line_height(tokens::LINE_TITLE)
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(c.fg_strong)
                    .child(name.into()),
            )
            .child(div().text_color(c.fg_muted).child(about.into())),
    )
}

// Back to the list a page was opened from. It stands in the room over the title.
pub fn back(id: &'static str, to: &'static str, c: &Colors) -> Stateful<Div> {
    let strong = c.fg_strong;
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(tokens::SPACE_6)
        .h(tokens::SPACE_16)
        .mt(-tokens::SPACE_32)
        .px(tokens::SPACE_8)
        .text_color(c.fg_muted)
        .cursor_pointer()
        .hover(move |d| d.text_color(strong))
        .child(kit::icon("chevron-left", tokens::ICON, c.fg_muted))
        .child(to)
}

// The name over a card, with what stands at its right.
pub fn head(name: impl Into<SharedString>, c: &Colors) -> Div {
    div()
        .flex()
        .items_center()
        .gap(tokens::SPACE_8)
        .min_h(tokens::H_TREE)
        .px(INSET)
        .mt(tokens::SPACE_24)
        .text_size(tokens::TEXT_BODY)
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(c.fg_strong)
        .child(div().flex_1().min_w_0().child(name.into()))
}

pub fn card(rows: Vec<AnyElement>, c: &Colors) -> Div {
    kit::list(rows, INSET, c)
}

// A row's name over one quiet line, which `.child` puts the control after.
pub fn row(
    id: impl Into<ElementId>,
    name: impl Into<SharedString>,
    under: impl Into<SharedString>,
    c: &Colors,
) -> Stateful<Div> {
    let (name, under): (SharedString, SharedString) = (name.into(), under.into());
    lined(
        id,
        name,
        (!under.is_empty()).then(|| div().text_color(c.fg_muted).child(under)),
        c,
    )
}

// The same with a line that says what is wrong.
pub fn row_wrong(
    id: impl Into<ElementId>,
    name: impl Into<SharedString>,
    why: impl Into<SharedString>,
    c: &Colors,
) -> Stateful<Div> {
    lined(id, name.into(), Some(div().text_color(c.err).child(why.into())), c)
}

fn lined(id: impl Into<ElementId>, name: SharedString, under: Option<Div>, c: &Colors) -> Stateful<Div> {
    kit::still_row(id).min_h(ROW_H).px(INSET).py(tokens::SPACE_8).child(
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
                    .child(name),
            )
            .children(under.map(|u| u.text_size(tokens::TEXT_META))),
    )
}

// Makes a row one that opens something, with the arrow at its end.
pub fn opens(row: Stateful<Div>, c: &Colors) -> Stateful<Div> {
    let hover = c.card_hover;
    row.cursor_pointer()
        .hover(move |d| d.bg(hover))
        .child(kit::icon("chevron-right", tokens::ICON, c.fg_muted))
}

// What a row says at its end, such as a version, and quieter what it has inside.
pub fn value(text: impl Into<SharedString>, c: &Colors) -> Div {
    div()
        .flex_none()
        .font_weight(FontWeight::MEDIUM)
        .text_color(c.fg)
        .child(text.into())
}

pub fn quiet_value(text: impl Into<SharedString>, c: &Colors) -> Div {
    div()
        .flex_none()
        .text_size(tokens::TEXT_META)
        .text_color(c.fg_muted)
        .child(text.into())
}

// A line under a card.
pub fn footnote(text: impl Into<SharedString>, c: &Colors) -> Div {
    div()
        .px(INSET)
        .text_size(tokens::TEXT_META)
        .text_color(c.fg_muted)
        .child(text.into())
}

// A quiet field over a list that narrows it, without a box.
pub fn filter(input: &Entity<InputState>, c: &Colors) -> Div {
    div()
        .flex()
        .items_center()
        .gap(tokens::SPACE_4)
        .h(tokens::H_CONTROL)
        .pl(INSET)
        .child(kit::icon("search", tokens::ICON, c.fg_muted))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(Input::new(input).appearance(false).small()),
        )
}

// The last line of a card that is not whole.
pub fn more(id: impl Into<ElementId>, label: impl Into<SharedString>, c: &Colors) -> Stateful<Div> {
    let strong = c.fg_strong;
    div()
        .id(id)
        .flex()
        .items_center()
        .h(tokens::ROW_H)
        .px(INSET)
        .text_size(tokens::TEXT_META)
        .font_weight(FontWeight::MEDIUM)
        .text_color(c.fg_muted)
        .cursor_pointer()
        .hover(move |d| d.text_color(strong))
        .child(label.into())
}
