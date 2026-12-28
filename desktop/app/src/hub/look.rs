// What Mordin's pages are made of: the head, the round buttons, the rows of a list, a page with a side column, a message
// with its reply, and a page without rows.
use gpui_kit::prelude::*;
use gpui_kit::*;
use tilework_gpui::{Avatar, IconButton};

pub(super) use super::board::page;
pub use super::board::{bar_row, page_head};
use super::pebble::{MORDIN, pebble};
use crate::theme::press::on;
use crate::theme::{Colors, kit, tokens};

pub const ROW: Pixels = px(44.);
const TALL: Pixels = px(34.);
const FACT: Pixels = px(28.);
pub const TEXT_W: Pixels = px(748.);
const SIDE_W: Pixels = px(300.);
// With less room than this a page has its side column under the text.
pub const NARROW: Pixels = px(860.);
const EMPTY_W: Pixels = px(320.);

// The head of a page with its icon and name; what can be done comes after it.
pub fn head(icon: &str, name: impl Into<SharedString>, c: &Colors) -> Div {
    page_head(c)
        .child(kit::icon(icon, tokens::ICON, c.fg_muted))
        .child(kit::cut(name.into()).flex_1().min_w_0())
}

pub fn round<T: 'static>(
    id: &'static str,
    icon: &'static str,
    label: &'static str,
    cx: &Context<T>,
    act: impl Fn(&mut T, &mut Window, &mut Context<T>) + 'static,
) -> AnyElement {
    let act = on(cx, act);
    let button = IconButton::new(id, label, icon)
        .round()
        .tip(label)
        .on_click(move |_, window, cx| act(window, cx));
    div()
        .flex_none()
        .debug_selector(move || id.into())
        .child(button)
        .into_any_element()
}

// The same without the ring around it.
pub fn quiet<T: 'static>(
    id: &'static str,
    icon: &'static str,
    label: &'static str,
    cx: &Context<T>,
    act: impl Fn(&mut T, &mut Window, &mut Context<T>) + 'static,
) -> AnyElement {
    let act = on(cx, act);
    let button = IconButton::new(id, label, icon)
        .tip(label)
        .on_click(move |_, window, cx| act(window, cx));
    div()
        .flex_none()
        .debug_selector(move || id.into())
        .child(button)
        .into_any_element()
}

// A line of a list: what it is about in strong text, and its facts at the right.
pub fn line(id: impl Into<ElementId>, c: &Colors) -> Stateful<Div> {
    let over = c.background_row_hover;
    div()
        .id(id)
        .group(kit::ROW_GROUP)
        .flex()
        .flex_none()
        .items_center()
        .gap(tokens::SPACE_8)
        .h(ROW)
        .mx(tokens::SPACE_8)
        .pl(tokens::SPACE_8)
        .pr(tokens::SPACE_16)
        .rounded(tokens::R_CONTROL)
        .text_size(tokens::TEXT_SMALL)
        .hover(move |d| d.bg(over))
}

pub fn name(title: impl Into<SharedString>, c: &Colors) -> Stateful<Div> {
    kit::cut(title.into())
        .flex_1()
        .min_w_0()
        .font_weight(FontWeight::MEDIUM)
        .text_color(c.fg_strong)
}

pub fn fact(text: impl Into<SharedString>, tone: Hsla) -> Div {
    div()
        .flex_none()
        .text_size(tokens::TEXT_META)
        .text_color(tone)
        .child(text.into())
}

// The ring at the start of a task.
pub fn ring(done: bool, c: &Colors) -> Svg {
    if done {
        kit::icon("pass-filled", tokens::ICON_ROW, c.primary)
    } else {
        kit::icon("mark-empty", tokens::ICON_ROW, c.fg_muted)
    }
}

pub fn face(name: &str) -> Avatar {
    Avatar::new(name.to_owned()).small()
}

// Mordin has his own.
fn face_of(who: &str, c: &Colors) -> AnyElement {
    if who == MORDIN {
        pebble(tokens::H_PILL, c).into_any_element()
    } else {
        face(who).into_any_element()
    }
}

// The column a page is read in.
pub fn column() -> Div {
    div()
        .flex()
        .flex_col()
        .w_full()
        .max_w(TEXT_W)
        .mx_auto()
        .px(tokens::SPACE_24)
        .pt(tokens::SPACE_12)
        .pb(tokens::SPACE_48)
}

pub fn title(text: impl Into<SharedString>, c: &Colors) -> Div {
    div()
        .text_size(tokens::TEXT_PAGE_TITLE)
        .line_height(tokens::LINE_TITLE)
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(c.fg_strong)
        .child(text.into())
}

// Who it is from, and where and when.
pub fn by(who: &str, facts: &[String], c: &Colors) -> Div {
    let facts = facts
        .iter()
        .filter(|f| !f.is_empty())
        .map(|f| div().child(format!("·  {f}")));
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(tokens::SPACE_6)
        .pt(tokens::SPACE_6)
        .text_size(tokens::TEXT_SMALL)
        .text_color(c.fg_muted)
        .child(face_of(who, c))
        .child(
            div()
                .font_weight(FontWeight::MEDIUM)
                .text_color(c.fg)
                .child(who.to_owned()),
        )
        .children(facts)
}

pub fn prose(text: impl Into<SharedString>, c: &Colors) -> Div {
    div()
        .text_size(tokens::TEXT_READING)
        .line_height(tokens::LINE_READING)
        .text_color(c.fg)
        .child(text.into())
}

// The name over a few rows of a page, with how many of them are done.
pub fn sect(label: impl Into<SharedString>, count: impl Into<SharedString>, c: &Colors) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(tokens::SPACE_6)
        .h(tokens::H_CONTROL)
        .mt(tokens::SPACE_24)
        .mb(tokens::SPACE_4)
        .text_size(tokens::TEXT_META)
        .font_weight(FontWeight::MEDIUM)
        .text_color(c.fg_muted)
        .child(label.into())
        .child(div().font_weight(FontWeight::NORMAL).child(count.into()))
}

