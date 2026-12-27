// New trip asks in a small dialog; a trip's name and days and the home address are forms in place of the page.
use gpui_kit::component::input::Input;
use gpui_kit::prelude::*;
use gpui_kit::*;
use tilework_gpui::{Button, Field, Modal};

use super::{Sheet, Travel};
use crate::held::ELSEWHERE;
use crate::pane;
use crate::theme::{Theme, tokens};

const LINES: [&str; 3] = ["tv-line-0", "tv-line-1", "tv-line-2"];

impl Travel {
    fn cancel(&self, id: &'static str, cx: &mut Context<Self>) -> Button {
        pane::button(id, "Cancel", cx, Self::cancel_sheet)
    }

    fn save(&self, label: &'static str, cx: &mut Context<Self>) -> Button {
        pane::button("tv-sheet-save", label, cx, |t, _, cx| t.save_sheet(cx))
            .primary()
            .loading(self.saving)
    }

    pub(super) fn new_el(&self, cx: &mut Context<Self>) -> Modal {
        let close = cx.listener(|t, _: &ClickEvent, window, cx| t.cancel_sheet(window, cx));
        let days = div()
            .flex()
            .gap(tokens::SPACE_12)
            .child(div().flex_1().child(Field::text("First day", &self.from.input)))
            .child(div().flex_1().child(Field::text("Last day", &self.to.input)));
        let fields = div()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_16)
            .child(Field::text("Name", &self.name.input))
            .child(days);
        Modal::new("tv-new-trip", "New trip", close)
            .held()
            .focus(&self.name.input.focus_handle(cx))
            .child(fields)
            .button(self.cancel("tv-new-cancel", cx))
            .button(self.save("Create trip", cx))
    }

    pub(super) fn form_el(&self, sheet: &Sheet, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let (title, text, fields) = match sheet {
            Sheet::Home => (
                "Home address",
                "Mordin works out the way to the airport or the station from here",
                vec![("Address", &self.home)],
            ),
            Sheet::Trip(_) => (
                "Edit trip",
                "A name or days you change stay yours when the calendar is read again",
                vec![("Name", &self.name), ("First day", &self.from), ("Last day", &self.to)],
            ),
        };
        let rows = self.sheet_rows();
        let fields: Vec<AnyElement> = fields
            .into_iter()
            .zip(rows)
            .enumerate()
            .map(|(i, ((label, field), row))| {
                let settle = cx.listener(move |t, pick, window, cx| t.settle_sheet(i, *pick, window, cx));
                let under = field.line(LINES[i], &row, ELSEWHERE, settle, &c, cx);
                pane::field(label, "", Input::new(&field.input), under, &c)
            })
            .collect();
        let buttons = [self.cancel("tv-sheet-cancel", cx), self.save("Save", cx)];
        pane::form(title, text, fields, buttons, &c)
    }
}
