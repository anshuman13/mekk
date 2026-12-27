// Your review: a text, the comments that wait and the three ways to send it. Nothing goes out for a commit you have not
// seen, and what does not get through stays with Retry.
use gpui_kit::prelude::*;
use gpui_kit::*;
use tilework_gpui::{Banner, Button, Field, Tone};

use super::Pulls;
use super::one::View;
use super::page::title_el;
use crate::ops::data::PullEvent;
use crate::theme::press::found;
use crate::theme::{Colors, kit, tokens};

impl Pulls {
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
        let Some((chat, number, era)) = self.about().filter(|_| !self.one.sending) else {
            return;
        };
        let text = self.text(cx);
        self.one.sending = true;
        self.one.refused = None;
        let api = self.api.clone();
        cx.spawn_in(window, async move |this, cx| {
            let got = cx
                .background_spawn(async move { api.gh_send(&chat, number, event, &sha, &text) })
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
                            p.go(View::Review, window, cx);
                        } else {
                            p.one.said = None;
                            p.go(View::Top, window, cx);
                            p.read_list(true, cx);
                            p.read_one(cx);
                        }
                    }
                    // There are commits you have not read.
                    Err(e) => {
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

    pub(super) fn review_el(&self, c: &Colors, cx: &Context<Self>) -> Vec<AnyElement> {
        let r = &self.one.review;
        let url = self.one.loaded().map(|d| d.detail.url.clone()).unwrap_or_default();
        let mut parts = vec![title_el("Your review", r.summary.clone(), c).into_any_element()];
        parts.extend(self.newer_el(true, cx));
        parts.extend(self.not_sent_el(&url, cx));
        if let Some(said) = &self.one.said {
            let field = Field::area("What you think of it", &said.field).disabled(self.one.sending);
            parts.push(field.into_any_element());
        }
        parts.extend(r.comments.iter().map(|k| {
            let el = self.mine_el(k, format!("{}. {}", k.place, k.note), None, c, cx);
            kit::card(c).p(tokens::SPACE_16).child(el).into_any_element()
        }));
        parts.push(self.sends_el(cx).into_any_element());
        parts
    }

    fn sends_el(&self, cx: &Context<Self>) -> Div {
        let r = &self.one.review;
        let empty = self.text(cx).trim().is_empty() && r.comments.is_empty();
        let off = r.newer.is_some() || self.one.sending || !self.one.is_open();
        let send = |id: &'static str, label: &'static str, event: PullEvent, off: bool| {
            Button::new(id, label)
                .disabled(off)
                .on_click(cx.listener(move |p, _, window, cx| p.send(event, window, cx)))
        };
        let comment = send("pull-comment", "Only comment", PullEvent::Comment, off || empty);
        let row = div().flex().flex_wrap().gap(tokens::SPACE_8);
        if r.mine {
            return row.child(found("pull-comment", comment.primary()));
        }
        let approve = Button::new("pull-approve", "Approve")
            .disabled(off)
            .on_click(cx.listener(|p, _, window, cx| p.approve(window, cx)));
        // After a try that failed the button is Retry.
        let approve = if r.failed.is_none() { approve.primary() } else { approve };
        let changes = send(
            "pull-changes",
            "Ask for changes",
            PullEvent::RequestChanges,
            off || empty,
        );
        row.child(found("pull-approve", approve))
            .child(found("pull-changes", changes))
            .child(found("pull-comment", comment))
    }
}
