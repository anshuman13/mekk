// Your review: a text and the three ways to send it with the comments that wait, in a dialog over the page. Nothing goes
// out for a commit you have not seen, and what does not get through stays with Retry.
use gpui_kit::prelude::*;
use gpui_kit::*;
use tilework_gpui::{Banner, Button, Field, Modal, Tone};

use super::Pulls;
use crate::ops::data::PullEvent;

const WIDTH: Pixels = px(560.);

impl Pulls {
    pub(super) fn open_review(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_text(window, cx);
        self.one.reviewing = true;
        cx.notify();
    }

    // Puts in what came from the phone. A field needs the window for it.
    pub(super) fn fill_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(said) = &mut self.one.said
            && let Some(text) = said.put.take()
        {
            said.field.update(cx, |f, cx| f.set_value(text, window, cx));
        }
    }

    fn approve(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.one.review.approve.is_some() {
            self.one.asks = Some(self.sha());
            cx.notify();
        } else {
            self.send(PullEvent::Approve, window, cx);
        }
    }

    // The question was answered with yes. It stays about the commit that showed when it opened.
    pub(super) fn approve_unread(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(sha) = self.one.asks.take() {
            self.send_for(PullEvent::Approve, sha, window, cx);
        }
        cx.notify();
    }

    pub(super) fn send(&mut self, event: PullEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.send_for(event, self.sha(), window, cx);
    }

    fn send_for(&mut self, event: PullEvent, sha: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some((at, era)) = self.about().filter(|_| !self.one.sending) else {
            return;
        };
        let text = self.text(cx);
        self.one.sending = true;
        self.one.refused = None;
        let api = self.api.clone();
        cx.spawn_in(window, async move |this, cx| {
            let got = cx
                .background_spawn(async move { api.gh_send(&at, event, &sha, &text) })
                .await;
            let _ = this.update_in(cx, |p, window, cx| {
                if p.one.era != era {
                    return;
                }
                p.one.sending = false;
                match got {
                    Ok(review) => {
                        let failed = review.failed.is_some();
                        p.took_review(review, cx);
                        if failed {
                            p.open_review(window, cx);
                        } else {
                            p.one.said = None;
                            p.one.reviewing = false;
                            p.read_list(true, cx);
                            p.read_one(cx);
                        }
                    }
                    // There are commits you have not read.
                    Err(e) => {
                        p.one.reviewing = false;
                        p.one.refused = Some(e);
                        p.read_one(cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn not_sent_el(&self, url: &str, cx: &Context<Self>) -> Option<AnyElement> {
        let failed = self.one.review.failed.clone()?;
        let banner = Banner::new("pull-failed", Tone::Err, failed.text);
        let button = if failed.why == "open" {
            let url = url.to_owned();
            Button::new("pull-failed-open", "Open on GitHub").on_click(move |_, _, cx| cx.open_url(&url))
        } else {
            Button::new("pull-failed-retry", "Retry")
                .loading(self.one.sending)
                .disabled(self.one.review.newer.is_some())
                .on_click(cx.listener(move |p, _, window, cx| p.send(failed.event, window, cx)))
        };
        Some(
            div()
                .debug_selector(|| "pull-failed".into())
                .child(banner.button(button))
                .into_any_element(),
        )
    }

    pub(super) fn review_el(&self, cx: &Context<Self>) -> Modal {
        let r = &self.one.review;
        let close = |p: &mut Self, _: &ClickEvent, _: &mut Window, cx: &mut Context<Self>| {
            p.save_text(cx);
            p.one.reviewing = false;
            cx.notify();
        };
        let url = self.one.loaded().map(|d| d.detail.url.clone()).unwrap_or_default();
        let waits = match r.comments.len() {
            0 => String::new(),
            1 => " 1 comment goes with it.".to_owned(),
            n => format!(" {n} comments go with it."),
        };
        let mut dialog = Modal::new("pull-your-review", "Your review", cx.listener(close))
            .width(WIDTH)
            .held()
            .text(format!("{}{waits}", r.summary))
            .children(self.not_sent_el(&url, cx));
        if let Some(said) = &self.one.said {
            let hint = "What you think of it (you can leave this empty)";
            let field = Field::area(hint, &said.field).disabled(self.one.sending);
            dialog = dialog.focus(&said.field.focus_handle(cx)).child(field);
        }
        self.sends(cx).into_iter().fold(dialog, Modal::button)
    }

    fn sends(&self, cx: &Context<Self>) -> Vec<Button> {
        let r = &self.one.review;
        let empty = self.text(cx).trim().is_empty() && r.comments.is_empty();
        let newer = r.newer.is_some() || self.one.coming.is_some();
        let off = newer || self.one.sending || !self.one.is_open();
        let send = |id: &'static str, label: &'static str, event: PullEvent, off: bool| {
            Button::new(id, label)
                .disabled(off)
                .on_click(cx.listener(move |p, _, window, cx| p.send(event, window, cx)))
        };
        let comment = send("pull-comment", "Only comment", PullEvent::Comment, off || empty);
        if r.mine {
            return vec![comment.primary()];
        }
        let changes = send(
            "pull-changes",
            "Ask for changes",
            PullEvent::RequestChanges,
            off || empty,
        );
        let approve = Button::new("pull-approve", "Approve")
            .disabled(off)
            .on_click(cx.listener(|p, _, window, cx| p.approve(window, cx)));
        // After a try that failed the button is Retry.
        let approve = if r.failed.is_none() { approve.primary() } else { approve };
        vec![comment, changes, approve]
    }
}
