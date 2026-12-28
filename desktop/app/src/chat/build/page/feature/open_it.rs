// Open it, the main button of what is finished. The build knows no address of the built app, so it says where to find
// and try it, in the place of the conversation.
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::super::parts::reading;
use super::super::{BuildPage, Shown, Side};
use super::review_rules::{Tried, tried_of};
use crate::chat::markdown;
use crate::protocol::BuildView;
use crate::theme::{Colors, tokens};

impl BuildPage {
    // Of the open feature, else of the whole build.
    pub(in super::super) fn tried_on(&self) -> Option<Tried> {
        let Some(Shown::Build(view)) = self.shown() else {
            return None;
        };
        tried_of(view, self.feature_on(view))
    }

    // On the page of a whole build it comes after what the build asks you and what was not built.
    pub(in super::super) fn open_button(&self, view: &BuildView, cx: &Context<Self>) -> Option<AnyElement> {
        self.tried_on()?;
        let waits = || !self.asks_on(view, cx).is_empty() || !self.waits_in(view, cx).missing.is_empty();
        if self.feature_on(view).is_none() && waits() {
            return None;
        }
        Some(Self::main_button(
            "build-page-open-it",
            "Open it",
            false,
            cx,
            |p, _, cx| p.open_side(Side::Tried, cx),
        ))
    }

    // What Open it tells, as text to copy.
    pub(in super::super) fn tried_text(&self) -> Option<String> {
        let Tried {
            features,
            left,
            fixed,
            unchecked,
        } = self.tried_on()?;
        let told = features.into_iter().map(|(name, text)| format!("{name}\n{text}"));
        let list = |title: &str, lines: Vec<String>| {
            let lines: Vec<String> = lines.into_iter().map(|l| format!("- {l}")).collect();
            (!lines.is_empty()).then(|| format!("{title}\n{}", lines.join("\n")))
        };
        let rest = [
            list("Left for you", left),
            list("The review fixed", fixed),
            list("Not checked", unchecked),
        ];
        let all: Vec<String> = told.chain(rest.into_iter().flatten()).collect();
        Some(all.join("\n\n"))
    }

    pub(in super::super) fn tried_body(&self, c: &Colors) -> AnyElement {
        let Tried {
            features,
            left,
            fixed,
            unchecked,
        } = self.tried_on().unwrap_or_default();
        let named = features.len() > 1;
        let features = features.into_iter().enumerate().map(|(i, (name, text))| {
            let text = markdown(&format!("build-tried-{i}"), &text);
            if named {
                part(name, text, c)
            } else {
                reading(c).child(text)
            }
        });
        let list = |id: &str, title: &'static str, lines: Vec<String>| {
            (!lines.is_empty()).then(|| {
                let lines: Vec<String> = lines.into_iter().map(|l| format!("- {l}")).collect();
                part(title, markdown(id, &lines.join("\n")), c)
            })
        };
        let column = div()
            .flex()
            .flex_col()
            .gap(tokens::SPACE_16)
            .p(tokens::SPACE_16)
            .children(features)
            .children(list("build-tried-left", "Left for you", left))
            .children(list("build-tried-fixed", "The review fixed", fixed))
            .children(list("build-tried-unchecked", "Not checked", unchecked));
        div()
            .id("build-tried")
            .debug_selector(|| "build-tried".into())
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .child(column)
            .into_any_element()
    }
}

fn part(name: impl Into<SharedString>, text: impl IntoElement, c: &Colors) -> Div {
    reading(c)
        .flex()
        .flex_col()
        .gap(tokens::SPACE_8)
        .child(
            div()
                .font_weight(FontWeight::MEDIUM)
                .text_color(c.fg_strong)
                .child(name.into()),
        )
        .child(text)
}
