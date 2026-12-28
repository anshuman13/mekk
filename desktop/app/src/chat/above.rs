// What the lines above the box share: the running work and the messages that wait.
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::theme::{Colors, kit, tokens};

// The most of the window's height one of them takes.
pub const SHARE: f32 = 0.35;

const LINE_H: Pixels = px(36.);

pub fn panel(id: &'static str, window: &Window, c: &Colors) -> Stateful<Div> {
    div()
        .id(id)
        // From the cache nothing stretches it.
        .w_full()
        .flex()
        .flex_col()
        .max_h(window.viewport_size().height * SHARE)
        .overflow_y_scroll()
        .px(tokens::SPACE_16)
        .pt(tokens::SPACE_4)
        .text_size(tokens::TEXT_SMALL)
        .text_color(c.fg)
}

pub fn row() -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(tokens::SPACE_8)
        .min_h(tokens::H_LIST)
}

// One quiet line over the box: what it says, and at its end what you can do.
pub fn says(text: impl Into<String>, c: &Colors) -> Div {
    div()
        .flex()
        .items_center()
        .gap(tokens::SPACE_8)
        .min_h(LINE_H)
        .pl(tokens::SPACE_12)
        .pr(tokens::SPACE_6)
        .text_size(tokens::TEXT_SMALL)
        .font_weight(FontWeight::MEDIUM)
        .text_color(c.fg)
        .child(div().flex_1().min_w_0().child(kit::cut(text.into())))
}

pub fn over_box(line: impl IntoElement) -> Div {
    div().flex_none().px(tokens::SPACE_16).pb(tokens::SPACE_4).child(line)
}

// The line that counts the rows under it.
pub fn head(id: &'static str, mark: AnyElement) -> Stateful<Div> {
    row().id(id).debug_selector(|| id.into()).child(mark)
}

// Whether the rows under a head show.
pub fn chevron(open: bool, c: &Colors) -> Svg {
    let name = if open { "chevron-down" } else { "chevron-right" };
    kit::icon(name, tokens::ICON, c.fg_muted)
}
