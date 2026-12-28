// What you answered, in the place of its card. Undo brings the card back. The phone has the same in HeldLine.kt.
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::chat::above;
use crate::store::{Held, Stage};
use crate::theme::Colors;
use tilework_gpui::Button;

pub fn held_line(
    id: &str,
    held: &Held,
    rests: bool,
    c: &Colors,
    undo: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Div {
    let button = (held.stage == Stage::Waits).then(|| {
        let id = ElementId::Name(format!("undo-{id}").into());
        div()
            .debug_selector(|| "answer-undo".into())
            .child(Button::new(id, "Undo").disabled(rests).on_click(undo))
    });
    above::says(held.line.clone(), c)
        .debug_selector(|| "answer-held".into())
        .w_full()
        .children(button)
}
