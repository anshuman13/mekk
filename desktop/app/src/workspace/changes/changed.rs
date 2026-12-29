// The files of a commit or of a kept copy, one line each, and the diff of the one the arrows are on.
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::diff::{DiffMode, DiffPane, diff_view};
use crate::theme::{Colors, kit, tokens};
use crate::workspace::editor::{code_lang, grammar};
use crate::workspace::wide::wide_diff;

const FILES_H: Pixels = px(200.);
// The column of added or deleted lines.
const COUNT_W: Pixels = px(44.);

// `picked` is there for the row the arrows are on, and true while the page has the keys.
pub(super) fn row(i: usize, path: &str, picked: Option<bool>, c: &Colors) -> Stateful<Div> {
    div()
        .id(("changed", i))
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .h(tokens::H_TREE)
        .px(tokens::SPACE_16)
        .cursor_pointer()
        .map(|d| match picked {
            Some(keys) => kit::picked(d, keys, c),
            None => d.hover(|d| d.bg(c.list_hover)),
        })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis_middle()
                .child(path.to_owned()),
        )
}

pub(super) fn word(text: impl Into<SharedString>, c: &Colors) -> Div {
    div()
        .flex_none()
        .ml(tokens::SPACE_8)
        .text_size(tokens::TEXT_SMALL)
        .text_color(c.fg_muted)
        .child(text.into())
}

pub(super) fn counts(add: usize, del: usize, c: &Colors) -> [Div; 2] {
    let count = |text: String, tone: Hsla| div().flex_none().w(COUNT_W).text_right().text_color(tone).child(text);
    [count(format!("+{add}"), c.ok), count(format!("−{del}"), c.err)]
}

pub(super) fn list(scroll: &ScrollHandle, c: &Colors) -> Stateful<Div> {
    div()
        .id("changed-files")
        .flex()
        .flex_none()
        .flex_col()
        .max_h(FILES_H)
        .py(tokens::SPACE_4)
        .overflow_y_scroll()
        .restrict_scroll_to_axis()
        .track_scroll(scroll)
        .border_b_1()
        .border_color(c.border)
}

pub(in crate::workspace) fn no_diff(
    path: &str,
    why: &str,
    retry: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    c: &Colors,
    cx: &App,
) -> AnyElement {
    let retry = kit::button("diff-retry", "Retry", c).on_click(retry);
    crate::theme::failed(cx, format!("Could not load {path}: {why}"), Some(retry), c)
        .w_auto()
        .m(tokens::SPACE_8)
        .into_any_element()
}

pub(in crate::workspace) fn loading(reads: u64) -> AnyElement {
    div()
        .p(tokens::SPACE_8)
        .child(kit::loading(("diff-loading", reads as usize), 3))
        .into_any_element()
}

pub(in crate::workspace) fn says(text: &'static str, c: &Colors) -> AnyElement {
    div()
        .px(tokens::SPACE_16)
        .py(tokens::SPACE_12)
        .text_color(c.fg_muted)
        .child(text)
        .into_any_element()
}

pub(in crate::workspace) struct Texts<'a> {
    pub id: &'static str,
    pub path: &'a str,
    pub old: &'a str,
    pub new: &'a str,
    pub mode: DiffMode,
}

impl Texts<'_> {
    pub(in crate::workspace) fn diff(self, pane: &DiffPane, wide: &ScrollHandle, c: &Colors, cx: &App) -> AnyElement {
        let Self {
            id,
            path,
            old,
            new,
            mode,
        } = self;
        if old == new {
            return says("No changed text in this file", c);
        }
        let diff = diff_view(id, old, new, grammar(code_lang(path)), mode, pane, None, cx);
        wide_diff((id, 0usize), diff, old, new, mode, wide, cx)
    }
}
