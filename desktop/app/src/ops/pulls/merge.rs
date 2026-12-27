// Merging: the question with what stands in the way, and what comes after it in the words of Source control.
use gpui_kit::prelude::*;
use gpui_kit::*;
use serde_json::json;
use tilework_gpui::{Button, Modal};

use super::one::View;
use super::page::title_el;
use super::{Pulls, github};
use crate::theme::menu::Entry;
use crate::theme::press::found;
use crate::theme::{Colors, tokens};
use crate::workspace::changes::Leads;
use crate::workspace::changes::step::{self, Does, Step};

// The way as the server knows it, as a choice, and in the question.
const WAYS: [(&str, &str, &str); 3] = [
    ("squash", "Squash", "Squash and merge"),
    ("merge", "Merge commit", "Merge with a merge commit"),
    ("rebase", "Rebase", "Rebase and merge"),
];

impl Pulls {
    pub(super) fn ask_merge(&mut self, cx: &mut Context<Self>) {
        self.one.refused = None;
        self.one.merging = Some(self.sha());
        cx.notify();
    }

    fn way(&self) -> (&'static str, &'static str, &'static str) {
        let kept = self.one.review.merge.as_ref().map_or("", |m| m.way.as_str());
        WAYS.into_iter().find(|w| w.0 == kept).unwrap_or(WAYS[0])
    }

    // How the project is merged, which is kept for the next time.
    pub(super) fn way_entries(&self, cx: &Context<Self>) -> Vec<Entry> {
        let now = self.way().0;
        let entry = |(id, label, _): (&'static str, &'static str, &'static str)| {
            let me = cx.entity().downgrade();
            Entry::toggle(label, id == now, move |_, cx| {
                let _ = me.update(cx, |p, cx| {
                    p.write("way", json!({ "method": id }), Self::say_refused, cx);
                });
            })
        };
        let mut entries: Vec<Entry> = WAYS.into_iter().map(entry).collect();
        let first = entries.remove(0).group("How to merge");
        entries.insert(0, first);
        entries
    }

    pub(super) fn merge_el(&self, cx: &Context<Self>) -> Option<Modal> {
        let asks = self.one.review.merge.as_ref().filter(|_| self.one.merging.is_some())?;
        let close = |p: &mut Self, _: &ClickEvent, _: &mut Window, cx: &mut Context<Self>| {
            p.one.merging = None;
            cx.notify();
        };
        let label = if asks.stops { "Merge anyway" } else { "Merge" };
        let go = Button::new("pull-merge", label).on_click(cx.listener(|p, _, window, cx| p.merge(window, cx)));
        let no = Button::new("pull-merge-no", "Cancel").on_click(cx.listener(close));
        let (no, go) = if asks.stops {
            (no.primary(), go)
        } else {
            (no, go.primary())
        };
        let title = format!("{} #{}?", self.way().2, self.open.unwrap_or_default());
        Some(
            Modal::new("pull-merge-ask", title, cx.listener(close))
                .text(asks.text.clone())
                .button(no)
                .button(go),
        )
    }

    // Only the commit that showed when the question opened is merged. With a newer one the server says no.
    fn merge(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let way = self.way().0;
        let Some(sha) = self.one.merging.take() else {
            return;
        };
        let Some((chat, number, era)) = self.about().filter(|_| !self.one.sending) else {
            return;
        };
        self.one.sending = true;
        let api = self.api.clone();
        cx.spawn_in(window, async move |this, cx| {
            let got = cx
                .background_spawn(async move { api.gh_merge(&chat, number, way, &sha) })
                .await;
            let _ = this.update_in(cx, |p, window, cx| {
                if p.one.era != era {
                    return;
                }
                p.one.sending = false;
                match got {
                    Ok(m) => {
                        p.go(
                            View::Merged(step::merged(number, &m.base, m.live, m.removed, m.folder)),
                            window,
                            cx,
                        );
                        p.read_list(true, cx);
                    }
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

    pub(super) fn merged_el(&self, step: &Step, c: &Colors, cx: &Context<Self>) -> Vec<AnyElement> {
        let button = |id: &'static str, (label, does): step::Press| {
            Button::new(id, label).on_click(cx.listener(move |_, _, _, cx| {
                cx.emit(if does == Does::Live { Leads::Live } else { Leads::Chat });
            }))
        };
        let main = step
            .main
            .map(|p| found("merged-main", button("merged-main", p).primary()));
        let second = step.second.map(|p| found("merged-second", button("merged-second", p)));
        // The list was read again, so the merged one is not in it.
        let next = github::first(&self.prs)
            .map(|p| p.number)
            .filter(|n| self.open != Some(*n));
        let next = next.map(|n| {
            let next = Button::new("merged-next", "Next pull request")
                .on_click(cx.listener(move |p, _, window, cx| p.show_pull(n, window, cx)));
            found("merged-next", next)
        });
        let title = title_el(step.title.clone(), step.under.clone().unwrap_or_default(), c);
        let buttons = div()
            .flex()
            .gap(tokens::SPACE_8)
            .children(main)
            .children(second)
            .children(next);
        vec![title.into_any_element(), buttons.into_any_element()]
    }
}
