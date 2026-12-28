// The text to everybody after a meeting, to change before it is copied or opened in mail. While you did not touch it, it
// follows the tasks and is not saved.
use gpui_kit::component::input::{InputEvent, Textarea, TextareaState};
use gpui_kit::prelude::*;
use gpui_kit::*;
use hubstore::sync::{Row, text};
use serde_json::json;

use super::super::find::names_line;
use super::super::rules::{actions_of, people_of};
use super::super::text::follow_up_text;
use super::super::{Meetings, SAVE_AFTER};
use crate::held::Pick;
use crate::hub::look;
use crate::hub::rows::{key, meeting_title, written};
use crate::hub::tasks::actions::Deed;
use crate::hub::undo::Change;
use crate::net::enc;
use crate::theme::{Theme, tokens};
use crate::time::now_ms;
use tilework_gpui::{Button, Modal};

// Mail apps cut a longer link.
const MAIL_MAX: usize = 1800;

const COLUMN: &str = "follow_up";
const W: Pixels = px(560.);

// The link that opens a mail, and whether the text is in it.
fn mail_url(to: &[String], subject: &str, body: &str) -> (String, bool) {
    let to: Vec<String> = to.iter().map(|a| enc(a).replace("%40", "@")).collect();
    let bare = format!("mailto:{}?subject={}", to.join(","), enc(subject));
    let full = format!("{bare}&body={}", enc(&body.replace('\n', "\r\n")));
    if full.len() > MAIL_MAX {
        (bare, false)
    } else {
        (full, true)
    }
}

impl Meetings {
    pub(in crate::hub::meetings) fn draft_field(
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Entity<TextareaState>, Subscription) {
        let field = cx.new(|cx| TextareaState::new(window, cx).auto_grow(8, 40));
        let sub = cx.subscribe(&field, |p: &mut Self, _, ev: &InputEvent, cx| match ev {
            InputEvent::Change => {
                p.draft_due = Some(cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(SAVE_AFTER).await;
                    let _ = this.update(cx, |p, cx| p.save_draft(cx));
                }));
                cx.notify();
            }
            InputEvent::Blur => p.save_draft(cx),
            _ => {}
        });
        (field, sub)
    }

    // The meeting whose text is open.
    fn drafted(&self, cx: &App) -> Option<Row> {
        self.find(self.after.writing.as_deref()?, cx)
    }

    // Your text, or else the one from the rules.
    fn draft_base(&self, m: &Row, cx: &App) -> String {
        let yours = text(m, COLUMN);
        if yours.trim().is_empty() {
            follow_up_text(m, &actions_of(self.items(cx), m))
        } else {
            yours.to_string()
        }
    }

    pub(super) fn start_writing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.after.writing = self.open_key().map(str::to_string);
        self.fill_draft(window, cx);
        cx.notify();
    }

    fn stop_writing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.save_draft(cx);
        self.after.writing = None;
        self.focus.focus(window, cx);
        cx.notify();
    }

    pub(in crate::hub::meetings) fn fill_draft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.draft_due = None;
        if let Some(m) = self.drafted(cx) {
            let base = self.draft_base(&m, cx);
            self.draft
                .fill(format!("meeting:{}:{COLUMN}", key(&m)), &base, window, cx);
        }
    }

    pub(in crate::hub::meetings) fn follow_draft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(m) = self.drafted(cx) {
            let base = self.draft_base(&m, cx);
            self.draft.follow(&base, window, cx);
        }
    }

    // An emptied text is not kept: the page then has the last one again.
    pub(in crate::hub::meetings) fn save_draft(&mut self, cx: &mut Context<Self>) {
        let Some(m) = self.drafted(cx) else { return };
        if self.draft.text(cx).trim().is_empty() {
            return;
        }
        let base = self.draft_base(&m, cx);
        if let Some(typed) = self.draft.take(&base, str::to_string, cx) {
            let edit = [Change::new("meetings", &m, json!({ (COLUMN): typed }))];
            self.hub.update(cx, |h, cx| h.apply(&edit, cx));
        }
    }

    fn settle_draft(&mut self, pick: Pick, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(m) = self.drafted(cx) {
            let base = self.draft_base(&m, cx);
            self.draft.settle(&base, pick, window, cx);
            self.save_draft(cx);
            cx.notify();
        }
    }

    fn open_mail(&mut self, m: &Row, cx: &mut Context<Self>) {
        let body = self.draft.text(cx);
        let to: Vec<String> = people_of(m).into_iter().filter(|p| p.contains('@')).collect();
        let (url, whole) = mail_url(&to, &meeting_title(m), &body);
        cx.open_url(&url);
        if !whole {
            cx.write_to_clipboard(ClipboardItem::new_string(body));
            self.say("Paste the text into the mail", cx);
        }
    }

    // Writes the text again from the tasks.
    fn start_over(&mut self, m: &Row, cx: &mut Context<Self>) {
        self.save_draft(cx);
        let mut patch = Row::new();
        patch.insert(COLUMN.into(), serde_json::Value::Null);
        let mut change = Change::new("meetings", m, serde_json::Value::Object(patch));
        // What was typed just now may not be read back yet.
        change.undo.insert(COLUMN.into(), json!(self.draft.text(cx)));
        self.run(
            Deed {
                said: "Written again".into(),
                changes: vec![change],
            },
            cx,
        );
    }

    // The text to everybody, over the page. It goes nowhere by itself: it is copied, or opens in your mail to be sent there.
    pub(in crate::hub::meetings) fn writing_el(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let m = self.drafted(cx)?;
        let c = Theme::of(cx).c;
        let clash = self.draft.line(
            "draft-line",
            &self.draft_base(&m, cx),
            &written(&m, COLUMN, now_ms()),
            cx.listener(|p, pick, window, cx| p.settle_draft(*pick, window, cx)),
            &c,
            cx,
        );
        let people = names_line(&people_of(&m));
        let to = (!people.is_empty()).then(|| look::fact(format!("To {people}"), c.fg_muted));
        let field = Textarea::new(&self.draft.input)
            .appearance(false)
            .text_size(tokens::TEXT_READING)
            .line_height(tokens::LINE_READING);
        let body = div()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_8)
            .debug_selector(|| "draft-field".into())
            .children(to)
            .child(div().mx(px(-11.)).child(field))
            .children(clash);
        let close = cx.listener(|p, _, window, cx| p.stop_writing(window, cx));
        let (mail, over) = (m.clone(), m.clone());
        let mut modal = Modal::new("follow-up", "Write to everybody", close)
            .held()
            .width(W)
            .focus(&self.draft.input.focus_handle(cx))
            .child(body);
        if !text(&m, COLUMN).trim().is_empty() {
            let again = cx.listener(move |p, _, _, cx| p.start_over(&over, cx));
            modal = modal.button(Button::new("draft-again", "Start over").quiet().on_click(again));
        }
        let copy = cx.listener(|p, _, _, cx| p.copy(p.draft.text(cx), "Text", cx));
        let open = cx.listener(move |p, _, _, cx| p.open_mail(&mail, cx));
        Some(
            modal
                .button(Button::new("draft-copy", "Copy").on_click(copy))
                .button(Button::new("draft-mail", "Open in mail").primary().on_click(open))
                .into_any_element(),
        )
    }
}
