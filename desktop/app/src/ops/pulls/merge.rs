// The button for the next step, the question before a merge, and Merge when ready, which is GitHub's own.
use gpui_kit::prelude::*;
use gpui_kit::*;
use serde_json::json;
use tilework_gpui::{Button, Modal, Switch};

use super::one::Loaded;
use super::{Pulls, github};
use crate::ops::data::PullStep;
use crate::theme::menu::Entry;
use crate::theme::press::found;
use crate::theme::{Theme, tokens};

// The way as the server knows it, and in words.
const WAYS: [(&str, &str); 3] = [
    ("squash", "Squash and merge"),
    ("merge", "Merge commit"),
    ("rebase", "Rebase and merge"),
];

impl Pulls {
    pub(super) fn ask_merge(&mut self, cx: &mut Context<Self>) {
        self.one.refused = None;
        self.one.merging = Some(self.sha());
        cx.notify();
    }

    pub(super) fn merge_wanted(&mut self, cx: &mut Context<Self>) {
        let wanted = self.merges.take().is_some_and(|at| self.open.as_ref() == Some(&at));
        let ready = self
            .one
            .loaded()
            .is_some_and(|d| d.detail.stand.step == PullStep::Ready);
        if wanted && ready && self.can_merge() {
            self.ask_merge(cx);
        }
    }

    fn way(&self) -> (&'static str, &'static str) {
        let kept = self.one.review.merge.as_ref().map_or("", |m| m.way.as_str());
        WAYS.into_iter().find(|w| w.0 == kept).unwrap_or(WAYS[0])
    }

    // Your own, or one that you approved.
    pub(super) fn can_merge(&self) -> bool {
        let r = &self.one.review;
        let approved = r
            .sent
            .as_ref()
            .is_some_and(|s| s.sha == r.sha && s.event == crate::ops::data::PullEvent::Approve);
        r.mine || approved
    }

    // How the project is merged, which is kept for the next time.
    fn way_entries(&self, cx: &Context<Self>) -> Vec<Entry> {
        let now = self.way().0;
        let entry = |(id, label): (&'static str, &'static str)| {
            let me = cx.weak_entity();
            Entry::toggle(label, id == now, move |_, cx| {
                let _ = me.update(cx, |p, cx| {
                    p.write("way", json!({ "method": id }), Self::say_refused, cx);
                });
            })
        };
        let me = cx.weak_entity();
        let wait = Entry::new("Merge when checks pass", "sync", move |_, cx| {
            let _ = me.update(cx, |p, cx| p.set_auto(true, cx));
        });
        WAYS.into_iter().map(entry).chain([wait.apart()]).collect()
    }

    // What leads on: your review, the merge, or GitHub that waits to merge.
    pub(super) fn next_step(&self, d: &Loaded, cx: &Context<Self>) -> Option<AnyElement> {
        let r = &self.one.review;
        let newer = r.newer.is_some() || self.one.coming.is_some();
        if d.detail.stand.step == PullStep::Merged {
            let next = github::next(&self.all.pulls, self.open.as_ref())?;
            let at = self.at(&next.dir, next.number, cx);
            let next = Button::new("merged-next", "Next pull request")
                .round()
                .on_click(cx.listener(move |p, _, window, cx| p.read(at.clone(), window, cx)));
            return Some(found("merged-next", next));
        }
        if !self.one.is_open() {
            return None;
        }
        if !self.can_merge() {
            let review = Button::new("pull-review", "Review")
                .primary()
                .round()
                .disabled(newer)
                .on_click(cx.listener(|p, _, window, cx| p.open_review(window, cx)));
            return Some(found("pull-review", review));
        }
        if d.detail.stand.step == PullStep::Ready && !d.detail.auto {
            let merge = Button::new("pull-main", self.way().1)
                .primary()
                .round()
                .disabled(newer || self.one.sending)
                .others(self.way_entries(cx))
                .on_click(cx.listener(|p, _, _, cx| p.ask_merge(cx)));
            return Some(found("pull-main", merge));
        }
        let c = Theme::of(cx).c;
        let me = cx.weak_entity();
        let auto = Switch::new("pull-auto", "Merge when ready", d.detail.auto)
            .disabled(self.one.sending || newer && !d.detail.auto)
            .on_change(move |on, _, cx| {
                let on = *on;
                let _ = me.update(cx, |p, cx| p.set_auto(on, cx));
            });
        Some(
            div()
                .flex()
                .items_center()
                .h(tokens::H_CONTROL)
                .px(tokens::SPACE_12)
                .rounded_full()
                .border_1()
                .border_color(c.border_card)
                .bg(c.field)
                .text_size(tokens::TEXT_META)
                .child(auto)
                .into_any_element(),
        )
    }

    // GitHub merges the commit that shows once nothing stands in the way, or waits no longer.
    fn set_auto(&mut self, on: bool, cx: &mut Context<Self>) {
        let body = json!({ "on": on, "sha": self.sha(), "method": self.way().0 });
        self.act("auto", body, |p, got, _| p.one.refused = got.err(), cx);
    }

    pub(super) fn merge_el(&self, cx: &Context<Self>) -> Option<Modal> {
        let asks = self.one.review.merge.as_ref().filter(|_| self.one.merging.is_some())?;
        let d = self.one.loaded()?;
        let close = |p: &mut Self, _: &ClickEvent, _: &mut Window, cx: &mut Context<Self>| {
            p.one.merging = None;
            cx.notify();
        };
        let stops = asks.stops || d.detail.stand.step != PullStep::Ready;
        let label = if stops { "Merge anyway" } else { "Merge" };
        let go = Button::new("pull-merge", label).on_click(cx.listener(|p, _, _, cx| p.merge(cx)));
        let no = Button::new("pull-merge-no", "Cancel").on_click(cx.listener(close));
        // With something in the way Cancel is the filled button.
        let (no, go) = if stops { (no.primary(), go) } else { (no, go.primary()) };
        let title = if stops {
            "Merge without waiting?".to_owned()
        } else {
            format!("Merge into {}?", d.detail.base)
        };
        Some(
            Modal::new("pull-merge-ask", title, cx.listener(close))
                .text(asks.text.clone())
                .button(no)
                .button(go),
        )
    }

    // Only the commit that showed when the question opened is merged. With a newer one the server says no.
    fn merge(&mut self, cx: &mut Context<Self>) {
        let way = self.way().0;
        let Some(sha) = self.one.merging.take() else {
            return;
        };
        let Some((at, era)) = self.about().filter(|_| !self.one.sending) else {
            return;
        };
        self.one.sending = true;
        let api = self.api.clone();
        cx.spawn(async move |this, cx| {
            let got = cx.background_spawn(async move { api.gh_merge(&at, way, &sha) }).await;
            let _ = this.update(cx, |p, cx| {
                p.read_list(true, cx);
                if p.one.era != era {
                    return;
                }
                p.one.sending = false;
                match got {
                    Ok(m) => p.one.merged = Some(m),
                    Err(e) => p.one.refused = Some(e),
                }
                p.read_one(cx);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
}
