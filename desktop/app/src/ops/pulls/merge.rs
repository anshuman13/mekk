// Merging: the question with the way to do it, and what comes after it in the words of Source control.
use gpui_kit::prelude::*;
use gpui_kit::*;
use tilework_gpui::{Button, Choices, Modal};

use super::Pulls;
use super::one::View;
use super::page::title_el;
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
        self.one.merging = Some((0, self.sha()));
        cx.notify();
    }

    pub(super) fn merge_el(&self, cx: &Context<Self>) -> Option<Modal> {
        let (at, d) = (self.one.merging.as_ref()?.0, self.one.loaded()?);
        let (_, _, way) = WAYS[at];
        let close = |p: &mut Self, _: &ClickEvent, _: &mut Window, cx: &mut Context<Self>| {
            p.one.merging = None;
            cx.notify();
        };
        let into = match d.detail.base.as_str() {
            "" => String::new(),
            base => format!("It goes into {base}."),
        };
        let ways = Choices::radio("pull-way", "How to merge it", WAYS.map(|w| w.1), at).on_pick(cx.listener(
            |p, at: &usize, _, cx| {
                if let Some(m) = &mut p.one.merging {
                    m.0 = *at;
                }
                cx.notify();
            },
        ));
        let go = Button::new("pull-merge", "Merge")
            .primary()
            .on_click(cx.listener(|p, _, window, cx| p.merge(window, cx)));
        let title = format!("{way} #{}?", self.open.unwrap_or_default());
        Some(
            Modal::new("pull-merge-ask", title, cx.listener(close))
                .text(into)
                .child(ways)
                .button(Button::new("pull-merge-no", "Cancel").on_click(cx.listener(close)))
                .button(go),
        )
    }

    // Only the commit that showed when the question opened is merged. With a newer one the server says no.
    fn merge(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((way, sha)) = self.one.merging.take() else {
            return;
        };
        let Some((chat, number, era)) = self.about().filter(|_| !self.one.sending) else {
            return;
        };
        self.one.sending = true;
        let api = self.api.clone();
        cx.spawn_in(window, async move |this, cx| {
            let got = cx
                .background_spawn(async move { api.gh_merge(&chat, number, WAYS[way].0, &sha) })
                .await;
            let _ = this.update_in(cx, |p, window, cx| {
                if p.one.era != era {
                    return;
                }
                p.one.sending = false;
                match got {
                    Ok(m) => {
                        p.go(View::Merged(step::merged(number, &m.base, m.live)), window, cx);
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
        let title = title_el(step.title.clone(), step.under.clone().unwrap_or_default(), c);
        let buttons = div().flex().gap(tokens::SPACE_8).children(main).children(second);
        vec![title.into_any_element(), buttons.into_any_element()]
    }
}
