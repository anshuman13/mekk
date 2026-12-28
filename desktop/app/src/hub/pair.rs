// What the Library, Memory and Routines share: a list with what is chosen in it beside it, a page with a side column, a
// menu behind any element, and the window that writes something new.
use std::rc::Rc;

use gpui_kit::component::button::{Button as Plain, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState, Textarea, TextareaState};
use gpui_kit::component::menu::DropdownMenu as _;
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::look;
use crate::theme::menu::{self, Entry};
use crate::theme::{Colors, kit, tokens};

const LIST_W: Pixels = px(480.);
const PICK_H: Pixels = px(36.);
pub const WINDOW_W: Pixels = px(750.);

// The list at the left and what is chosen at the right.
pub fn pair(list: Div, pane: impl IntoElement, room: Pixels, c: &Colors) -> Div {
    let list = list
        .flex_none()
        .w(LIST_W.min(room * 0.45))
        .border_r_1()
        .border_color(c.border);
    div()
        .flex()
        .size_full()
        .child(list)
        .child(div().flex().flex_col().flex_1().min_w_0().h_full().child(pane))
}

// A row of the list at the left, with what stands small at its end.
pub fn pick(id: impl Into<ElementId>, words: String, end: Option<String>, on: bool, c: &Colors) -> Stateful<Div> {
    let over = c.background_row_hover;
    div()
        .id(id)
        .role(Role::ListItem)
        .aria_label(words.clone())
        .aria_selected(on)
        .flex()
        .flex_none()
        .items_center()
        .gap(tokens::SPACE_12)
        .h(PICK_H)
        .mx(tokens::SPACE_8)
        .px(tokens::SPACE_8)
        .rounded(tokens::R_CONTROL)
        .text_size(tokens::TEXT_SMALL)
        .cursor_pointer()
        .when(on, |d| d.bg(c.list_selected))
        .when(!on, |d| d.hover(move |d| d.bg(over)))
        .child(look::name(words, c))
        .children(end.map(|end| look::fact(end, c.fg_muted).max_w(relative(0.4)).truncate()))
}

// A page under its head that is read, with its side column beside it or under it.
pub fn with_side(column: Div, side: Div, narrow: bool) -> Div {
    div()
        .flex()
        .when(narrow, |d| d.flex_col())
        .gap(tokens::SPACE_48)
        .max_w(look::TEXT_W + px(348.) + tokens::SPACE_48)
        .mx_auto()
        .px(tokens::SPACE_48)
        .pt(tokens::SPACE_24)
        .pb(tokens::SPACE_48)
        .child(column.flex_1().min_w_0().max_w(look::TEXT_W))
        .child(side)
}

// Any element as the button of a menu.
pub fn opens(id: impl Into<ElementId>, el: Stateful<Div>, anchor: Anchor, entries: Vec<Entry>) -> AnyElement {
    let entries = Rc::new(entries);
    let button = Plain::new(id).ghost().p_0().h_auto().w_full().child(el.mx_0().w_full());
    let button = button.dropdown_menu_with_anchor(anchor, move |m, window, cx| menu::fill(m, &entries, window, cx));
    div().mx(-tokens::SPACE_8).child(button).into_any_element()
}

// A round button with words that opens a menu.
pub fn pill_menu(id: &'static str, label: &'static str, off: bool, entries: Vec<Entry>, c: &Colors) -> AnyElement {
    let entries = Rc::new(entries);
    let el = div()
        .flex()
        .items_center()
        .h(tokens::H_CONTROL)
        .px(tokens::SPACE_12)
        .rounded_full()
        .border_1()
        .border_color(c.border_card)
        .bg(c.field)
        .text_size(tokens::TEXT_META)
        .font_weight(FontWeight::MEDIUM)
        .text_color(c.fg)
        .when(off, |d| d.opacity(tokens::OFF))
        .child(label);
    if off {
        return el.into_any_element();
    }
    let button = Plain::new(id).ghost().p_0().h_auto().rounded(px(99.)).child(el);
    let button = button.dropdown_menu_with_anchor(Anchor::TopLeft, move |m, window, cx| {
        menu::fill(m, &entries, window, cx)
    });
    div().debug_selector(move || id.into()).child(button).into_any_element()
}

// What somebody said, word for word.
pub fn quote(words: &str, c: &Colors) -> Div {
    div()
        .border_l_2()
        .border_color(c.border_strong)
        .pl(tokens::SPACE_12)
        .child(look::prose(format!("“{words}”"), c))
}

pub fn quiet(line: impl Into<SharedString>, c: &Colors) -> Div {
    div()
        .text_size(tokens::TEXT_SMALL)
        .line_height(tokens::LINE_BODY)
        .text_color(c.fg_muted)
        .child(line.into())
}

// What an answer did.
pub fn did(line: &'static str, yes: bool, c: &Colors) -> Div {
    let (icon, tone) = if yes {
        ("pass-filled", c.ok)
    } else {
        ("close", c.fg_muted)
    };
    div()
        .flex()
        .items_center()
        .gap(tokens::SPACE_8)
        .pt(tokens::SPACE_24)
        .text_size(tokens::TEXT_SMALL)
        .text_color(c.fg_muted)
        .child(kit::icon(icon, tokens::ICON, tone))
        .child(line)
}

// The fields of a window: the name in large words, and the text under it.
pub fn name_field(input: &Entity<InputState>) -> Div {
    div()
        .mx(-tokens::SPACE_12)
        .font_weight(FontWeight::SEMIBOLD)
        .child(Input::new(input).appearance(false).text_size(tokens::TEXT_TITLE))
}

pub fn words_field(input: &Entity<TextareaState>) -> Div {
    div()
        .mx(-tokens::SPACE_12)
        .child(Textarea::new(input).appearance(false).text_size(tokens::TEXT_READING))
}

// The search over a list, with the way out of it.
pub fn search_row<T: 'static>(
    id: &'static str,
    input: &Entity<InputState>,
    c: &Colors,
    cx: &Context<T>,
    close: impl Fn(&mut T, &mut Window, &mut Context<T>) + 'static,
) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .h(tokens::ROW_H)
        .pl(tokens::SPACE_16)
        .pr(tokens::SPACE_8)
        .border_b_1()
        .border_color(c.border)
        .child(kit::icon("search", tokens::ICON, c.fg_muted))
        .child(div().flex_1().min_w_0().child(Input::new(input).appearance(false)))
        .child(look::quiet(id, "close", "Close search", cx, close))
}

// What can be done with what stands over it.
pub fn foot(buttons: impl IntoIterator<Item = AnyElement>) -> Div {
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(tokens::SPACE_8)
        .pt(tokens::SPACE_24)
        .children(buttons)
}
