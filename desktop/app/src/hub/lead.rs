// What Home and the Board share: the one thing on top of the page with its words and its buttons, and the head of a part
// under it.
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::theme::Colors;
use crate::theme::{kit, tokens};

// More is read on the page the button opens, so this one stays one page.
const LINES: usize = 4;

pub fn words(head: impl Into<SharedString>, line: impl Into<SharedString>, c: &Colors) -> Div {
    let line: SharedString = line.into();
    let line = (!line.is_empty()).then(|| {
        div()
            .pt(tokens::SPACE_4)
            .text_color(c.fg_muted)
            .line_clamp(LINES)
            .child(line)
    });
    div()
        .flex()
        .flex_col()
        .child(kit::item_title(head, c).line_clamp(2))
        .children(line)
}

pub fn foot(buttons: impl IntoIterator<Item = AnyElement>) -> Div {
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(tokens::SPACE_8)
        .pt(tokens::SPACE_12)
        .children(buttons)
}

pub fn part(label: impl Into<SharedString>, c: &Colors) -> Div {
    div()
        .pt(tokens::SPACE_24)
        .pb(tokens::SPACE_4)
        .text_color(c.fg_strong)
        .font_weight(FontWeight::MEDIUM)
        .child(label.into())
}
