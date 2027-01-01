use gpui_kit::component::Root;
use gpui_kit::prelude::*;
use gpui_kit::{Context, Modifiers, MouseButton, TestAppContext, Window, WindowAppearance, div, list, point, px};

use crate::settings::prefs::{self, Prefs};
use crate::theme::Theme;

use super::{Cards, FileDiff, Shape, copy_selected};

struct Page(Cards<()>);

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = list(
            self.0.list.clone(),
            cx.processor(|p: &mut Self, at: usize, _, cx| match &p.0.items[at] {
                super::CardItem::Line(f, i) => p.0.line(at, *f, *i, cx).into_any_element(),
                super::CardItem::Pair(f, l, r) => p.0.pair(at, *f, *l, *r, cx).into_any_element(),
                _ => div().into_any_element(),
            }),
        );
        div().size_full().child(self.0.over(rows.size_full()))
    }
}

// What ⌘C gives after a drag from one item of the list to another, each with how far right it is, scrolled in between.
fn copied(cx: &mut TestAppContext, split: bool, from: (usize, f32), to: (usize, f32), wheel: f32) -> String {
    cx.update(|cx| {
        gpui_kit::init(cx);
        prefs::apply(Prefs::default(), cx);
        Theme::follow(WindowAppearance::Dark, cx);
    });
    let new: String = (0..80).map(|n| format!("new {n}\n")).collect();
    let (shown, cx) = cx.add_window_view(|window, cx| {
        let page = cx.new(|_| {
            let mut cards = Cards::default().picked();
            cards.shape = Shape {
                split,
                no_spaces: false,
            };
            cards.set(vec![FileDiff::of_texts(
                "a.txt",
                "\tkept\nold\n",
                &format!("\tkept\n{new}"),
            )]);
            cards.lay_out(|_, _| vec![], |_| vec![]);
            Page(cards)
        });
        Root::new(page, window, cx)
    });
    cx.run_until_parked();
    let list = shown.read_with(cx, |r, cx| {
        let page = r.view().clone().downcast::<Page>().unwrap();
        page.read(cx).0.list.clone()
    });
    let at = |(item, x): (usize, f32)| point(px(x), list.bounds_for_item(item).unwrap().center().y);
    let none = Modifiers::default();
    let start = at(from);
    cx.simulate_mouse_down(start, MouseButton::Left, none);
    cx.simulate_mouse_move(start + point(px(9.), px(0.)), Some(MouseButton::Left), none);
    if wheel > 0. {
        list.scroll_by(px(wheel));
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
    }
    let end = at(to);
    cx.simulate_mouse_move(end, Some(MouseButton::Left), none);
    cx.run_until_parked();
    cx.simulate_mouse_up(end, MouseButton::Left, none);
    cx.run_until_parked();
    cx.update(|window, cx| {
        copy_selected(window, cx);
        cx.read_from_clipboard().and_then(|c| c.text()).unwrap_or_default()
    })
}

// Item 0 is the head of the file. The code starts at 60.
#[gpui_kit::test]
fn a_copy_has_the_code_and_its_tabs(cx: &mut TestAppContext) {
    assert_eq!(copied(cx, false, (1, 61.), (3, 900.), 0.), "\tkept\nold\nnew 0");
}

#[gpui_kit::test]
fn a_copy_from_one_side_leaves_the_other_out(cx: &mut TestAppContext) {
    let right = f32::from(px(1920. / 2.)) + 61.;
    assert_eq!(copied(cx, true, (1, right), (3, 1900.), 0.), "\tkept\nnew 0\nnew 1");
}

#[gpui_kit::test]
fn a_copy_has_the_lines_that_were_scrolled_away(cx: &mut TestAppContext) {
    let text = copied(cx, false, (1, 61.), (70, 900.), 1000.);
    assert_eq!((text.lines().count(), text.lines().last()), (70, Some("new 67")));
}
