// A failed turn: one line that says what happened, and Retry on the last one.
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::chat::{Transcript, note};
use crate::protocol::{ChatEvent, ClientMessage};
use crate::store::Changed;
use crate::theme::{Colors, kit, tokens};

// "Claude stopped: Request failed" and the lines after the first. A text that names the agent itself, or says that it
// stopped, stands alone.
pub fn stopped(text: &str, label: &str) -> (String, String) {
    let text = text.trim();
    let (first, rest) = text.split_once('\n').unwrap_or((text, ""));
    let line = match first.starts_with(label) || first.starts_with("Stopped ") {
        true => first.trim_end().to_owned(),
        false => format!("{label} stopped: {first}").trim_end().to_owned(),
    };
    (line, rest.trim().to_owned())
}

// The error that ended the last turn.
pub fn last_error(events: &[ChatEvent]) -> Option<&ChatEvent> {
    events
        .iter()
        .rev()
        .take_while(|e| !matches!(e, ChatEvent::User { queued: false, .. }))
        .find(|e| matches!(e, ChatEvent::Result { .. } | ChatEvent::Assistant { parent: None, .. }))
        .filter(|e| matches!(e, ChatEvent::Result { is_error: true, .. }))
}

// How a turn ended that failed.
fn end(line: String, c: &Colors) -> Div {
    div()
        .flex()
        .items_center()
        .gap(tokens::SPACE_8)
        .text_size(tokens::TEXT_SMALL)
        .text_color(c.fg_muted)
        .child(kit::icon("mark-failed", tokens::ICON_ROW, c.err))
        .child(div().min_w_0().child(line))
}

impl Transcript {
    #[cfg(test)]
    pub fn retry_on(&self) -> Option<&str> {
        self.retry.as_deref()
    }

    // Moves Retry to the error the open chat failed on, or takes it away. A build that tries again by itself is not
    // failed on the server.
    pub(crate) fn offer_retry(&mut self, cx: &mut Context<Self>) {
        let chats = &self.store.read(cx).chats;
        let failed = chats.live.iter().any(|c| c.id == self.chat && c.failed);
        let error = last_error(&chats.events).filter(|_| failed && !self.shown.0);
        let error = error.and_then(ChatEvent::id).map(str::to_owned);
        let now = error.filter(|id| self.retried.as_ref() != Some(id));
        if now == self.retry {
            return;
        }
        let old = std::mem::replace(&mut self.retry, now.clone());
        for key in old.iter().chain(&now) {
            if let Some(row) = self.views.get(key) {
                row.view.update(cx, |_, cx| cx.notify());
            }
            self.measure(key, cx);
        }
    }

    fn retry(&mut self, cx: &mut Context<Self>) {
        self.retried = self.retry.clone();
        self.offer_retry(cx);
        let sent = self.store.update(cx, |s, cx| s.post(ClientMessage::Retry, cx));
        cx.spawn(async move |this, cx| {
            if sent.await {
                return;
            }
            let _ = this.update(cx, |t, cx| {
                t.retried = None;
                t.follow(&Changed::default(), cx);
            });
        })
        .detach();
    }

    pub(super) fn failed(this: &Entity<Self>, id: &str, text: &str, label: &str, c: &Colors, cx: &App) -> AnyElement {
        let (line, rest) = stopped(text, label);
        let head = if this.read(cx).retry.as_deref() == Some(id) {
            let list = this.clone();
            let retry = kit::button("retry", "Retry", c).on_click(move |_, _, cx| list.update(cx, |t, cx| t.retry(cx)));
            end(line, c).children(crate::theme::again(cx, retry)).into_any_element()
        } else {
            end(line, c).into_any_element()
        };
        div()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_4)
            .child(head)
            .when(!rest.is_empty(), |d| d.child(note(rest, c.fg_muted)))
            .into_any_element()
    }
}
