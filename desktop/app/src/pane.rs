// The parts of a page that is one list from edge to edge, as the Board draws its list: groups that fold over plain rows,
// a line that says what went wrong, and a page without anything. Travel and Finance are built from them.
use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::*;
use tilework_gpui::Button;

pub(crate) use crate::hub::board::bar::{bar_row, page, page_head};
use crate::theme::press::on;
use crate::theme::{Colors, Theme, kit, tokens};

const ROW_H: Pixels = px(36.);

// A row that only shows something.
pub fn still(id: impl Into<ElementId>) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(tokens::SPACE_8)
        .min_h(ROW_H)
        .px(tokens::SPACE_12)
        .mx(tokens::SPACE_8)
        .rounded(tokens::R_CONTROL)
        .text_size(tokens::TEXT_SMALL)
}

pub fn row(id: impl Into<ElementId>, c: &Colors) -> Stateful<Div> {
    let over = c.background_row_hover;
    still(id).cursor_pointer().hover(move |d| d.bg(over))
}

// What a row is called.
pub fn name(text: impl Into<SharedString>, c: &Colors) -> Div {
    div()
        .min_w_0()
        .font_weight(FontWeight::MEDIUM)
        .text_color(c.fg_strong)
        .child(kit::cut(text))
}

// What stands small beside the name or at the end of a row.
pub fn meta(text: impl Into<SharedString>, color: Hsla) -> Div {
    div()
        .flex_none()
        .text_size(tokens::TEXT_META)
        .text_color(color)
        .child(text.into())
}

// A muted line under the rows.
pub fn foot(text: impl Into<SharedString>, c: &Colors) -> Div {
    div()
        .px(tokens::SPACE_16 + tokens::SPACE_4)
        .py(tokens::SPACE_16)
        .text_size(tokens::TEXT_SMALL)
        .text_color(c.fg_muted)
        .child(text.into())
}

// "Show 6 more" after the first rows.
pub fn more(id: impl Into<ElementId>, left: usize, c: &Colors) -> Stateful<Div> {
    row(id, c).text_color(c.fg_muted).child(format!("Show {left} more"))
}

// A small heading over rows, which folds them. The arrow stands after its words.
pub fn group<T: 'static>(
    key: &'static str,
    label: impl Into<SharedString>,
    count: Option<usize>,
    open: bool,
    rows: impl IntoIterator<Item = AnyElement>,
    cx: &Context<T>,
    fold: impl Fn(&mut T, &mut Context<T>) + 'static,
) -> Div {
    let c = Theme::of(cx).c;
    let (label, strong): (SharedString, _) = (label.into(), c.fg_strong);
    let head = div()
        .id(SharedString::from(format!("{key}-{label}")))
        .role(Role::Button)
        .aria_label(label.clone())
        .aria_expanded(open)
        .flex()
        .items_center()
        .self_start()
        .gap(tokens::SPACE_6)
        .h(tokens::H_LIST)
        .ml(tokens::SPACE_16 + tokens::SPACE_4)
        .cursor_pointer()
        .text_size(tokens::TEXT_META)
        .font_weight(FontWeight::MEDIUM)
        .text_color(c.fg_muted)
        .hover(move |d| d.text_color(strong))
        .child(label)
        .children(count.map(|n| div().font_weight(FontWeight::NORMAL).child(n.to_string())))
        .child(kit::icon(
            if open { "chevron-down" } else { "chevron-right" },
            tokens::ICON_SMALL,
            c.fg_muted,
        ))
        .on_click(cx.listener(move |page, _, _, cx| fold(page, cx)));
    let rows = open.then(|| rows.into_iter().collect::<Vec<_>>());
    div()
        .flex()
        .flex_col()
        .pb(tokens::SPACE_16)
        .child(head)
        .children(rows.into_iter().flatten())
}

