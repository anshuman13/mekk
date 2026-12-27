// The follow-up after a meeting and the agenda before it: a text you can change, then copy or open in mail. While you did
// not touch it, it follows the tasks and is not saved.
use gpui_kit::component::input::{InputEvent, Textarea, TextareaState};
use gpui_kit::prelude::*;
use gpui_kit::*;
use hubstore::sync::{Row, text};
use serde_json::json;

use super::super::find::names_line;
use super::super::rules::{actions_of, people_of};
use super::super::text::follow_up_text;
use super::super::{Meetings, SAVE_AFTER, View};
use super::rules::Part;
use crate::held::Pick;
use crate::hub::rows::{key, meeting_title, written};
use crate::hub::tasks::actions::Deed;
use crate::hub::undo::Change;
use crate::net::enc;
use crate::theme::menu;
use crate::theme::{Theme, kit, tokens};
use crate::time::now_ms;

// Mail apps cut a longer link.
const MAIL_MAX: usize = 1800;

// The column a page keeps its text in.
pub(super) fn column(part: Part) -> Option<&'static str> {
    match part {
        Part::FollowUp => Some("follow_up"),
        Part::Agenda => Some("agenda"),
        _ => None,
    }
}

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

    // The open meeting and the column of the text that shows.
    fn drafted(&self, cx: &App) -> Option<(Row, Part, &'static str)> {
        let View::Part(k, part) = &self.view else { return None };
        Some((self.find(k, cx)?, *part, column(*part)?))
    }

    // Your text, or else the one from the rules.
    fn draft_base(&self, m: &Row, part: Part, col: &str, cx: &App) -> String {
        let yours = text(m, col);
        if !yours.trim().is_empty() {
            return yours.to_string();
        }
        if part == Part::Agenda {
            self.agenda_text(m, cx)
        } else {
            follow_up_text(m, &actions_of(self.items(cx), m))
        }
    }

    pub(in crate::hub::meetings) fn fill_draft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.draft_due = None;
        if let Some((m, part, col)) = self.drafted(cx) {
            let base = self.draft_base(&m, part, col, cx);
            self.draft.fill(format!("meeting:{}:{col}", key(&m)), &base, window, cx);
        }
    }

    pub(in crate::hub::meetings) fn follow_draft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((m, part, col)) = self.drafted(cx) {
            let base = self.draft_base(&m, part, col, cx);
            self.draft.follow(&base, window, cx);
        }
    }

    // An emptied text is not kept: the page then has the last one again.
    pub(in crate::hub::meetings) fn save_draft(&mut self, cx: &mut Context<Self>) {
        let Some((m, part, col)) = self.drafted(cx) else { return };
        if self.draft.text(cx).trim().is_empty() {
            return;
        }
        let base = self.draft_base(&m, part, col, cx);
        if let Some(typed) = self.draft.take(&base, str::to_string, cx) {
            let edit = [Change::new("meetings", &m, json!({ (col): typed }))];
            self.hub.update(cx, |h, cx| h.apply(&edit, cx));
        }
    }

    fn settle_draft(&mut self, pick: Pick, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((m, part, col)) = self.drafted(cx) {
            let base = self.draft_base(&m, part, col, cx);
            self.draft.settle(&base, pick, window, cx);
            self.save_draft(cx);
            cx.notify();
        }
    }

    pub(super) fn open_mail(&mut self, m: &Row, part: Part, cx: &mut Context<Self>) {
        let body = self.draft.text(cx);
        let to: Vec<String> = people_of(m).into_iter().filter(|p| p.contains('@')).collect();
        let subject = match part {
            Part::Agenda => format!("Agenda: {}", meeting_title(m)),
            _ => meeting_title(m),
        };
        let (url, whole) = mail_url(&to, &subject, &body);
        cx.open_url(&url);
        if !whole {
            cx.write_to_clipboard(ClipboardItem::new_string(body));
            self.say("Paste the text into the mail", cx);
        }
    }

    // Writes the text again from the tasks.
    fn start_over(&mut self, m: &Row, col: &'static str, cx: &mut Context<Self>) {
        self.save_draft(cx);
        let mut patch = Row::new();
        patch.insert(col.into(), serde_json::Value::Null);
        let mut change = Change::new("meetings", m, serde_json::Value::Object(patch));
        // What was typed just now may not be read back yet.
        change.undo.insert(col.into(), json!(self.draft.text(cx)));
        self.run(
            Deed {
                said: "Written again".into(),
                changes: vec![change],
            },
            cx,
        );
    }

    pub(super) fn draft_el(&self, m: &Row, part: Part, cx: &mut Context<Self>) -> Div {
        let c = Theme::of(cx).c;
        let Some(col) = column(part) else { return div() };
        let copy = kit::button("draft-copy", "Copy", &c)
            .debug_selector(|| "draft-copy".into())
            .on_click(cx.listener(move |p, _, _, cx| p.copy(p.draft.text(cx), part.label(), cx)));
        let of = m.clone();
        let mail = kit::primary("draft-mail", "Open in mail", "mail", &c)
            .on_click(cx.listener(move |p, _, _, cx| p.open_mail(&of, part, cx)));
        let of = m.clone();
        let again = (!text(m, col).trim().is_empty()).then(|| {
            let over = self.entry("Start over", "history", move |p, _, cx| p.start_over(&of, col, cx), cx);
            menu::more("draft-more", vec![over])
        });
        let people = names_line(&people_of(m));
        let under = if people.is_empty() || part == Part::Agenda {
            meeting_title(m)
        } else {
            format!("To {people}")
        };
        let head = kit::title_bar(part.label(), Some(under), &c)
            .child(copy)
            .child(mail)
            .children(again);
        let clash = self.draft.line(
            "draft-line",
            &self.draft_base(m, part, col, cx),
            &written(m, col, now_ms()),
            cx.listener(|p, pick, window, cx| p.settle_draft(*pick, window, cx)),
            &c,
            cx,
        );
        let field = kit::card(&c)
            .p(tokens::SPACE_8)
            .debug_selector(|| "draft-field".into())
            .child(Textarea::new(&self.draft.input).appearance(false))
            .children(clash);
        div().flex().flex_col().gap(tokens::SPACE_24).child(head).child(field)
    }
}

#[cfg(test)]
mod tests {
    use super::mail_url;

    #[test]
    fn a_long_text_does_not_go_in_the_link() {
        let to = ["ada@example.com".to_string(), "b+c@example.com".to_string()];
        let (url, whole) = mail_url(&to, "Rollout & more", "Hi,\nsee you");
        assert_eq!(
            url,
            "mailto:ada@example.com,b%2Bc@example.com?subject=Rollout%20%26%20more&body=Hi%2C%0D%0Asee%20you"
        );
        assert!(whole);
        let (url, whole) = mail_url(&[], "Rollout", &"word ".repeat(500));
        assert_eq!((url.as_str(), whole), ("mailto:?subject=Rollout", false));
    }
}
