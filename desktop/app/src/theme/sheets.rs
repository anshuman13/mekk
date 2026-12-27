// The picture of a page where nothing is open, a stack of sheets over one line, and the quiet line over a group.
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::{Colors, tokens};

const WIDTH: Pixels = px(96.);
const HEIGHT: Pixels = px(72.);

fn sheet(top: f32, bounds: Bounds<Pixels>, whole: bool) -> Option<Path> {
    let at = |x: f32, y: f32| point(bounds.origin.x + px(x), bounds.origin.y + px(y + top));
    let mut line = PathBuilder::stroke(px(1.3));
    line.move_to(at(6., 22.));
    if whole {
        line.line_to(at(48., 4.));
        line.line_to(at(90., 24.));
    }
    line.move_to(at(6., 22.));
    line.line_to(at(46., 44.));
    line.line_to(at(90., 24.));
    line.build().ok()
}

fn words(bounds: Bounds<Pixels>) -> Vec<Path> {
    let rows = [(31., 20.), (41., 25.), (51., 30.)];
    let dashes = rows
        .into_iter()
        .flat_map(|(x, y)| (0..3).map(move |i| (x + 7. * i as f32, y - 3. * i as f32)));
    dashes
        .filter_map(|(x, y)| {
            let mut line = PathBuilder::stroke(px(1.3));
            line.move_to(point(bounds.origin.x + px(x), bounds.origin.y + px(y)));
            line.line_to(point(bounds.origin.x + px(x + 4.), bounds.origin.y + px(y - 1.7)));
            line.build().ok()
        })
        .collect()
}

pub fn sheets(c: &Colors) -> impl IntoElement + use<> {
    let (near, far) = (c.fg_strong, c.fg_muted.opacity(0.7));
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            for top in [18., 9.] {
                if let Some(path) = sheet(top, bounds, false) {
                    window.paint_path(path, far);
                }
            }
            for path in sheet(0., bounds, true).into_iter().chain(words(bounds)) {
                window.paint_path(path, near);
            }
        },
    )
    .w(WIDTH)
    .h(HEIGHT)
}

// The picture in the middle of what is empty, with the title, a line and a button under it when there are any.
pub fn nothing(
    title: impl Into<SharedString>,
    under: impl Into<SharedString>,
    button: Option<AnyElement>,
    c: &Colors,
) -> Div {
    let (title, under): (SharedString, SharedString) = (title.into(), under.into());
    let titled = !under.is_empty() || button.is_some();
    div()
        .flex()
        .flex_col()
        .size_full()
        .items_center()
        .justify_center()
        .gap(tokens::SPACE_8)
        .px(tokens::SPACE_24)
        .text_size(tokens::TEXT_SMALL)
        .text_center()
        .child(div().pb(tokens::SPACE_24).child(sheets(c)))
        .child(
            div()
                .text_color(if titled { c.fg_strong } else { c.fg_muted })
                .when(titled, |d| d.font_weight(FontWeight::MEDIUM))
                .child(title),
        )
        .children((!under.is_empty()).then(|| div().max_w(px(340.)).text_color(c.fg_muted).child(under)))
        .children(button.map(|b| div().pt(tokens::SPACE_8).child(b)))
}

// The line over the rows of a group: its name, how many they are and the arrow that folds them, without a ground.
pub fn group_line(
    id: impl Into<ElementId>,
    name: impl Into<SharedString>,
    n: usize,
    open: bool,
    c: &Colors,
) -> Stateful<Div> {
    let fg = c.fg;
    let arrow = if open { "fold-open" } else { "fold-shut" };
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(tokens::SPACE_6)
        .h(tokens::H_CONTROL)
        .my(tokens::SPACE_4)
        .px(tokens::SPACE_8)
        .text_size(tokens::TEXT_META)
        .font_weight(FontWeight::MEDIUM)
        .text_color(c.fg_muted)
        .cursor_pointer()
        .hover(move |d| d.text_color(fg))
        .child(name.into())
        .child(div().opacity(0.6).child(n.to_string()))
        .child(super::kit::icon(arrow, tokens::ICON_SMALL, c.fg_muted.opacity(0.6)))
}