// A page or a part of it without anything: what comes here and how it gets here.
pub fn empty(
    icon: &str,
    title: impl Into<SharedString>,
    text: impl Into<SharedString>,
    buttons: impl IntoIterator<Item = Button>,
    c: &Colors,
) -> Div {
    let text = text.into();
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap(tokens::SPACE_6)
        .pt(px(120.))
        .px(tokens::SPACE_24)
        .text_center()
        .text_size(tokens::TEXT_SMALL)
        .child(div().pb(tokens::SPACE_8).child(kit::icon(icon, px(22.), c.fg_muted)))
        .child(
            div()
                .text_size(tokens::TEXT_BODY)
                .font_weight(FontWeight::MEDIUM)
                .text_color(c.fg_strong)
                .child(title.into()),
        )
        .children((!text.is_empty()).then(|| div().max_w(px(380.)).text_color(c.fg_muted).child(text)))
        .child(div().flex().gap(tokens::SPACE_8).pt(tokens::SPACE_12).children(buttons))
}

// What could not be read, over the page that shows what is known.
pub fn failed(text: impl Into<SharedString>, end: impl IntoIterator<Item = Button>, c: &Colors) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(tokens::SPACE_8)
        .min_h(px(40.))
        .pl(tokens::SPACE_16 + tokens::SPACE_4)
        .pr(tokens::SPACE_8)
        .border_b_1()
        .border_color(c.border)
        .text_size(tokens::TEXT_SMALL)
        .text_color(c.fg_muted)
        .child(kit::icon("warning", tokens::ICON, c.warn))
        .child(div().flex_1().min_w_0().child(text.into()))
        .children(end)
}

// A form in place of a page: what it is for, and its fields as rows of one card.
pub fn form(
    title: impl Into<SharedString>,
    text: impl Into<SharedString>,
    fields: impl IntoIterator<Item = AnyElement>,
    buttons: impl IntoIterator<Item = Button>,
    c: &Colors,
) -> Div {
    let text = text.into();
    div()
        .flex()
        .flex_col()
        .w_full()
        .max_w(tokens::W_READING)
        .mx_auto()
        .px(tokens::SPACE_24)
        .pt(tokens::SPACE_48)
        .pb(tokens::SPACE_48)
        .text_size(tokens::TEXT_SMALL)
        .child(kit::item_title(title, c))
        .children((!text.is_empty()).then(|| div().pt(tokens::SPACE_4).text_color(c.fg_muted).child(text)))
        .child(div().h(tokens::SPACE_24))
        .child(kit::list(fields.into_iter().collect(), kit::ROW_PAD, c))
        .child(
            div()
                .flex()
                .justify_end()
                .gap(tokens::SPACE_8)
                .pt(tokens::SPACE_16)
                .children(buttons),
        )
}

// A field of a form: its name and what it takes, the field at the right, and under it what else has to be said.
pub fn field(
    label: impl Into<SharedString>,
    help: impl Into<SharedString>,
    control: impl IntoElement,
    under: Option<Div>,
    c: &Colors,
) -> AnyElement {
    let help = help.into();
    div()
        .flex()
        .flex_col()
        .px(kit::ROW_PAD)
        .py(tokens::SPACE_12)
        .child(
            div()
                .flex()
                .items_center()
                .gap(tokens::SPACE_16)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(c.fg_strong)
                                .child(label.into()),
                        )
                        .children(
                            (!help.is_empty())
                                .then(|| div().text_size(tokens::TEXT_META).text_color(c.fg_muted).child(help)),
                        ),
                )
                .child(div().flex_none().w(px(260.)).child(control)),
        )
        .children(under)
        .into_any_element()
}

// A button that does something on the page that draws it.
pub fn button<T: 'static>(
    id: &'static str,
    label: impl Into<SharedString>,
    cx: &Context<T>,
    act: impl Fn(&mut T, &mut Window, &mut Context<T>) + 'static,
) -> Button {
    let act = Rc::new(on(cx, act));
    Button::new(id, label)
        .round()
        .on_click(move |_, window, cx| act(window, cx))
}