// A row under it, as high as its text needs.
pub fn tall(id: impl Into<ElementId>, c: &Colors) -> Stateful<Div> {
    let over = c.background_row_hover;
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(tokens::SPACE_8)
        .min_h(TALL)
        .mx(-tokens::SPACE_8)
        .px(tokens::SPACE_8)
        .py(tokens::SPACE_4)
        .rounded(tokens::R_CONTROL)
        .text_size(tokens::TEXT_SMALL)
        .hover(move |d| d.bg(over))
}

// What it says, and in quieter words what about it.
pub fn two(strong: impl Into<SharedString>, quiet: impl Into<SharedString>, c: &Colors) -> Div {
    div()
        .flex()
        .flex_1()
        .flex_wrap()
        .min_w_0()
        .gap_x(tokens::SPACE_6)
        .child(
            div()
                .min_w_0()
                .font_weight(FontWeight::MEDIUM)
                .text_color(c.fg_strong)
                .child(strong.into()),
        )
        .child(div().min_w_0().text_color(c.fg_muted).child(quiet.into()))
}

// A message, or the reply to it.
pub fn boxed(c: &Colors) -> Div {
    div()
        .flex()
        .flex_col()
        .mx(-tokens::SPACE_16)
        .mt(tokens::SPACE_24)
        .p(tokens::SPACE_16)
        .gap(tokens::SPACE_8)
        .rounded(tokens::R_CARD)
        .border_1()
        .border_color(c.border_card)
        .bg(c.surf_card)
}

pub fn from(who: &str, name: impl Into<SharedString>, when: impl Into<SharedString>, c: &Colors) -> Div {
    div()
        .flex()
        .items_center()
        .gap(tokens::SPACE_8)
        .text_size(tokens::TEXT_SMALL)
        .child(face_of(who, c))
        .child(
            div()
                .font_weight(FontWeight::MEDIUM)
                .text_color(c.fg_strong)
                .child(name.into()),
        )
        .child(div().min_w_0().text_color(c.fg_muted).child(when.into()))
}

// The side column of a page.
pub fn side(narrow: bool) -> Div {
    let side = div().flex().flex_col().gap(tokens::SPACE_24);
    if narrow {
        side.pt(tokens::SPACE_24)
    } else {
        side.flex_none().w(SIDE_W).pt(tokens::SPACE_12)
    }
}

pub fn side_group(label: impl Into<SharedString>, rows: impl IntoIterator<Item = AnyElement>, c: &Colors) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(tokens::SPACE_2)
        .child(
            div()
                .pb(tokens::SPACE_4)
                .text_size(tokens::TEXT_SMALL)
                .text_color(c.fg_muted)
                .child(label.into()),
        )
        .children(rows)
}

// A row there: `set` is false for what has no value yet.
pub fn side_row(
    id: impl Into<ElementId>,
    icon: impl IntoElement,
    label: impl Into<SharedString>,
    set: bool,
    c: &Colors,
) -> Stateful<Div> {
    let over = c.background_row_hover;
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .gap(tokens::SPACE_8)
        .h(FACT)
        .mx(-tokens::SPACE_8)
        .px(tokens::SPACE_8)
        .rounded(tokens::R_CONTROL)
        .text_size(tokens::TEXT_SMALL)
        .font_weight(FontWeight::MEDIUM)
        .text_color(if set { c.fg } else { c.fg_muted })
        .cursor_pointer()
        .hover(move |d| d.bg(over))
        .child(icon)
        .child(kit::cut(label.into()).flex_1().min_w_0())
}

// A page with nothing on it: why, and the way on.
pub fn nothing(
    icon: &str,
    head: impl Into<SharedString>,
    line: impl Into<SharedString>,
    buttons: impl IntoIterator<Item = AnyElement>,
    c: &Colors,
) -> Div {
    let line: SharedString = line.into();
    div().flex().flex_1().items_center().justify_center().child(
        div()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_8)
            .max_w(EMPTY_W)
            .child(div().pb(tokens::SPACE_16).child(kit::icon(icon, px(48.), c.fg_muted)))
            .child(
                div()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(c.fg_strong)
                    .child(head.into()),
            )
            .children((!line.is_empty()).then(|| {
                div()
                    .text_size(tokens::TEXT_SMALL)
                    .line_height(tokens::LINE_BODY)
                    .text_color(c.fg_muted)
                    .child(line)
            }))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(tokens::SPACE_8)
                    .pt(tokens::SPACE_8)
                    .children(buttons),
            ),
    )
}

// Mordin did not take the last sync: how old the page is, and Retry.
pub fn not_synced(hub: &Entity<super::Hub>, what: &str, c: &Colors, cx: &App) -> Option<Div> {
    let read = hub.read(cx);
    // The line over the page says that a Mac does not answer.
    read.refused()?;
    let when = read
        .synced_at
        .map(|at| format!(" {what} is from {}.", crate::time::stamp(at, crate::time::now_ms())));
    let words = format!("Mordin does not answer.{}", when.unwrap_or_default());
    let hub = hub.clone();
    let retry = kit::button("hub-retry", "Retry", c).on_click(move |_, _, cx| hub.update(cx, |hub, cx| hub.sync(cx)));
    let line = kit::notice(c)
        .child(kit::icon("warning", tokens::ICON, c.warn))
        .child(div().flex_1().min_w_0().text_color(c.fg_strong).child(words))
        .child(retry);
    Some(div().flex_none().px(tokens::SPACE_8).pt(tokens::SPACE_8).child(line))
}
