// The title and the text of your own pull request, in a dialog. What you typed stays when GitHub refuses it.
use gpui_kit::component::input::{InputState, TextareaState};
use gpui_kit::prelude::*;
use gpui_kit::*;
use serde_json::json;
use tilework_gpui::{Button, Field, Modal};

use super::Pulls;

const WIDTH: Pixels = px(560.);

pub struct Editing {
    title: Entity<InputState>,
    body: Entity<TextareaState>,
    failed: Option<String>,
}

impl Pulls {
    pub(super) fn edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(d) = self.one.loaded().cloned() else { return };
        let title = cx.new(|cx| InputState::new(window, cx).default_value(d.detail.title.clone()));
        let body = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(6, 16)
                .default_value(d.detail.body.clone())
        });
        self.one.editing = Some(Editing {
            title,
            body,
            failed: None,
        });
        cx.notify();
    }

    fn save_edit(&mut self, cx: &mut Context<Self>) {
        let Some(e) = &mut self.one.editing else { return };
        e.failed = None;
        let title = e.title.read(cx).value().trim().to_owned();
        let body = json!({ "title": title, "body": e.body.read(cx).value().to_string() });
        let done = |p: &mut Self, got: Result<(), String>, cx: &mut Context<Self>| match got {
            Ok(()) => {
                p.one.editing = None;
                p.read_list(true, cx);
            }
            Err(e) => {
                if let Some(editing) = &mut p.one.editing {
                    editing.failed = Some(e);
                }
            }
        };
        self.act("edit", body, done, cx);
    }

    pub(super) fn edit_el(&self, cx: &Context<Self>) -> Option<Modal> {
        let e = self.one.editing.as_ref()?;
        let close = |p: &mut Self, _: &ClickEvent, _: &mut Window, cx: &mut Context<Self>| {
            p.one.editing = None;
            cx.notify();
        };
        let empty = e.title.read(cx).value().trim().is_empty();
        let save = Button::new("pull-edit-save", "Save")
            .primary()
            .disabled(empty)
            .loading(self.one.sending)
            .on_click(cx.listener(|p, _, _, cx| p.save_edit(cx)));
        Some(
            Modal::new("pull-edit", "Edit title and text", cx.listener(close))
                .width(WIDTH)
                .held()
                .focus(&e.title.focus_handle(cx))
                .child(Field::text("Title", &e.title))
                .child(Field::area("What it does", &e.body).error(e.failed.clone()))
                .button(Button::new("pull-edit-no", "Cancel").on_click(cx.listener(close)))
                .button(save),
        )
    }
}
